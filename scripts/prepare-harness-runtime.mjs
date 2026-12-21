import { copyFile, mkdir, readFile, rm } from "node:fs/promises";
import { spawn } from "node:child_process";
import { isAbsolute, relative, resolve } from "node:path";
import { create } from "tar";

const root = resolve(import.meta.dirname, "..");
const destination = resolve(root, "harness", "runtime-dist");
const archive = resolve(root, "harness", "runtime-dist.tgz");
const harnessRoot = resolve(root, "harness");
const relativeDestination = relative(harnessRoot, destination);
if (!relativeDestination || relativeDestination.startsWith("..") || isAbsolute(relativeDestination)) throw new Error("拒绝清理未验证的 Harness 目标目录");
const source = resolve(root, "apps", "harness-sidecar");
const upstream = JSON.parse(await readFile(resolve(harnessRoot, "upstream.lock.json"), "utf8"));
const manifest = JSON.parse(await readFile(resolve(source, "package.json"), "utf8"));
if (manifest.dependencies["@deepseek-ai/dsh-agent-loop"] !== upstream.version) {
  throw new Error("Harness 依赖版本和上游版本记录不一致");
}
await mkdir(destination, { recursive: true });
for (const file of ["package.json", "package-lock.json", "run.mjs", "openai-adapter.mjs", "rust-stdio.mjs"]) {
  await copyFile(resolve(source, file), resolve(destination, file));
}
await run(process.platform === "win32" ? "npm.cmd" : "npm", ["ci", "--omit=dev", "--strict-peer-deps", "--ignore-scripts", "--no-bin-links", "--no-audit", "--no-fund"], destination);
await rm(archive, { force: true });
await create({ cwd: destination, file: archive, gzip: true, portable: true }, ["package.json", "package-lock.json", "run.mjs", "openai-adapter.mjs", "rust-stdio.mjs", "node_modules"]);

function run(command, args, cwd) {
  return new Promise((done, reject) => {
    const child = spawn(command, args, { cwd, stdio: "inherit", shell: process.platform === "win32" });
    child.once("error", reject); child.once("close", (code) => code === 0 ? done() : reject(new Error(`${command} 退出码 ${code}`)));
  });
}
