import { randomUUID } from "node:crypto";
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { Context } from "@deepseek-ai/cordis";
import AgentRegistry from "@deepseek-ai/dsh-agent";
import AgentLoop from "@deepseek-ai/dsh-agent-loop";
import LlmRuntime, { createUserMessage } from "@deepseek-ai/dsh-llm";
import { SessionId } from "@deepseek-ai/dsh-session";
import SessionStore from "@deepseek-ai/dsh-session-store";
import SessionData from "@deepseek-ai/dsh-session-data-persisted";
import SessionProjectionRegistry from "@deepseek-ai/dsh-session-projection";
import SystemPrompt from "@deepseek-ai/dsh-system-prompt";
import * as NativeToolRegistry from "@deepseek-ai/dsh-tool-registry-native";
import ToolRuntime from "@deepseek-ai/dsh-tools";
import { OpenAICompatibleAdapter } from "./openai-adapter.mjs";

const required = (name) => {
  const value = process.env[name]; if (!value) throw new Error(`缺少运行参数 ${name}`); return value;
};

const native = process.argv.includes("--rust-stdio") ? await import("./rust-stdio.mjs") : null;
const init = await native?.rpc("init");
const provider = native ? "rust" : required("QZZN_HARNESS_PROVIDER");
const model = init?.model ?? required("QZZN_HARNESS_MODEL");
const prompt = init?.prompt ?? required("QZZN_HARNESS_PROMPT");
const sessionRoot = native ? null : required("QZZN_HARNESS_SESSION_ROOT");
let result;
const ctx = new Context();
const report = (event) => process.stderr.write("QZZN_EVENT " + JSON.stringify(event) + "\n");

try {
  report({ type: "stage", message: "正在启动 Harness Agent Loop" });
  await ctx.plugin(LlmRuntime);
  await ctx.plugin(SessionStore);
  await ctx.plugin(SessionData);
  await ctx.plugin(SessionProjectionRegistry);
  await ctx.plugin(SystemPrompt, {
    includeHarnessIdentity: true,
    includeRuntimeContext: false,
    persona: "你是求知指南公文助手的公文起草智能体。必须先核对任务上下文，并按需调用本地公文工具检索证据。检索结果不足但本地知识库可能存在关键依据时，调用 request_document_access 说明需要查什么和为什么，由用户决定是否临时授权；不得自行绕过或扩大权限。不得编造政策、数字、单位或人名；用户拒绝或没有资料时明确标注“待核实”。最终只输出完整公文正文，不输出分析过程。",
  });
  await ctx.plugin(ToolRuntime);
  await ctx.plugin(NativeToolRegistry);
  await ctx.plugin(AgentRegistry);
  await ctx.plugin(AgentLoop, { maxParallelToolCalls: 2 });
  ctx.llm.registerAdapter([provider], new OpenAICompatibleAdapter(native ? { transport: native.modelRequest } : {
    baseURL: required("QZZN_GATEWAY_URL") + "/harness-model",
    apiKey: required("QZZN_CAPABILITY_TOKEN"),
    runId: required("QZZN_AGENT_RUN_ID"),
  }));
  registerQzznTools(ctx);

  const sessionId = SessionId(`qzzn-${process.env.QZZN_AGENT_RUN_ID || randomUUID()}`);
  const handle = await ctx.agents.create({ sessionId, meta: { cwd: process.cwd() }, agentOptions: { provider, model } });
  report({ type: "stage", message: "Agent 已就绪，开始读取任务与材料" });
  await handle.agent.whenIdle(); const firstSeq = handle.agent.session.seq;
  handle.agent.followup(createUserMessage({ content: [{ type: "text", text: prompt }], source: { kind: "user" } }));
  await handle.agent.whenIdle();
  report({ type: "stage", message: "Agent Loop 已完成，正在保存运行记录" });
  const events = handle.agent.session.snapshotEvents(firstSeq);
  const final = events.findLast((event) => event.type === "assistant/message");
  const outcome = events.findLast((event) => event.type === "turn/end");
  const content = final?.type === "assistant/message" ? final.data.message.content.filter((block) => block.type === "text").map((block) => block.text).join("") : "";
  if (sessionRoot) {
    await mkdir(sessionRoot, { recursive: true });
    await writeFile(join(sessionRoot, `${sessionId}.jsonl`), `${handle.agent.session.snapshotEvents().map((event) => JSON.stringify(event)).join("\n")}\n`, { encoding: "utf8", mode: 0o600 });
  }
  await handle.dispose();
  if (outcome?.type === "turn/end" && outcome.data.reason.kind === "error") throw new Error(`${outcome.data.reason.error.code}: ${outcome.data.reason.error.message}`);
  if (!content) throw new Error("Agent Loop 未产生最终正文");
  if (native) result = content;
  else process.stdout.write(`${content}\n`);
} catch (error) {
  const detail = error instanceof Error ? (error.stack || error.message) : String(error);
  process.stderr.write(`qzzn-harness: ${detail}\n`); process.exitCode = 1;
} finally {
  await ctx.fiber.dispose();
}
if (native) {
  if (!result) process.exit(1);
  native.finish(result);
}

