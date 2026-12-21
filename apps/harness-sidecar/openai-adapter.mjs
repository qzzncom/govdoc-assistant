import {
  ToolCallId,
  EMPTY_RESPONSE_CODE,
  LlmAdapter,
  LlmError,
  attributionHeaders,
} from "@deepseek-ai/dsh-llm";

/**
 * Text-only OpenAI Chat Completions bridge mounted on the official Harness
 * LlmAdapter seam. Only portable wire fields are sent.
 */
export class OpenAICompatibleAdapter extends LlmAdapter {
  constructor({ baseURL = "", apiKey, runId, transport }) {
    super();
    this.baseURL = baseURL.replace(/\/$/, "");
    this.apiKey = apiKey;
    this.runId = runId;
    this.transport = transport;
  }

  providerInfo(provider) {
    return { id: provider, name: "OpenAI-compatible" };
  }

  async *stream(options) {
    report({ type: "model_waiting" });
    const response = await this.request(options);
    report({ type: "model_connected" });
    yield* translateSse(readSse(response.body));
  }

  async request(options) {
    if (this.transport) return this.transport(serializeRequest(options));
    const url = this.baseURL.endsWith("/chat/completions")
      ? this.baseURL
      : this.baseURL + "/chat/completions";
    let response;
    try {
      const headers = {
        "content-type": "application/json",
        accept: "text/event-stream",
        ...attributionHeaders(),
      };
      if (this.apiKey) headers.authorization = "Bearer " + this.apiKey;
      if (this.runId) headers["x-qzzn-agent-run"] = this.runId;
      response = await fetch(url, {
        method: "POST",
        headers,
        body: JSON.stringify(serializeRequest(options)),
        signal: options.signal,
      });
    } catch (error) {
      if (options.signal?.aborted) {
        throw new LlmError("模型请求已取消", "ABORTED", { cause: error });
      }
      throw new LlmError("无法连接模型端点 " + url, "TRANSPORT", { cause: error });
    }
    if (!response.ok) {
      const raw = await response.text();
      let message = raw || "模型服务返回 HTTP " + response.status;
      let providerCode = "";
      try {
        const parsed = JSON.parse(raw);
        message = parsed?.error?.message || message;
        providerCode = String(parsed?.error?.code || parsed?.error?.type || "");
      } catch {
        // HTTP status remains authoritative.
      }
      throw new LlmError(message, errorCode(response.status, providerCode, message), {
        status: response.status,
        cause: new Error(raw || "HTTP " + response.status),
      });
    }
    if (!response.body) {
      throw new LlmError("模型服务未返回响应体", EMPTY_RESPONSE_CODE);
    }
    return response;
  }
}

function serializeRequest(options) {
  const messages = [];
  if (options.system) messages.push({ role: "system", content: options.system });
  for (const message of options.messages) messages.push(...serializeMessage(message));
  return {
    model: options.model,
    messages,
    stream: true,
    ...(options.tools?.length ? {
      tools: options.tools.map((tool) => ({
        type: "function",
        function: {
          name: tool.name,
          description: tool.description,
          parameters: tool.parameters,
        },
      })),
    } : {}),
    ...(options.temperature === undefined ? {} : { temperature: options.temperature }),
    ...(options.maxTokens === undefined ? {} : { max_tokens: options.maxTokens }),
    ...(options.stop === undefined ? {} : { stop: options.stop }),
  };
}

function serializeMessage(message) {
  assertTextOnly(message.content);
  const text = flattenText(message.content);
  if (message.role === "system") {
    return text ? [{ role: "system", content: text }] : [];
  }
  if (message.role === "tool") {
    return [{ role: "tool", tool_call_id: String(message.toolCallId), content: text || "(no output)" }];
  }
  if (message.role === "developer") {
    // Tool declarations are already carried in the top-level tools field.
    return text ? [{ role: "system", content: text }] : [];
  }
  if (message.role === "assistant") {
    const calls = message.content
      .filter((block) => block.type === "tool-call")
      .map((block) => ({
        id: String(block.id),
        type: "function",
        function: { name: block.name, arguments: block.arguments },
      }));
    return [{
      role: "assistant",
      content: text,
      ...(calls.length ? { tool_calls: calls } : {}),
    }];
  }
  return [{ role: "user", content: text }];
}

function flattenText(blocks) {
  return blocks
    .filter((block) => block.type === "text")
    .map((block) => block.text)
    .join("");
}

function assertTextOnly(blocks) {
  if (blocks.some((block) => block.type === "image")) {
    throw new LlmError("当前公文 Agent Loop 仅支持文本上下文", "UNSUPPORTED_CONTENT");
  }
}

async function *readSse(body) {
  const decoder = new TextDecoder();
  let buffer = "";
  for await (const chunk of body) {
    buffer += decoder.decode(chunk, { stream: true }).replace(/\r\n/g, "\n");
    let boundary;
    while ((boundary = buffer.indexOf("\n\n")) >= 0) {
      const frame = buffer.slice(0, boundary);
      buffer = buffer.slice(boundary + 2);
      const data = frame.split("\n")
        .filter((line) => line.startsWith("data:"))
        .map((line) => line.slice(5).trimStart())
        .join("\n");
      if (data) yield data;
    }
  }
  buffer += decoder.decode();
  const data = buffer.split("\n")
    .filter((line) => line.startsWith("data:"))
    .map((line) => line.slice(5).trimStart())
    .join("\n");
  if (data) yield data;
}

