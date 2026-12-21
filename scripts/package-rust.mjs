// Native Rust app with one isolated Node runtime for on-demand DSH writing.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, cpSync, copyFileSync, readFileSync, mkdtempSync, renameSync, rmSync, readdirSync, symlinkSync } from "node:fs";
import { join, dirname, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const run = (cmd, args) => execFileSync(cmd, args, {cwd:root, stdio:"inherit"});
const mac = process.platform === "darwin";
const dmg = process.argv.includes("--dmg");
if (dmg && !mac) throw new Error("请在 macOS 上制作 DMG");
const version = JSON.parse(readFileSync(join(root,"package.json"),"utf8")).version;
const upstream = JSON.parse(readFileSync(join(root,"harness/upstream.lock.json"),"utf8"));
const release = join(root, "release", "rust-" + version + "-dsh-" + upstream.version);
const [major, minor, patch] = process.versions.node.split(".").map(Number);
if (!(major === 24 && (minor > 22 || minor === 22 && patch >= 3) ||
      major === 26 && (minor > 13 || minor === 13 && patch >= 1) || major > 26)) {
  throw new Error("DSH 需要官方 Node.js ^24.22.3 或 >=26.13.1 发行包");
}
const nodeDir = dirname(process.execPath);
const license = [join(nodeDir,"../LICENSE"),join(nodeDir,"LICENSE"),join(nodeDir,"LICENSE.txt"),join(nodeDir,"../share/doc/node/LICENSE")]
  .find(p => existsSync(p) && /Node\.js/i.test(readFileSync(p,"utf8")));
if (!license) throw new Error("未找到 Node.js 原始许可，请使用官方独立发行包");
mkdirSync(release, {recursive:true});
const temp = mkdtempSync(join(release, ".package-"));
const cargo = process.env.CARGO || "cargo";
const target = JSON.parse(execFileSync(cargo, ["metadata","--no-deps","--format-version","1","--locked"], {cwd:join(root,"apps/gpui"),encoding:"utf8"})).target_directory;
const out = join(target, "native-bundle");
const name = "求知指南公文助手" + (mac?".app":"");
const app = join(temp, name);
try {
  run(process.execPath, ["scripts/prepare-gpui.mjs","--standalone"]);
  const resources = mac ? join(app,"Contents/Resources") : join(app,"resources");
  const licenses = join(resources,"licenses");
  if (mac) cpSync(join(out,"QzznDesktop.app"), app, {recursive:true});
  mkdirSync(licenses, {recursive:true});
  if (!mac) {
    const exe = process.platform === "win32" ? "qzzn-desktop.exe" : "qzzn-desktop";
    copyFileSync(join(out,exe),join(app,exe));
  }
  run(process.execPath, ["scripts/prepare-harness-runtime.mjs"]);
  const harness = join(resources,"harness");
  const node = join(harness, process.platform === "win32" ? "node.exe" : "node");
  const staging = join(root,"harness/runtime-dist");
  mkdirSync(harness);
  for (const file of ["package.json","package-lock.json","run.mjs","openai-adapter.mjs","rust-stdio.mjs","node_modules"]) {
    cpSync(join(staging,file),join(harness,file),{
      recursive:true,
      // Zod ships sample credentials and URLs as test cases. They are not runtime files.
      filter: path => !/^node_modules\/zod\/src\/.*\/tests\/.*\.test\.ts$/.test(relative(staging,path).split(sep).join("/")),
    });
  }
  copyFileSync(join(root,"harness/upstream.lock.json"),join(harness,"upstream.lock.json"));
  copyFileSync(process.execPath,node);
  copyFileSync(license,join(licenses,"Node-"+process.version+"-LICENSE.txt"));
  const inventory = JSON.parse(readFileSync(join(harness,"package-lock.json"),"utf8")).packages;
  for (const [dir, pkg] of Object.entries(inventory)) {
    if (!dir) continue;
    if (!readdirSync(join(harness,dir)).some(f=>/^(license|copying)/i.test(f))) throw new Error("缺少许可文件 " + dir);
    if (dir.includes("@deepseek-ai/dsh-") && pkg.version !== upstream.version) throw new Error("DSH 版本不匹配 " + dir);
  }
  if (mac) run("/usr/bin/codesign",["--force","--sign","-",node]);
  for (const file of ["LICENSE","COMMERCIAL.md","THIRD_PARTY_NOTICES.md"]) copyFileSync(join(root,file),join(licenses,file));
  for (const file of ["LUCIDE-LICENSE.txt","INDEX.txt"]) copyFileSync(join(out,"licenses",file),join(licenses,file));
  for (const line of readFileSync(join(licenses,"INDEX.txt"),"utf8").trim().split("\n")) {
    const crate = line.split("  ")[0];
    const src = join(out,"licenses",crate);
    if (!readdirSync(src).length) throw new Error("缺少许可文件 " + crate);
    cpSync(src,join(licenses,crate),{recursive:true});
  }
  for (const dir of readdirSync(join(root,"skills/official"))) {
    const path = join(root,"skills/official",dir,"NOTICE");
    if (existsSync(path)) copyFileSync(path,join(licenses,dir+"-NOTICE.txt"));
  }
  if (mac) {
    if (process.arch==="arm64") {
      const asr = join(root,"apps/desktop/build/qwen-asr");
      if (!["qwen-asr","qwen-decode"].every(f=>existsSync(join(asr,f)))) run(process.execPath,["scripts/prepare-qwen-runtime.mjs"]);
      mkdirSync(join(resources,"qwen-asr"));
      for (const file of ["qwen-asr","qwen-decode"]) copyFileSync(join(asr,file),join(resources,"qwen-asr",file));
    }
    const icons=join(temp,"AppIcon.iconset");
    mkdirSync(icons);
    for(const size of [16,32,128,256,512]) for(const scale of [1,2]){
      const pixels=String(size*scale);
      execFileSync("/usr/bin/sips",["-z",pixels,pixels,join(root,"apps/desktop/build/icon.png"),"--out",join(icons,"icon_"+size+"x"+size+(scale===2?"@2x":"")+".png")]);
    }
    run("/usr/bin/iconutil",["-c","icns",icons,"-o",join(resources,"AppIcon.icns")]);
    const plist=join(app,"Contents/Info.plist");
    run("/usr/bin/plutil",["-replace","CFBundleIdentifier","-string","com.qzzn.govdoc.rust",plist]);
    for (const [key,value] of [["CFBundleIconFile","AppIcon"],["CFBundleShortVersionString",version.split("-")[0]],["CFBundleVersion",version.match(/\d+$/)[0]]]) {
      run("/usr/bin/plutil",["-insert",key,"-string",value,plist]);
    }
    run("/usr/bin/codesign",["--force","--sign","-",app]);
    run("/usr/bin/codesign",["--verify","--strict","--deep",app]);
  }
  const dest = join(release,name);
  if (existsSync(dest)) renameSync(dest,join(release,"previous-"+Date.now()+"-"+name));
  renameSync(app,dest);
  if (dmg) {
    const disk = join(temp,"installer");
    mkdirSync(disk);
    run("/usr/bin/ditto",["--norsrc","--noextattr",dest,join(disk,name)]);
    symlinkSync("/Applications",join(disk,"Applications"));
    const output = join(release,"govdoc-assistant-"+version+"-macos-"+process.arch+".dmg");
    run("/usr/bin/hdiutil",["create","-srcfolder",disk,"-fs","HFS+","-format","UDZO","-volname","求知指南公文助手",output]);
    run("/usr/bin/hdiutil",["verify",output]);
  }
  console.log(dest);
} finally {
  rmSync(temp,{recursive:true,force:true});
}