function registerQzznTools(context) {
  const local = async (path, init = {}) => {
    report({ type: "tool", message: toolMessage(path) });
    if (native) return native.rpc("tool", { path, body: init.body ? JSON.parse(init.body) : null });
    const base = required("QZZN_GATEWAY_URL");
    const token = required("QZZN_CAPABILITY_TOKEN");
    const runId = required("QZZN_AGENT_RUN_ID");
    const response = await fetch(base + path, { ...init, headers: {
      authorization: `Bearer ${token}`, "x-qzzn-agent-run": runId,
      ...(init.body ? { "content-type": "application/json" } : {}),
    } });
    const value = await response.text();
    if (!response.ok) throw new Error(`本地公文工具失败（HTTP ${response.status}）：${value}`);
    return value;
  };
  const output = () => ({ schema: { type: "string" }, render: (_args, value) => [{ type: "text", text: value }] });
  context.tools.register({ name: "search_govdocs", description: native ? "仅检索本次授权材料，缺少其他依据时可申请补充授权。" : "检索本地知识库中的历史公文、政策、写作规则和单位材料，返回可追溯来源。起草涉及事实或依据时优先调用。", parameters: { type: "object", properties: { query: { type: "string", description: "检索问题" }, topK: { type: "integer", minimum: 1, maximum: 12 } }, required: ["query"] }, output: output(), execute: ({ query, topK = 8 }) => local(`/harness-tools/search?q=${encodeURIComponent(query)}&topK=${topK}`) });
  context.tools.register({ name: "get_task_context", description: "读取本次公文任务的完整字段与已有版本摘要。", parameters: { type: "object", properties: { taskId: { type: "string" } }, required: ["taskId"] }, output: output(), execute: ({ taskId }) => local(`/harness-tools/tasks/${encodeURIComponent(taskId)}`) });
  context.tools.register({ name: "get_organization_profile", description: "读取发文单位画像，用于统一机构名称、层级、地域和行文口径。", parameters: { type: "object", properties: { organizationId: { type: "string" } }, required: ["organizationId"] }, output: output(), execute: ({ organizationId }) => local(`/harness-tools/organizations/${encodeURIComponent(organizationId)}`) });
  context.tools.register({ name: "get_document", description: native ? "按资料 ID 读取本次授权片段。" : "按资料 ID 读取本地原文。仅在检索摘录不足以支撑表述时调用。", parameters: { type: "object", properties: { documentId: { type: "string" } }, required: ["documentId"] }, output: output(), execute: ({ documentId }) => local(`/harness-tools/documents/${encodeURIComponent(documentId)}`) });
  context.tools.register({ name: "request_document_access", description: "现有授权资料不足时，向用户申请临时调阅知识库中的其他资料。系统只在本机搜索候选项，必须等待用户批准；不要重复申请已经被拒绝的同一资料。", parameters: { type: "object", properties: {
    query: { type: "string", description: "希望在本地知识库检索的具体主题或事实" }, reason: { type: "string", description: "为什么当前文稿必须补充这类资料" }, neededFact: { type: "string", description: "准备核实或支撑的具体表述" }
  }, required: ["query", "reason"] }, output: output(), execute: (args) => local("/harness-tools/access-requests", { method: "POST", body: JSON.stringify(args) }) });
}

function toolMessage(path) {
  if (path.startsWith("/harness-tools/search")) return "正在检索本地知识库";
  if (path.includes("/tasks/")) return "正在读取本次写作任务";
  if (path.includes("/organizations/")) return "正在读取单位画像";
  if (path.includes("/documents/")) return "正在核对本次必备素材";
  if (path.includes("/access-requests")) return "现有证据不足，正在向用户申请补充资料权限";
  return "正在调用本地资料工具";
}
