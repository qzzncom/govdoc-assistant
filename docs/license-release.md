# 公文助手发行许可核对清单

## 当前核对范围

此仓库对应 0.21.0-rc.16 的 macOS arm64 原生版。安装后，在应用包内的 `Contents/Resources/licenses` 查看项目授权、第三方声明和 Rust 组件清单。DSH 及其各包的许可随 `Contents/Resources/harness` 提供。第三方声明也记录了其他平台、选装工具与参考项目，请以实际安装包内容为准。

Rust 构建按目标平台读取 Cargo 依赖树。原始包缺少许可文件时，构建脚本会按许可选项补入标准文本或已核对的上游文件。补充材料位于 apps/desktop/about/licenses/，来源如下。

- Apache-2.0 使用项目已有标准文本，MPL-2.0 使用 option-ext 0.2.0 随附文本。多许可包选用 Apache-2.0 时仍保留原始许可表达式。
- Taffy 0.16.1 使用[对应提交的 MIT 文件](https://github.com/DioxusLabs/taffy/blob/d0ab9cf7344d702d2d24774d31e5237bde989c14/LICENSE)。rust-i18n 的 macro 和 support 使用同一提交主包 4.2.4 的 LICENSE。
- objc2 系列保留[早期 MIT 声明](https://github.com/madsmtm/objc2/tree/5237cbf081d04ef75a1f6a207b4018e7c1ae7438)和[后续项目说明](https://github.com/madsmtm/objc2/blob/b4167b582b2f75f9a1be75495c41b765344fd03c/LICENSE.md)。正式发布前复核各版本及上游列出的 Apple SDK 条件。
- SeaHash 4.1.0 包未附独立版权声明。补充材料标明 Cargo 作者及 MIT 标准条款，未推定版权人。发布前向上游复核原始版权行。

## 每次发行前

1. 核对原创代码、外部贡献及历史移植的权属，记录商业再许可依据。仅凭 AGPL 贡献不能推定获得闭源再许可权。逐项保留第三方声明。
2. 检查 `LICENSE`、`COMMERCIAL.md`、`THIRD_PARTY_NOTICES.md`、`INDEX.txt`、Node.js 许可和各依赖声明是否随应用提供，并运行 `pnpm test:rust`。
3. 对 AGPL 网络下载版，将对应版本的完整源码、依赖锁文件、必要的构建和安装脚本放在下载页，与二进制同等易于获取。用干净环境重建验证，不要把本地密钥、用户资料或私有文稿纳入源码。公布前验证匿名下载，避免使用已删除的仓库链接。
4. 如提供修改版网络服务，在远程界面显著提供该运行版本的免费源码入口。另核对 MPL 组件源码是否与随包版本一致，若改动则提供相应修改后的源码。
5. Windows 完整版须核对实际 Tesseract、语言数据、Poppler、FFmpeg 和动态库的版本、许可、源码及构建选项。保存对应源码和构建信息，按各自条款落实分发安排。当前 Mac 测试不覆盖这些二进制文件。

参考 [AGPL 第 3 版第 6、13 条](https://opensource.org/license/agpl-3.0)、[MPL 第 3.2 条](https://www.mozilla.org/MPL/2.0/) 和 [FFmpeg 许可说明](https://ffmpeg.org/legal.html)。
