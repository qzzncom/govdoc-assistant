# 公文助手第三方组件与版权声明 · Third-party notices

公文助手自有代码采用 AGPL-3.0-only 或单独签署的商业许可，详见随附的 LICENSE 和 COMMERCIAL.md。

本声明说明公文助手使用了哪些第三方软件、模型和设计资料。各组件保留原作者的版权和许可。公文助手自有代码的使用条件不改变任何第三方许可，也不限制您依原许可单独使用这些组件的权利。

## 中文索引

不同平台和版本包含的组件有所不同。请在应用“关于 → 开源组件与版权”中查阅随版本提供的许可原文，或查看安装包资源目录。下文保留上游版权声明及许可原文。

| 用途 | 主要组件 | 来源与许可 |
| --- | --- | --- |
| 桌面界面 | GPUI、GPUI Kit、Electron、React、Lucide | GPUI 系列为 Apache-2.0，Electron 和 React 为 MIT。Lucide 含 ISC 与 MIT 部分。Chromium 另附声明 |
| 文档与表格 | docx、ExcelJS、Mammoth、docx-preview、pdf-parse、JSZip、tar | 分别涉及 MIT、BSD-2-Clause、Apache-2.0 和 BlueOak-1.0.0。JSZip 选用 MIT。PDF.js 的字体等资源另有许可 |
| 写作运行时 | DeepSeek Harness、Cordis、Node.js | 智能体组件采用 MIT。原生版随附 Node.js 和其依赖的完整许可文本 |
| 录音与回听 | CPAL、Hound、Rodio、Symphonia | 前两者为 Apache-2.0，Rodio 为 MIT 或 Apache-2.0，Symphonia 为 MPL-2.0 |
| 本机转写 | qwen-asr、Qwen3-ASR、Standard ASR 及插件 | Apple 芯片版随附 MIT 引擎。模型单独下载，另可调用已有的外部工具，详见下文 |
| Windows 完整版 | Tesseract、Poppler、FFmpeg | 独立命令行工具，按各自版本及随附库的条款提供，见 bundled-tools 目录 |
| 公文版式与检索 | gongwen-gbt9704-skill、SAG-Wiki | 版式参数与检索算法有改编，保留 MIT 声明 |
| 设计参考 | PageIndex、Sepia | 参考目录索引和审改方法，具体来源见下文及技能 NOTICE |

## MPL-2.0 组件源码

