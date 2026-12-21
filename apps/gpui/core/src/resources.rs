use super::*;
impl Service {
    pub(super) fn resources_page(&mut self, page: &str) -> Result<Value> {
        let mut s = Screen::new(page, "");
        match page {
            "capabilities" => self.speech_tools(&mut s)?,
            "help" => {
                s.desk = json!({"kind":"help","profile":self.profile.display().to_string()});
                for (label, target) in [
                    ("智能交办", "assignment"),
                    ("新建公文", "new"),
                    ("文稿工作区", "workspace"),
                    ("会议整理", "meetings"),
                    ("知识库", "knowledge"),
                    ("审稿与会审", "review"),
                    ("技能中心", "learning"),
                    ("单位信息", "organization"),
                    ("隐私保护", "privacy"),
                    ("文件工具", "capabilities"),
                ] {
                    s.action(label, &format!("go:{target}"));
                }
                s.group("求知指南公文助手 · Rust 原生版", "guide", "lead");
                s.text("从智能交办或填表新建开始，先加入素材，再检查发送内容。未配置模型时可直接编辑、查资料和导出。文稿工作区可筛选星标、批注和临时稿。审稿时选中待核对项即可定位原文，点击圆圈记录本次进度。");
                s.text("交办内容会带入任务简报。参考材料中的知识库推荐可先展开，选择“加入”后才会用于本次起草。会议整理支持录音、导入和手写实录。选择“保存并整理纪要”会先保存会议，再打开纪要简报。");
                s.text("在知识库搜索后，可以将命中片段带入新建公文。技能中心支持从改稿理由整理规则。选择单位后，可先预览会参与写作的信息。");
                s.text(&format!("工作目录：{}。首次启动从旧版数据库创建独立快照，后续修改不会同步回旧版。密钥请在模型与设置中重新录入。",self.profile.display()));
                s.group("键盘快捷键", "guide", "aside");
                let key = if cfg!(target_os = "macos") {
                    "⌘"
                } else {
                    "Ctrl+"
                };
                for (label, k) in [
                    ("新建公文", "N"),
                    ("保存文稿、会议、规则或单位", "S"),
                    ("搜索资料", "K"),
                    ("查找当前目录", "F"),
                    ("工作台", "1"),
                    ("智能交办", "2"),
                    ("知识库", "3"),
                    ("模型与设置", ","),
                ] {
                    s.blocks.push(
                        json!({"kind":"keystroke","label":label,"detail":format!("{key}{k}")}),
                    );
                }
                s.group("DSH 深度起草与复核", "guide-next", "");
                s.text("仅在确认深度起草时启动官方 DeepSeek Harness 智能体循环。补充资料由你逐次确认。初稿生成后退出智能体，保留初稿与修订版本。");
                s.group("软件许可", "guide-next", "");
                s.text("© 2026 qzzn.com · AGPL-3.0-only 或另行签署的商业许可。按现状提供，不提供法律允许范围外的保证。商业授权咨询 qzznbbs@qq.com");
                s.action("查看协议和第三方组件目录", "open-licenses");
                s.action("模型与设置", "go:settings");
            }
            _ => bail!("未知栏目"),
        }
        Ok(self.show(s))
    }
    pub(super) fn resources_action(
        &mut self,
        act: &str,
        id: &str,
        files: &[PathBuf],
    ) -> Result<Value> {
        match act {
            "asr-clear" => {
                self.set("asr.variant", "none")?;
                let mut out = self.resources_page("capabilities")?;
                out["message"] = json!("已取消选用本机转写模型，模型文件保留。");
                Ok(out)
            }
            "asr-download" | "asr-check" => {
                let download = act == "asr-download";
                let name = self.prepare_speech_model(id, download)?;
                let mut out = self.resources_page("capabilities")?;
                out["message"] = json!(if download {
                    format!("{name} 文件校验通过，转写设置未变。需要使用时请选择“校验并选用”。")
                } else {
                    format!("{name} 校验通过，已选为本机转写模型。")
                });
                Ok(out)
            }
            "backup" => {
                let dir = files.first().context("请选择目录")?;
                let tmp = tempfile::NamedTempFile::new_in(dir)?;
                self.db.backup("main", tmp.path(), None)?;
                let path = dir.join(format!("公文助手-{}.sqlite", uid()));
                tmp.persist_noclobber(&path)?;
                Ok(
                    json!({"message":format!("数据库已备份至 {}，请妥善保管其中的文稿和资料。",path.display())}),
                )
            }
            "open-licenses" => {
                let folder = self.resources.join("licenses");
                ensure!(
                    folder.is_dir(),
                    "请查看项目根目录 LICENSE 及 THIRD_PARTY_NOTICES.md"
                );
                let program = if cfg!(target_os = "macos") {
                    "/usr/bin/open"
                } else if cfg!(windows) {
                    "explorer.exe"
                } else {
                    "xdg-open"
                };
                std::process::Command::new(program).arg(folder).spawn()?;
                Ok(json!({}))
            }
            _ => bail!("操作不可用"),
        }
    }
}