async function *translateSse(payloads) {
  let nextIndex = 0;
  let text;
  let reasoning;
  let reasoningCharacters = 0;
  let reportedReasoning = 0;
  const tools = new Map();
  const order = [];
  let finish;
  let usage;

  const open = (kind) => {
    const block = { index: nextIndex++, kind, text: "" };
    order.push(block);
    return block;
  };
  const flush = function *() {
    for (const block of order) {
      const value = block.kind === "text"
        ? { type: "text", text: block.text }
        : block.kind === "reasoning"
          ? { type: "reasoning", text: block.text }
          : {
              type: "tool-call",
              id: ToolCallId(block.id),
              name: block.name || "",
              arguments: block.text,
            };
      yield { type: "block-end", index: block.index, block: value };
    }
    if (usage) yield { type: "usage", usage };
    const reason = finish || { kind: "stop" };
    yield {
      type: "finish",
      reason: reason.kind === "stop" && order.length === 0
        ? {
            kind: "error",
            failure: { code: EMPTY_RESPONSE_CODE, message: "模型返回了空响应" },
          }
        : reason,
    };
  };

  for await (const payload of payloads) {
    if (payload === "[DONE]") {
      yield* flush();
      return;
    }
    let chunk;
    try {
      chunk = JSON.parse(payload);
    } catch {
      throw new LlmError("无法解析模型 SSE：" + payload.slice(0, 120), "MALFORMED_RESPONSE");
    }
    if (chunk?.error) {
      throw new LlmError(
        chunk.error.message || "模型流返回错误",
        String(chunk.error.code || "PROVIDER_ERROR"),
      );
    }
    for (const choice of chunk?.choices || []) {
      const delta = choice.delta || {};
      if (typeof delta.reasoning_content === "string" && delta.reasoning_content) {
        if (!reasoning) {
          reasoning = open("reasoning");
          yield { type: "block-start", index: reasoning.index, blockType: "reasoning" };
        }
        reasoning.text += delta.reasoning_content;
        reasoningCharacters += delta.reasoning_content.length;
        if (reportedReasoning === 0 || reasoningCharacters - reportedReasoning >= 160) {
          reportedReasoning = reasoningCharacters;
          report({ type: "reasoning_activity", characters: reasoningCharacters });
        }
        yield {
          type: "reasoning-delta",
          index: reasoning.index,
          text: delta.reasoning_content,
        };
      }
      if (typeof delta.content === "string" && delta.content) {
        if (!text) {
          text = open("text");
          yield { type: "block-start", index: text.index, blockType: "text" };
        }
        text.text += delta.content;
        report({ type: "model_delta", delta: delta.content });
        yield { type: "text-delta", index: text.index, text: delta.content };
      }
      for (const call of delta.tool_calls || []) {
        let block = tools.get(call.index);
        if (!block) {
          block = open("tool-call");
          block.id = call.id || "call_" + crypto.randomUUID();
          block.name = call.function?.name;
          tools.set(call.index, block);
          if (block.name) report({ type: "tool_call", name: block.name });
          yield { type: "block-start", index: block.index, blockType: "tool-call" };
        }
        if (call.id) block.id = call.id;
        if (call.function?.name) block.name = call.function.name;
        if (call.function?.name) report({ type: "tool_call", name: call.function.name });
        const fragment = call.function?.arguments || "";
        block.text += fragment;
        yield {
          type: "tool-call-delta",
          index: block.index,
          id: ToolCallId(block.id),
          ...(block.name ? { name: block.name } : {}),
          argumentsDelta: fragment,
        };
      }
      if (choice.finish_reason) finish = mapFinish(choice.finish_reason);
    }
    if (chunk?.usage) usage = mapUsage(chunk.usage);
  }
  if (finish) {
    yield* flush();
    return;
  }
  throw new LlmError("模型流在结束标记前断开", "STREAM_CLOSED");
}

function report(event) {
  process.stderr.write("QZZN_EVENT " + JSON.stringify(event) + "\n");
}

function mapFinish(reason) {
  if (reason === "stop") return { kind: "stop" };
  if (reason === "tool_calls" || reason === "function_call") return { kind: "tool-calls" };
  if (reason === "length") return { kind: "max-tokens" };
  return {
    kind: "error",
    failure: {
      code: String(reason).toUpperCase(),
      message: "模型停止：" + reason,
    },
  };
}

function mapUsage(value) {
  const cached = value.prompt_tokens_details?.cached_tokens;
  const reasoning = value.completion_tokens_details?.reasoning_tokens;
  return {
    inputTokens: Math.max(0, Number(value.prompt_tokens || 0) - Number(cached || 0)),
    outputTokens: Number(value.completion_tokens || 0),
    ...(cached === undefined ? {} : { cacheReadTokens: Number(cached) }),
    ...(reasoning === undefined ? {} : { reasoningTokens: Number(reasoning) }),
  };
}

function errorCode(status, providerCode, message) {
  const detail = (providerCode + " " + message).toLowerCase();
  if (status === 401 || status === 403) return "AUTH";
  if (status === 429) return detail.includes("quota") ? "QUOTA" : "RATE_LIMIT";
  if (status >= 500) return "SERVER_ERROR";
  if (detail.includes("context") && (detail.includes("length") || detail.includes("window"))) {
    return "CONTEXT_WINDOW_EXCEEDED";
  }
  return status === 400 ? "INVALID_REQUEST" : "PROVIDER_ERROR";
}