当前 Rust 依赖中以下组件受 [Mozilla Public License 2.0](https://www.mozilla.org/MPL/2.0/) 约束。可通过下列链接下载相应版本的上游源码。安装包所含版本可在 `gpui/licenses/INDEX.txt` 中核对。

- [option-ext 0.2.0](https://crates.io/api/v1/crates/option-ext/0.2.0/download)
- [symphonia 0.5.5](https://crates.io/api/v1/crates/symphonia/0.5.5/download)
- [symphonia-bundle-mp3 0.5.5](https://crates.io/api/v1/crates/symphonia-bundle-mp3/0.5.5/download)
- [symphonia-core 0.5.5](https://crates.io/api/v1/crates/symphonia-core/0.5.5/download)
- [symphonia-metadata 0.5.5](https://crates.io/api/v1/crates/symphonia-metadata/0.5.5/download)

## 许可与来源明细

Third-party components retain their original licenses and copyright notices.
The AGPL or separate commercial license for QZZN code does not replace third-party licenses.

## DeepSeek Harness and Cordis

The desktop application embeds selected DeepSeek Harness core modules,
`0.3.0-rc.4` at commit `22a53e17f6b4c38096bfa655da76c46f2f9887b3`, under
the MIT License. The Cordis framework package, `@deepseek-ai/cordis`
`4.2.1`, is also under the MIT License. QZZN supplies the service
adapter and the application-specific tool registrations.

- DeepSeek Harness release: https://github.com/deepseek-ai/deepseek-harness/releases/tag/dsh-v0.3.0-rc.4
- Cordis package: https://www.npmjs.com/package/@deepseek-ai/cordis/v/4.2.1

The package versions and integrity hashes for the bundled sidecar are recorded
in `apps/harness-sidecar/package-lock.json`. The original license files ship
under `harness/` in the native resources (inside `harness-runtime.tgz` in the Electron package), including
`node_modules/@deepseek-ai/dsh-agent-loop/LICENSE` and
`node_modules/@deepseek-ai/cordis/LICENSE`.

The native Rust application starts a private [Node.js](https://nodejs.org/) executable only for the DSH loop. The distribution includes its original license and bundled third-party notices in `licenses/Node-v*-LICENSE.txt`. The Rust dependency list is in `licenses/INDEX.txt` alongside the individual notices. The native build excludes Electron, Chromium and React.

## Desktop and application dependencies

The following Electron-specific notices concern the compatibility build.

- Electron is MIT-licensed. Electron distributions include notices for Chromium
  and its third-party components. The packaging configuration copies Electron's
  `LICENSE` and `LICENSES.chromium.html` to `third-party-licenses/electron/`.
- Direct application dependencies include React, React DOM, docx and ExcelJS
  (MIT), pdf-parse and docx-preview (Apache-2.0), Mammoth (BSD-2-Clause),
  Lucide (ISC with MIT-licensed Feather portions), tar (BlueOak-1.0.0), and JSZip (MIT or GPL-3.0-or-later,
  used here under the MIT option). See `pnpm-lock.yaml` for resolved versions.
  The About window collects the installed desktop and Harness production
  dependencies at build time. It displays package versions, license identifiers,
  available authorship and original license/notice files, including transitive
  packages. Chromium notices can be opened from the same window.
- PDF.js includes separate licenses for CMaps, ICC profiles, standard fonts
  and WebAssembly libraries. Their original files are reproduced in About.
  The Skia license matches the [submodule used by @napi-rs/canvas 0.1.80](https://github.com/google/skia/blob/1fdbea293a53b270e3f5e74c92cc6670d68412ff/LICENSE).
- The saxes 5.0.1 npm distribution omits its full license. About includes the
  [upstream ISC notices for saxes and sax](https://github.com/lddubeau/saxes/blob/6ef6a275b20f19cb67808daf0d8f64e06aaf5b0e/LICENSE).

## antirez/qwen-asr

The Apple Silicon Mac distribution includes the qwen-asr command-line
program, built from the C sources with the system Accelerate framework.
The model weights are obtained separately. The CUDA and ROCm backends
are not included.

https://github.com/antirez/qwen-asr/tree/924694251d9e0f18e5d86bbd06aa3ab5f870002d

MIT License

Copyright (c) 2026 Salvatore Sanfilippo

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## Qwen/Qwen3-ASR-0.6B and Qwen/Qwen3-ASR-1.7B

Users can choose to download either speech recognition model separately.
The application installer does not contain the model weights.
Both checkpoints are provided under the Apache License, Version 2.0.

- [Qwen3-ASR-0.6B](https://www.modelscope.cn/models/Qwen/Qwen3-ASR-0.6B) at `3b885f72b1733a6a50dc17a597fb4135c3d656a0` · [License](https://huggingface.co/Qwen/Qwen3-ASR-0.6B)
- [Qwen3-ASR-1.7B](https://www.modelscope.cn/models/Qwen/Qwen3-ASR-1.7B) at `d69410f1c275f2b0fa60cbb9960edfcdb0ae0aec`

https://huggingface.co/Qwen/Qwen3-ASR-1.7B/tree/7278e1e70fe206f11671096ffdd38061171dd6e5

Attribution for the architecture and official checkpoint from the
std-qwen3asr-ane NOTICE linked below:

Copyright 2026 The Qwen team, Alibaba Group and the HuggingFace Inc. team.

## Standard ASR

The application can invoke an existing user installation of standard-asr.
The package and its dependencies are not bundled. The reference version
0.2.0.dev0 credits Yi-Ting Chiu and uses the Apache License, Version 2.0.

https://github.com/standard-voice/standard_asr/tree/4a70a91e54f23b2230e36dcab463e513631fee92

## std-qwen3asr-ane

The application can use this plugin through an existing installation of
Standard ASR. The plugin and its dependencies are not bundled. The reference
version 0.2.0a1 uses the Apache License, Version 2.0.

https://github.com/standard-voice/std_qwen3asr_ane/tree/3dd39990427f028372ed1542da205c7f4e5f6341
https://github.com/standard-voice/std_qwen3asr_ane/blob/3dd39990427f028372ed1542da205c7f4e5f6341/std_qwen3asr_ane/NOTICE

## Bundled Windows document and media tools

The Windows complete installer includes these separate command-line programs.
Their executable files, data files, and license texts are in `bundled-tools/`.

- Tesseract OCR 5.5.3.20260724, from the Windows build published at
  https://github.com/tesseract-ocr/tesseract/releases/tag/5.5.3 .
  Tesseract is licensed under Apache-2.0. The `chi_sim` and `eng` language
  files come from https://github.com/tesseract-ocr/tessdata_fast and are also
  licensed under Apache-2.0.
- Poppler 26.09.0 Windows build, from
  https://github.com/oschwartz10612/poppler-windows/releases/tag/v26.09.0-0 .
  Poppler source: https://gitlab.freedesktop.org/poppler/poppler . License and
  data-file notices are included in `bundled-tools/poppler/licenses/`.
- FFmpeg n8.1.3-20260921 LGPL shared Windows build, from
  https://github.com/BtbN/FFmpeg-Builds/releases . FFmpeg source:
  https://git.ffmpeg.org/ffmpeg.git . Build scripts:
  https://github.com/BtbN/FFmpeg-Builds . The LGPL-3.0 license text is
  included in `bundled-tools/ffmpeg/LICENSE.txt`.

For public distribution, verify the exact Windows binaries, data and linked
libraries against the notices and provide the corresponding sources and build
information required by their licenses. Generic upstream links identify the
projects. The matching source and build records are specific to each release.

## gongwen-gbt9704-skill

The built-in government-document layout engine adapts layout parameters and
validation ideas from `mizzlelover/gongwen-gbt9704-skill` version 2.0.0,
commit `dd1d6fb82900e8b3777095ff3c5bddcb5a671803`:

https://github.com/mizzlelover/gongwen-gbt9704-skill

The original project is licensed under the MIT License:

MIT License

Copyright (c) 2026 mizzlelover

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## Design references

- The built-in “机关文稿去 AI 味审改” skill credits Sepia (Nanako Tsai,
  MIT) as a design reference in its own `NOTICE`. See
  https://github.com/Nanako0129/sepia .

## SAG-Wiki quick search

The local search option adapts the query construction and passage ranking in
`core/src/text.rs` and `core/src/store.rs`, using ICU segmentation and the
application’s existing document permissions and source anchors.

[Upstream source](https://github.com/Zleap-AI/SAG-Wiki/tree/b6e87641becdce80767e66a06a69960caf0e23d7/core/src)

MIT License

Copyright (c) 2026 sag contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## PageIndex section tree

公文助手参考 PageIndex 的分层目录与选章方法，在本机以 TypeScript 和 SQLite 独立实现中文公文索引，未捆绑上游 Python SDK，也不连接 PageIndex Cloud。

[PageIndex 项目](https://github.com/VectifyAI/PageIndex) · [上游许可](https://github.com/VectifyAI/PageIndex/blob/main/LICENSE)

MIT License

Copyright (c) 2025 Vectify AI

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## GPUI 原生桌面界面

原生界面使用 Zed Industries 的 GPUI（Apache-2.0）、Longbridge 的 GPUI Kit、GPUI Base、GPUI Component 和图标资源（Apache-2.0）。麦克风通过 CPAL 调用操作系统音频设备，WAV 编码使用 Hound。会议回听使用 Rodio 和 Symphonia。各平台软件包在 `gpui/licenses/` 下附有该目标的 Rust 运行时依赖列表与上游许可文件。
