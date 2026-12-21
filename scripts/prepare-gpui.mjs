import { spawnSync } from "node:child_process";
import { homedir } from "node:os";
import { chmodSync, copyFileSync, existsSync, mkdirSync, readdirSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const crate = join(root, "apps/gpui");
const cargo = process.env.CARGO || "cargo";
const development = process.argv.includes("--dev");
// Keep developer folders out of release binaries, including compiler panic locations.
if (!development && process.argv.includes("--standalone")) {
  process.env.QZZN_PACKAGE_BUILD = "1";
  const home = homedir();
  const remap = [
    [home, "/builder"],
    [process.env.CARGO_HOME || join(home, ".cargo"), "/cargo"],
    [resolve(root), "/src/govdoc-assistant"],
    [process.env.CARGO_TARGET_DIR || join(crate, "target"), "/build/target"],
  ];
  const flags = process.env.CARGO_ENCODED_RUSTFLAGS?.split("\x1f") ??
    (process.env.RUSTFLAGS || "").split(/\s+/).filter(Boolean);
  for (const [from, to] of remap) {
    flags.push("--remap-path-prefix=" + resolve(from) + "=" + to);
  }
  process.env.CARGO_ENCODED_RUSTFLAGS = flags.join("\x1f");
}
function run(program, args, capture = false) {
  const result = spawnSync(program, args, {
    cwd: crate,
    stdio: capture ? ["ignore", "pipe", "inherit"] : "inherit",
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(program + " 构建失败");
  return result.stdout;
}
run(cargo, ["build", "--locked", ...(process.argv.includes("--standalone") ? [] : ["--features", "electron-bridge"]), ...(development ? [] : ["--release"])]);
const host = run(process.env.RUSTC || "rustc", ["-vV"], true).match(/^host: (.+)$/m)?.[1];
const metadata = JSON.parse(
  run(cargo, ["metadata", "--locked", "--format-version", "1", "--filter-platform", host], true),
);
const binary = process.platform === "win32" ? "qzzn-desktop.exe" : "qzzn-desktop";
const out = process.argv.includes("--standalone") ? join(metadata.target_directory, "native-bundle") : join(root, "apps/desktop/build/gpui");
// macOS notification services require a real app bundle for the native process.
const bundle = join(out, "QzznDesktop.app", "Contents");
const binDir = process.platform === "darwin" ? join(bundle, "MacOS") : out;
mkdirSync(binDir, { recursive: true });
if (process.platform === "darwin") {
  copyFileSync(join(crate, "Info.plist"), join(bundle, "Info.plist"));
}
copyFileSync(join(metadata.target_directory, development ? "debug" : "release", binary), join(binDir, binary));
chmodSync(join(binDir, binary), 0o755);
const active = new Set(
  run(
    cargo,
    ["tree", "--locked", "--target", host, "--edges", "normal", "--prefix", "none", "--format", "{p}"],
    true,
  )
    .split("\n")
    .map((line) => line.replace(/ \(.*$/, "").trim()),
);
const notices = [];
const missing = [];
const supplements = join(root, "apps/desktop/about/licenses");
for (const pkg of metadata.packages) {
  if (!pkg.source || !active.has(pkg.name + " v" + pkg.version)) continue;
  const source = dirname(pkg.manifest_path),
    name = pkg.name + "-" + pkg.version;
  const licenses = readdirSync(source, { withFileTypes: true })
    .filter((f) => f.isFile() && /^(licen[cs]e|copyright|notice|copying|unlicense)([._-].*)?$/i.test(f.name))
    .map((f) => join(source, f.name));
  if (pkg.license_file && existsSync(resolve(source, pkg.license_file)))
    licenses.push(resolve(source, pkg.license_file));
  // Several workspace crates omit the repository's shared license from their tarball.
  if (!licenses.length) {
    const terms = (pkg.license || "").split(/ OR |\//);
    if (terms.includes("Apache-2.0")) licenses.push(join(supplements, "Apache-2.0.txt"));
    else if (terms.includes("MPL-2.0")) licenses.push(join(supplements, "MPL-2.0.txt"));
    else if (pkg.license === "MIT") {
      if (["adobe-cmap-parser-0.4.1", "type1-encoding-parser-0.1.1", "pdf-extract-0.10.0"].includes(name))
        licenses.push(join(supplements, "pdf-extract-MIT.txt"));
      else if (pkg.repository === "https://github.com/madsmtm/objc2")
        licenses.push(join(supplements, "objc2-MIT.txt"), join(supplements, "objc2-NOTICE.md"));
      else if (/^rust-i18n-(macro|support)-4\.2\.4$/.test(name))
        licenses.push(join(supplements, "rust-i18n-4.2.4.txt"));
      else if (["taffy-0.16.1", "seahash-4.1.0"].includes(name))
        licenses.push(join(supplements, name + ".txt"));
    }
    if (!licenses.length) missing.push(name);
  }
  const dest = join(out, "licenses", name);
  mkdirSync(dest, { recursive: true });
  for (const path of new Set(licenses)) copyFileSync(path, join(dest, basename(path)));
  notices.push(name + "  " + (pkg.license || "参见许可文件") + "  " + (pkg.repository || ""));
}
writeFileSync(join(out, "licenses", "INDEX.txt"), notices.sort().join("\n") + "\n");

// The bundled native navigation uses the same Lucide artwork as the original desktop interface.
copyFileSync(join(supplements, "lucide.txt"), join(out, "licenses/LUCIDE-LICENSE.txt"));

if (missing.length) {
  const message = "未找到以下 Rust 依赖的许可正文：" + missing.join(", ");
  if (!development) throw new Error(message);
  console.warn(message);
}
