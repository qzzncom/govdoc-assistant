# 求知指南公文助手

[下载 Windows 安装包（x64）](https://github.com/qzzncom/govdoc-assistant/releases/download/v0.21.0-rc.16/govdoc-assistant-0.21.0-rc.16-windows-x64-setup.exe) · [下载 macOS 安装包（Apple 芯片）](https://github.com/qzzncom/govdoc-assistant/releases/download/v0.21.0-rc.16/govdoc-assistant-0.21.0-rc.16-macos-arm64.dmg) · [查看版本说明](https://github.com/qzzncom/govdoc-assistant/releases/tag/v0.21.0-rc.16) · [软件官网](https://qzzn.com/gw)

**AI 写作**　[DeepSeek](#deepseek-官方) · [阿里云百炼](#阿里云百炼) · [配置 API Key](#在公文助手中配置密钥) · [使用本机 DSH 或 Codex](#使用本机-dsh-或-codex) · [确认外发并试写](#确认外发并试写)

**源码编译**　[复制给 Agent](#交给-agent-编译) · [macOS](#macos-编译与签名) · [Windows](#windows-编译) · [统信 UOS](#统信-uos-兼容编译)

求知指南公文助手是一款免费开源的中文公文写作软件。它通过本地检索增强生成（RAG）查找政策依据、历史公文和本次业务材料，借助 DeepSeek Harness（DSH）智能体循环完成多轮取材与起草，支持提纲审阅、独立会审、事实核对、版本对比和 Word 模板导出。

当前默认桌面端使用 Rust 和 GPUI Kit。窗口、资料索引、文稿版本、模型访问和文件处理在本机进程中运行。打开工作台即可输入交办要求，或直接从通知、请示、报告、函、纪要、工作总结开始。未配置模型时仍可检索、撰写和导出。

[阅读完整软件介绍](docs/软件介绍.md) · [开发、打包与验收说明](docs/gpui-desktop.md)

## 界面预览

以下是 macOS 版的实机截图，文稿和数据均为演示内容。点击图片可查看原图。

[![工作台提供智能交办、最近文稿和常用文种入口](docs/screenshots/workbench.png)](docs/screenshots/workbench.png?raw=true)

| 文稿工作区 · 编排正文和表格 | 技能中心 · 查看写作步骤和所需材料 |
| :---: | :---: |
| [![文稿编辑器中的格式工具栏、标尺、表格和分页标记](docs/screenshots/editor.png)](docs/screenshots/editor.png?raw=true) | [![深色模式下的内置写作技能和使用说明](docs/screenshots/skills.png)](docs/screenshots/skills.png?raw=true) |

| 版本对照 · 逐条核对修订 | 事实溯源 · 点击数字核对原文 |
| :---: | :---: |
| [![并排对比两个版本，突出显示新增的排查统计表](docs/screenshots/revisions.png)](docs/screenshots/revisions.png?raw=true) | [![选中文稿中的数字 25，在右侧查看排查台账中的对应原文](docs/screenshots/sources.png)](docs/screenshots/sources.png?raw=true) |

| 送审留档 · 锁定版本并记录审稿意见 | 版式预览 · 核对红头、发文字号和签发人 |
| :---: | :---: |
| [![锁定的送审稿及右侧的审稿结果和复审意见](docs/screenshots/review.png)](docs/screenshots/review.png?raw=true) | [![带有发文机关标志、发文字号和签发人的 A4 公文预览](docs/screenshots/layout.png)](docs/screenshots/layout.png?raw=true) |

## 安装与首次使用

当前候选版本为 **0.21.0-rc.16**。可在[发布页](https://github.com/qzzncom/govdoc-assistant/releases/tag/v0.21.0-rc.16)查看 SHA-256 校验值和校验方法。

- **Windows x64**　双击下载的 `.exe`，按向导安装。此安装程序未签名。
- **macOS（Apple 芯片）**　打开 DMG，将“求知指南公文助手”拖入“应用程序”。此包使用本地临时签名，未经 Apple 公证。

首次使用可以先在“文稿工作区”新建空白文稿。要使用模型写作，请从“模型与设置”选择服务。文稿默认在本机保存。启用外部服务时，请在发送前核对材料范围和接收方。安装包不含语音模型权重。

## 申请和配置 API Key

**选一种方式即可。** 如果已经登录 DeepSeek Harness 或 Codex，可以直接[使用本机客户端](#使用本机-dsh-或-codex)，无需再填密钥。想直接调用云端模型，可在下面任选一家申请 API Key（调用模型的密钥）。已有密钥可跳到[桌面端配置](#在公文助手中配置密钥)。

### DeepSeek 官方

1. 打开 [DeepSeek 开放平台的 API keys 页面](https://platform.deepseek.com/api_keys)，注册或登录。
2. 点击“创建 API key”，名称可填“公文助手”，确认创建。
3. **完整密钥只显示一次。** 点击“复制”并妥善保存，再关闭弹窗。使用前检查账户余额。[DeepSeek 官方说明](https://api-docs.deepseek.com/zh-cn/)

### 阿里云百炼

1. 登录[百炼 API Key 控制台](https://bailian.console.aliyun.com/cn-beijing/model/settings/api-key)，首次使用按提示完成实名认证。公文助手的预设服务地址对应 **华北 2（北京）**，请核对控制台地域。
2. 点击“创建 API Key”，选择归属账号和业务空间。个人首次使用可选默认业务空间。没有创建权限时请联系业务空间管理员。
3. 点击“确定”，立即复制并妥善保存完整密钥。请使用 **百炼 API Key**，勿填阿里云 AccessKey。[百炼官方说明](https://help.aliyun.com/zh/model-studio/get-api-key)

### 在公文助手中配置密钥

1. 打开桌面端“模型与设置”，在“接入模型”中选择与密钥对应的“DeepSeek 官方”或“阿里云百炼”。
2. 将完整密钥粘贴到“API 密钥”，保留预设服务地址。可点击“查询模型列表”，选择有权限的文本模型，或保留默认型号。点击“保存服务”。
3. 第一个服务默认用于写作。如果已有多个服务，请在“模型分工”中选择写作模型，点击“保存分工”。
4. 按下方的[外发确认与试写步骤](#确认外发并试写)验证能否生成正文。

**保护密钥。** 只在可信的桌面端填写。官网不会索取密钥。请勿将密钥发给他人、放进截图或提交到 GitHub。若已泄露，请立即在服务商控制台删除旧密钥，重新创建并更新桌面端配置。云端调用可能产生费用，请先核对余额、可用额度和计费规则。

## 使用本机 DSH 或 Codex

公文助手可以复用本机命令行客户端（CLI）的登录状态，用于拟提纲、直接起草、深度起草、审稿和修订。**客户端在本机，模型仍可能联网处理材料。** 两种客户端都按外部调用管理。材料不能外发时，请保留仅限本机的设置，使用本地部署的模型。

### 先登录一个客户端

- **DSH CLI**　打开 [DeepSeek Harness](https://deepseek.com/harness/)，登录 DeepSeek 官方账号。已安装命令行版也可在终端运行 `dsh web` 后登录。公文助手使用账号可用的 **DeepSeek V4.1 Flash**。没有受支持的 Flash 时会停止并提示，不会自动改用 Pro。仅在 DSH 中保存第三方密钥无法代替账号登录。
- **Codex CLI**　按 [Codex 官方指南](https://developers.openai.com/codex/cli/)安装，在终端运行 `codex login`，按浏览器提示登录 ChatGPT。可用 `codex login status` [检查登录状态](https://developers.openai.com/codex/auth/)。公文助手使用临时会话和**客户端默认模型**，不沿用已打开的对话或自定义模型配置。调用可能涉及跨境传输。

### 设为默认写作客户端

1. 打开“模型与设置”，找到“本机命令行客户端”。
2. 在“DSH CLI”或“Codex CLI”旁点击“启用并设为默认”。如果已经启用，点击“设为默认”。看到“默认写作”标记后即可试写。
3. 以后可以在“模型分工”中切换写作模型并点击“保存分工”。点击客户端旁的“停用”只移除公文助手中的接入配置，保留客户端登录和历史稿件。

## 确认外发并试写

无论使用云端 API Key 还是上述客户端，都需要单独确认外发。默认仅允许本机处理。

1. 确认材料允许外发后，打开“模型与设置”中的“隐私保护”，将“模型范围”设为“确认后允许外部调用”，点击“保存设置”。
2. 新建公文，先用不含敏感信息的内容试写，例如“写一份读书会通知”。每次发送前核对账号、接收方和内容。生成正文后，再按需要使用自己的材料。

| 遇到的问题 | 先检查什么 |
| --- | --- |
| 密钥无效或认证失败 | 核对服务商，重新粘贴完整密钥。不要填登录密码、掩码或额外的 `Bearer` 前缀。百炼还需核对北京地域、业务空间和模型权限。 |
| 能查到模型却无法生成 | 查询成功只说明能读取列表。检查模型授权、余额、可用额度和“模型分工”。 |
| 客户端显示“未检测到” | 确认公文助手能找到 `dsh` 或 `codex`。安装或调整 PATH 后重启公文助手。Windows 需要 `dsh.exe` 或 `codex.exe`，只有 `.cmd` 脚本无法识别。 |
| 显示“已安装”却无法写作 | 检测到命令不代表账号已登录。回到对应客户端检查登录状态、模型权限、可用额度和版本兼容性。 |
| 仍提示仅限本机 | 保存服务或启用客户端不会自动开启外部调用。仅在允许外发的情况下，按上面的步骤检查“隐私保护”。 |

## 软件许可

求知指南公文助手采用 **[AGPL-3.0-only](LICENSE) 或[另行签署的商业许可](COMMERCIAL.md)**。个人、政府机构和企业均可遵守 AGPL 免费使用，包括商业使用。交付受协议覆盖的软件及提供修改版网络服务时，请遵守相应的源码提供义务。若需其他授权，请联系 [qzznbbs@qq.com](mailto:qzznbbs@qq.com)。

本项目按现状提供，不提供 AGPL 第 15、16 条所述范围内的担保。发布维护者请参阅[发行许可核对清单](docs/license-release.md)。

### 第三方组件与版权

[第三方组件声明](THIRD_PARTY_NOTICES.md)列出了随附软件、选装模型、设计参考及许可来源。第三方许可仅适用于对应内容。商业许可不替代第三方条款。

## 当前 Rust 原生版

工作台显示最近文稿、知识库、会议记录和写作技能。⌘N 新建公文，⌘K 搜索本地资料，⌘1 返回工作台。写作表单按窗口宽度分栏。“模型与设置”依次提供 DeepSeek 官方、阿里云百炼、本地模型和自定义接入。默认只允许本机处理材料。

- **编辑与发文。** 从文稿工作区打开或新建文稿，可选中文字设置格式、用格式刷复制字符样式、插入表格和手动分页。在“发文”填写文号、签发人、落款等信息，在“文稿工具 → 排版”选择、预览和导出 DOCX 母版。“导出 Word”保存可编辑文件，“导出到 WPS”还会请求本机 WPS 打开。发文前请在最终使用的办公软件中核对分页和版式。
- **引用、核查与送审。** 知识库命中片段可直接引用到新简报。保存后点击“事实溯源”或审稿页的标记，可查看当时的材料快照、候选出处和位置。“送审与修订”可锁定指定版本、记录审稿结果，或在版本对照中逐项接受、拒绝正文变更并保存新版本。[原生版操作说明](docs/gpui-desktop.md#在文稿工作区编辑)
- **正式写作。** 新增 DeepSeek 官方服务时默认使用 [DeepSeek V4.1 Flash](https://api-docs.deepseek.com/zh-cn/)（`deepseek-flash`），新增阿里云百炼服务时默认使用 [Qwen4-Max](https://help.aliyun.com/zh/model-studio/qwen4-max)（`qwen4-max`）。已有配置保持不变，可在原生版的服务编辑页选择“使用默认型号”并保存。
- **配置一次，按需使用。** 选用 DeepSeek 官方或阿里云百炼北京地域时，同一服务的密钥可用于起草、会审和语音转写。首个服务默认用于写作，会审与语音可另选。实际可用模型、权限和费用以账号为准。
- **复用已有登录。** 可选用已安装并登录的 DSH 或 Codex 命令行客户端生成提纲、起草、审稿和修订。客户端可能联网，需先在“隐私保护”允许外部调用。深度起草时，内置 DSH 循环通过所选客户端逐轮获取写作结果。公文助手负责确认材料、调用公文工具和保存版本，不会接管已经打开的聊天窗口。
- **发送前核对。** 每次文本调用前检查接收方和材料。相同内容合并为一项，逐项选择替换或放行原文，可随时终止本次发送。DSH 每轮重新确认。识别规则覆盖常见手机号、身份证号、邮箱、选用单位全称和自定义词，人名与其他敏感信息需人工复核。
- **本机转写。** 支持的 Apple 芯片机型可在“文件工具”手动从魔搭社区下载 Qwen3-ASR 0.6B（约 1.88 GB）或 1.7B（约 4.70 GB）。下载与选用分开，安装包不含权重。取消选用会保留本机文件。云端转写会传送未经文字脱敏的原声，发送前按文件确认。
- **管理服务。** 在“模型与设置 → 已保存的服务”编辑或删除配置。删除服务会清理不再使用的本机密钥。停用客户端保留原有登录。两种操作都保留历史文稿。
- **导入技能包。** 在“技能中心 → 导入技能包”中多选 `.qzznskill` 或 ZIP 合集。预览默认勾选可导入项，点击“查看正文”可逐项核对全文，确认后将写作要求保存为起草时手动选用的自定义规则。导入不包含样本原文或单位配置，也不执行包内代码。已内置的同版技能会跳过，同名规则不会覆盖。相同规则已在回收站时，请直接恢复。
- **分享写作规则。** 打开某项内置技能或已保存的自定义规则，点击“导出技能包”。内置技能保留原有签名，自定义规则只包含名称和正文，分享前请检查正文是否含敏感信息。改稿理由需先通过“整理为规则”保存。
- **删除与恢复。** 左侧“回收站”统一管理文稿、会议记录、资料索引、单位档案和自定义规则。可按类型和关键词筛选，逐项或批量恢复、彻底删除。删除索引保留原文件。有关联记录的单位暂不能彻底删除。
- **界面外观。** 在窗口顶栏或“模型与设置”选择跟随系统、浅色或深色，立即生效，重启后保留。

“DSH 深度起草与复核”经确认后启动 [DeepSeek Harness 0.3.0-rc.4](https://github.com/deepseek-ai/deepseek-harness/releases/tag/dsh-v0.3.0-rc.4) 的官方智能体循环。直接接入的写作模型需支持工具调用。Rust 通过匿名管道提供五个公文工具和模型调用，补充资料逐次确认。完成初稿后释放 DSH，单独进行会审与修订。普通写作不启动内置智能体循环。应用包自带独立 Node.js 运行环境，无需安装 Electron 或另启本地业务服务。

首次运行在应用数据目录创建独立的 `data/rust.sqlite`。如已有旧版数据库，先从 `data/qzzn.sqlite` 读取快照。新旧数据库后续独立，旧版模型密钥需重新录入。开发与打包范围见[原生版说明](docs/gpui-desktop.md)。

## 从源码构建

以下步骤对应 [v0.21.0-rc.16](https://github.com/qzzncom/govdoc-assistant/tree/v0.21.0-rc.16)。已提供 Windows x64 和 Apple 芯片 Mac 的安装包。统信 UOS 的编译步骤尚未在实机上验证。

### 交给 Agent 编译

无需手动下载源码。把下面的指令复制给能访问 GitHub 并在目标电脑上执行命令的 DSH、WorkBuddy 或其他编程助手。

```text
请在这台电脑上从源码编译求知指南公文助手。
先读取 https://raw.githubusercontent.com/qzzncom/govdoc-assistant/main/README.md 的“从源码构建”一节，识别本机系统和 CPU 架构。
从 https://github.com/qzzncom/govdoc-assistant 获取标签 v0.21.0-rc.16 的源码，使用新目录，保留已有工作和已安装的应用。
核对 docs/gpui-desktop.md、package.json 和 scripts/package-rust.mjs，按对应平台的步骤检查环境、安装锁定依赖并打包。
在 Mac 上校验本地临时签名。在 Windows 或统信 UOS 上确认可执行文件与 resources 目录齐全。
不要关闭系统安全检查。完成后告诉我应用的完整路径、启动方法和实际验证结果。若失败，请说明卡在哪一步及具体原因。
```

### 获取源码与准备环境

首次构建需要联网获取依赖。在可写目录里运行以下命令。已有对应标签源码时直接进入项目根目录即可。

```sh
git clone --depth 1 --branch v0.21.0-rc.16 https://github.com/qzzncom/govdoc-assistant.git
cd govdoc-assistant
```

- **原生界面**使用支持 Rust 2024 Edition 的稳定版 Rust 和 Cargo。各平台的系统依赖见下文。
- **完整打包**需要 pnpm 10.34.10、npm 和匹配目标架构的官方 Node.js 独立发行包。建议使用构建 Mac 版时采用的 Node.js 24.24.0，并保留原始 `LICENSE`。内置 DSH 要求 Node.js `^24.22.3` 或 `>=26.13.1`。
- **构建产物**位于 `release/rust-0.21.0-rc.16-dsh-0.3.0-rc.4/`。下文中的路径均相对于项目根目录。打包脚本会安装锁定版本的 DSH 运行依赖。

### macOS 编译与签名

适用于 Apple 芯片 Mac。准备 Xcode 命令行工具，可用 `xcode-select -p` 检查。若尚未安装，运行 `xcode-select --install`，完成安装后再构建。

```sh
pnpm install --frozen-lockfile &&
pnpm package:app
```

[打包脚本](scripts/package-rust.mjs)会编译本地转写组件，无需下载语音模型权重。它还会自动生成并校验[本地临时签名（ad hoc）](https://developer.apple.com/documentation/security/seccodesignatureflags/adhoc)，无需自备证书。当前发布包未使用 Apple Developer ID 证书签名，也未经过 Apple 公证。临时签名无法证明发布者身份，macOS 可能提示无法验证开发者。

打包完成后，可用以下命令复核签名并打开应用。

```sh
app="release/rust-0.21.0-rc.16-dsh-0.3.0-rc.4/求知指南公文助手.app"
codesign --verify --strict --deep "$app" && open "$app"
```

如需制作 DMG，可在安装依赖后将 `pnpm package:app` 换成 `pnpm dist:mac`。

### Windows 编译

以下以 Windows x64 和 PowerShell 为例。安装 Visual Studio Build Tools，勾选「使用 C++ 的桌面开发」，包含 MSVC 和 Windows SDK。通过 rustup 安装稳定版 Rust MSVC 工具链，详见[微软的 Windows Rust 环境配置指南](https://learn.microsoft.com/zh-cn/windows/dev-environment/rust/setup)。

打开新的 PowerShell，进入项目根目录，检查 `rustc -vV` 的主机架构是否为 `x86_64-pc-windows-msvc`。先试运行原生界面，测试中文输入和 DOCX 导出，再关闭应用。

```powershell
rustc -vV
cargo run --release --locked --manifest-path apps/gpui/Cargo.toml
```

准备好 Windows x64 版 Node.js 和 pnpm 后，执行完整打包。

```powershell
pnpm.cmd install --frozen-lockfile
if ($LASTEXITCODE -eq 0) { pnpm.cmd package:app }
```

打包成功后，在项目根目录运行以下命令。也可在资源管理器中双击 `qzzn-desktop.exe`。移动应用时请保留同目录的 `resources` 文件夹。

```powershell
& ".\release\rust-0.21.0-rc.16-dsh-0.3.0-rc.4\求知指南公文助手\qzzn-desktop.exe"
```

### 统信 UOS 兼容编译

以下以使用 APT 的统信桌面版为例。先[核对系统和处理器架构](https://faq.uniontech.com/desktop/f435/8f32/6612)，在目标架构上原生编译。

```sh
cat /etc/os-release
uname -m
dpkg --print-architecture
```

以下开发包供 amd64（x86_64）和 arm64（aarch64）环境参考。龙芯 LoongArch、申威等平台需先确认 Rust、Node.js 和图形驱动支持。先用 `-s` 模拟安装，根据当前系统软件源调整包名。确认没有依赖冲突后，由有权限的管理员去掉 `-s` 执行安装。

```sh
apt-get -s install build-essential pkg-config cmake \
  clang libclang-dev libasound2-dev libfontconfig1-dev \
  libx11-dev libx11-xcb-dev libxcb1-dev libxcb-xkb-dev \
  libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libvulkan-dev
```

在图形桌面中以普通用户运行，先验证原生界面。

```sh
cargo run --release --locked --manifest-path apps/gpui/Cargo.toml
```

检查中文输入、保存、DOCX 导出和 WPS 打开。若窗口空白或启动失败，请核对显卡驱动、Vulkan 支持及 X11 或 Wayland 会话。关闭应用后，如需随包提供 DSH 深度起草，准备与本机架构匹配的 Node.js 和 pnpm，再执行以下命令。

```sh
pnpm install --frozen-lockfile &&
pnpm package:app
```

打包成功后，运行以下命令。保留程序旁的 `resources` 目录。此步骤生成应用目录，不生成 `.deb`。Apple 芯片版专用的本地转写组件不会随 Linux 版打包。

```sh
./release/rust-0.21.0-rc.16-dsh-0.3.0-rc.4/求知指南公文助手/qzzn-desktop
```

### 开发与测试

如需在工作区运行测试和开发版，可执行以下命令。

```sh
pnpm install --frozen-lockfile
npm ci --prefix apps/harness-sidecar --ignore-scripts
pnpm test:rust
pnpm dev
```

- [桌面端使用与构建说明](docs/gpui-desktop.md)
- [版本锁定和智能体来源](harness/upstream.lock.json)
- [发行许可核对清单](docs/license-release.md)
