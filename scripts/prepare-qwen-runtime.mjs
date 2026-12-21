// Build-time only. Users get a native helper, never a toolchain or a shell installer.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { extract } from "tar";

if (process.platform !== "darwin") process.exit(0);
const revision = "924694251d9e0f18e5d86bbd06aa3ab5f870002d";
const digest = "c197e4381a14019f254b910260fdbae08ea28fdfb7ec3003dbf22560f37f839f";
const build = resolve(import.meta.dirname, "../apps/desktop/build/qwen-asr");
const tmp = await mkdtemp(join(tmpdir(), "qzzn-qwen-build-"));
try {
  const archive = process.argv[2] ? resolve(process.argv[2]) : join(tmp, "source.tar.gz");
  if (!process.argv[2]) execFileSync("/usr/bin/curl", ["-q", "--proto", "=https", "-fsS", "--retry", "2", "--max-time", "180",
    "-o", archive, "https://codeload.github.com/antirez/qwen-asr/tar.gz/" + revision]);
  if (createHash("sha256").update(await readFile(archive)).digest("hex") !== digest) throw Error("qwen-asr 源码校验失败");
  await extract({ file: archive, cwd: tmp, strip: 1, filter: name => /^qwen-asr-[a-f0-9]+\/(main\.c|qwen_asr[\w]*\.[ch])$/.test(name) });
  await mkdir(build, { recursive: true });
  const target = ["-arch", "arm64", "-mmacosx-version-min=13.0", "-O3"];
  const files = ["main", "qwen_asr", "qwen_asr_kernels", "qwen_asr_kernels_generic", "qwen_asr_kernels_neon", "qwen_asr_kernels_avx",
    "qwen_asr_audio", "qwen_asr_encoder", "qwen_asr_decoder", "qwen_asr_tokenizer", "qwen_asr_safetensors"];
  execFileSync("/usr/bin/clang", [...target, "-ffast-math", "-DUSE_BLAS", "-Wno-deprecated-declarations",
    ...files.map(x => x + ".c"), "-framework", "Accelerate", "-o", join(build, "qwen-asr")], { cwd: tmp, stdio: "inherit" });
  execFileSync("/usr/bin/clang", [...target, "-fobjc-arc", join(import.meta.dirname, "qwen-decode.m"),
    "-framework", "AVFoundation", "-framework", "CoreMedia", "-framework", "Foundation", "-o", join(build, "qwen-decode")], { stdio: "inherit" });
  for (const file of ["qwen-asr", "qwen-decode"]) execFileSync("/usr/bin/codesign", ["--force", "--sign", "-", join(build, file)]);
} finally {
  await rm(tmp, { recursive: true, force: true });
}
