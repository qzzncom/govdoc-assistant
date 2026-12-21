// Private, bidirectional JSON Lines channel. No server, secrets or document paths.
import { createInterface } from "node:readline";

const replies = createInterface({ input: process.stdin });
const pending = new Map();
let next = 0;

replies.on("line", (line) => {
  const { id, value } = JSON.parse(line);
  const resolve = pending.get(id);
  if (!resolve) throw new Error("无效的 Rust 响应");
  pending.delete(id);
  resolve(value);
});
// Parent exit (including an abnormal one) must also end an idle agent.
replies.on("close", () => process.exit(1));

export function rpc(kind, data) {
  const id = ++next;
  return new Promise((resolve) => {
    pending.set(id, resolve);
    process.stdout.write(JSON.stringify({ id, kind, data }) + "\n");
  });
}

export async function modelRequest(payload) {
  const raw = await rpc("model", payload);
  // Some OpenAI-compatible local servers ignore stream=true.
  if (!raw.trimStart().startsWith("{")) return new Response(raw);
  const { choices, usage, error } = JSON.parse(raw);
  const chunks = choices?.map(({ message, finish_reason }) => {
    const calls = message?.tool_calls?.map((call, index) => ({ ...call, index }));
    return {
      delta: { ...message, tool_calls: calls },
      finish_reason: finish_reason || (calls?.length ? "tool_calls" : "stop"),
    };
  });
  return new Response("data: " + JSON.stringify({ choices: chunks, usage, error }) + "\n\ndata: [DONE]\n\n");
}

export function finish(content) {
  process.stdout.write(JSON.stringify({ kind: "done", content }) + "\n", () => process.exit(0));
}
