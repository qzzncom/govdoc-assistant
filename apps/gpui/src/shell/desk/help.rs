use super::briefs::{section, work_row};
use super::*;

struct Guide {
    name: &'static str,
    glyph: &'static str,
    // Each entry links to a command supplied by the help screen.
    steps: &'static [(&'static str, &'static str, &'static str)],
    note: &'static str,
}

const GUIDES: &[Guide] = &[
    Guide {
        name: "起草与审稿",
        glyph: "pen",
        steps: &[
            (
                "直接写一份文稿",
                "在文稿工作区新建空白文稿，点标题旁的笔改名。在“文稿工具”打开目录、版本或批注，使用查找和替换定位正文。",
                "文稿工作区",
            ),
            (
                "整理交办要求",
                "写明文种、行文对象和时限，附上本次材料，选择“整理简报”。",
                "智能交办",
            ),
            (
                "核对简报和提纲",
                "在“参考材料”中展开知识库推荐，选择“加入”后再起草。手动撰写只需填写标题。",
                "新建公文",
            ),
            (
                "核查关键事实",
                "保存后打开“事实溯源”。点击正文标记或核查项，在“依据”查看原文摘录、出处和位置。可能命中多处，请核对上下文。点击圆圈记录本次进度。",
                "审稿与会审",
            ),
            (
                "锁定送审版本并处理修订",
                "保存正文、格式和发文信息后，打开“送审与修订”。选定版本“锁定送审”并记录审稿结果。也可另存修订副本，或在“对照并处理”中逐项接受、拒绝改动并保存新版本。",
                "文稿工作区",
            ),
        ],
        note: "误删文稿可在左侧“回收站”按类型筛选并批量恢复。彻底删除会清除各版正文和批注，保留原文件和已导出的文件。",
    },
    Guide {
        name: "排版与发文",
        glyph: "types",
        steps: &[
            (
                "为选中文字设置格式",
                "选中文字后可设置加粗、斜体、下划线或高亮。先在来源文字处点“格式刷”，再选目标文字并点“应用格式”。全文字体、字号、行距和缩进可在工具栏或“排版”中调整。",
                "文稿工作区",
            ),
            (
                "插入表格和手动分页",
                "光标放到插入位置后点“表格”，已有表格可编辑单元格和增减行列。表格最多 200 行、16 列。要另起一页，在下一页首字前点“分页”，可在同一处取消。",
                "文稿工作区",
            ),
            (
                "填写发文信息并套用母版",
                "从工具栏打开“发文”，填写文号、签发人、落款、日期和版记等所需字段并保存。打开“文稿工具 → 排版”，选择 DOCX 母版。让 {{BODY}} 在母版正文中独占一段，先“预览母版”，检查未填字段，再“按母版导出”或“母版导出到 WPS”。",
                "文稿工作区",
            ),
            (
                "导出后在办公软件复核",
                "“导出 Word”保存可编辑的 DOCX。“导出到 WPS”还会请求本机 WPS 打开，启动失败也会保留文件。要导出已锁定的送审版本，请打开该送审稿再导出。",
                "文稿工作区",
            ),
        ],
        note: "应用内按纸张和正文估算分页。正式发文前请在实际使用的 Word 或 WPS 中复核页眉页脚、分页、表格和版记。",
    },
    Guide {
        name: "资料与技能",
        glyph: "knowledge",
        steps: &[
            (
                "建立本机资料库",
                "导入文件或扫描文件夹。搜索文号或关键词，核对命中原文后选“引用并新建公文”。也可在任务简报的“参考材料”中搜索并“加入”。文稿会保存已选摘录及出处。",
                "知识库",
            ),
            (
                "维护起草单位",
                "填写单位全称和行文要求，在“写作预览”核对引用范围。保存后可选择“用于起草”。",
                "单位信息",
            ),
            (
                "复用写作经验",
                "按文种查找内置技能，或从“改稿理由”中选择“整理为规则”，补充适用场景并保存。",
                "技能中心",
            ),
            (
                "导入技能包",
                "点击“导入技能包”，可多选 .qzznskill 文件或 ZIP 合集。预览默认勾选可导入项，“查看正文”可展开全文。确认后仅将写作要求保存为可手动选用的自定义规则。包内样本原文和单位配置不导入，代码不执行。已内置的同版技能会跳过，同名规则不会覆盖。回收站已有相同规则时请恢复。",
                "技能中心",
            ),
            (
                "导出技能包",
                "打开内置技能或已保存的自定义规则，点击“导出技能包”。内置技能保留签名。自定义规则只导出名称和正文，分享前请检查正文是否含敏感信息。改稿理由需先整理并保存为规则。",
                "技能中心",
            ),
            (
                "组合本次写作要求",
                "在简报中选择起草单位，再从起草设置中选择写作技能。核对任务目标和参考材料。",
                "新建公文",
            ),
        ],
        note: "索引、单位和自定义规则可到左侧“回收站”恢复或彻底删除。索引移入后暂停检索和更新，彻底删除索引也会保留原文件。",
    },
    Guide {
        name: "会议整理",
        glyph: "meetings",
        steps: &[
            (
                "准备本机转写",
                "从文件工具下载或校验本机语音模型。云端转写会发送未经脱敏的原声，需逐个文件确认。",
                "文件工具",
            ),
            (
                "记录会议内容",
                "输入会议名称，补充时间、地点和参会人员。可直接录入实录，也可导入文档或音视频。",
                "会议整理",
            ),
            (
                "核对议定事项",
                "对照发言核实决定、责任人和期限。选择“保存并整理纪要”，把会议信息和实录带入简报。",
                "会议整理",
            ),
            (
                "复核纪要",
                "打开保存的文稿，核对讨论意见是否误写成正式决定，逐项确认责任分工和完成时限。",
                "文稿工作区",
            ),
        ],
        note: "会议录音每段最长 10 分钟。删除的会议可在左侧回收站的“会议记录”中恢复，独立保存的纪要和原始音视频会保留。",
    },
    Guide {
        name: "模型与隐私",
        glyph: "lock",
        steps: &[
            (
                "选择模型服务",
                "已保存的服务可编辑或删除。已登录的 DSH 和 Codex 客户端也能参与多轮深度起草，每轮单独确认。",
                "模型与设置",
            ),
            (
                "限定调用范围",
                "默认仅使用本机模型。使用内网或云端服务需明确同意。填写需要替换的词，并在本机预览脱敏效果。",
                "隐私保护",
            ),
            (
                "检查发送内容",
                "每次核对接收方和材料，逐项选择替换或放行。发现遗漏可终止发送，返回修改。",
                "新建公文",
            ),
            (
                "查看调用记录",
                "在最近调用记录中核对操作时间、使用的模型和处理状态。",
                "隐私保护",
            ),
        ],
        note: "确认深度起草后才会启动 DeepSeek Harness（DSH）。补充资料需逐次确认。请勿将涉密材料用于模型处理。",
    },
];

impl Desktop {
    fn guide_card(&self, p: Palette, cx: &Context<Self>) -> Div {
        let active = self.office.tab.min(GUIDES.len() - 1);
        let guide = &GUIDES[active];
        let mut tabs = line()
            .flex_wrap()
            .gap_1()
            .px_4()
            .py_3()
            .border_b_1()
            .border_color(rgb(p.line));
        for (index, item) in GUIDES.iter().enumerate() {
            tabs = tabs.child(
                chip(p, &format!("guide-{index}"), item.name, active == index)
                    .aria_selected(active == index)
                    .child(icon(item.glyph, 15.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.office.tab = index;
                        cx.notify();
                    })),
            );
        }
        let mut steps = stack().gap_0().px_5();
        for (index, &(title, body, destination)) in guide.steps.iter().enumerate() {
            let mut heading_row = line()
                .flex_wrap()
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(div().flex_1());
            if let Some(action) = self.action_named(destination) {
                let key = action.key.clone();
                heading_row = heading_row.child(
                    chip(p, &format!("guide-step-{index}"), destination, false)
                        .aria_label(format!("{title}，打开{destination}"))
                        .text_color(rgb(p.accent))
                        .child(icon("upRight", 15.))
                        .on_click(
                            cx.listener(move |this, _, w, cx| this.send_key(&key, true, w, cx)),
                        ),
                );
            }
            steps = steps.child(
                line()
                    .items_start()
                    .gap_3()
                    .py_3()
                    .when(index > 0, |s| s.border_t_1().border_color(rgb(p.line)))
                    .child(badge(p, format!("{:02}", index + 1)).mt_1())
                    .child(
                        stack().gap_1().flex_1().child(heading_row).child(
                            div()
                                .line_height(px(23.))
                                .text_size(px(14.))
                                .text_color(rgb(p.muted))
                                .child(body),
                        ),
                    ),
            );
        }
        surface(p).gap_0().p_0().child(tabs).child(steps).child(
            line()
                .mx_5()
                .mt_1()
                .mb_5()
                .p_3()
                .items_start()
                .rounded_lg()
                .bg(rgb(p.canvas))
                .child(
                    div()
                        .pt(px(2.))
                        .text_color(rgb(p.accent))
                        .child(icon("tips", 16.)),
                )
                .child(caption(p, guide.note).flex_1().min_w_0()),
        )
    }

    fn shortcut_table(&self, p: Palette) -> Div {
        let mut table = surface(p)
            .gap_0()
            .p_5()
            .child(section(p, "controls", "键盘快捷键").pb_3());
        for b in self.screen.blocks.iter().filter(|b| b.kind == "keystroke") {
            table = table.child(
                line()
                    .py_2()
                    .min_h(px(48.))
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(14.))
                            .child(b.label.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .min_w(px(50.))
                            .text_center()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(p.canvas))
                            .border_1()
                            .border_color(rgb(p.line))
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(px(14.))
                            .child(b.detail.clone()),
                    ),
            );
        }
        table
    }

    pub(in crate::shell) fn help_view(&self, width: f32, _height: f32, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let width = width.min(1400.);
        let title = line()
            .flex_wrap()
            .gap_3()
            .child(img(self.logo.clone()).size(px(44.)).rounded_lg())
            .child(
                stack()
                    .gap_1()
                    .child(heading("求知指南公文助手"))
                    .child(caption(p, "使用指南")),
            )
            .child(div().flex_1())
            .when(!self.version.is_empty(), |s| {
                s.child(badge(p, format!("v{}", self.version)))
            });
        let profile = string(&self.screen.desk, "profile");
        let data = surface(p).p_5().gap_3()
            .child(line().flex_wrap().child(section(p, "db", "本机数据")).child(div().flex_1())
                .child(self.named("模型与设置", cx)))
            .child(line().items_start().rounded_lg().bg(rgb(p.canvas)).p_3()
                .child(div().text_color(rgb(p.accent)).child(icon("folder", 17.)))
                .child(div().flex_1().min_w_0().text_size(px(14.)).line_height(px(21.)).child(profile.to_owned())))
            .child(caption(p, "首次启动时，如有旧版数据库，应用会创建独立快照。之后两边分别保存，原有模型密钥需重新填写。"))
            .child(caption(p, "可在“模型与设置”导出数据库快照。备份含文稿和资料，请妥善保管。"));
        let license = surface(p).p_5().gap_3()
            .child(section(p, "verified", "关于与许可"))
            .child(caption(p, "© 2026 qzzn.com · Rust 原生版"))
            .child(caption(p, "可按 AGPL-3.0-only 或另行签署的商业许可使用。第三方组件遵循各自许可。软件按现状提供，在法律允许范围内不提供担保。"))
            .child(caption(p, "商业授权咨询  qzznbbs@qq.com"))
            .child(line().child(self.named("查看协议和第三方组件目录", cx)));
        stack()
            .gap_4()
            .w_full()
            .mx_auto()
            .max_w(px(width))
            .child(title)
            .child(work_row(
                width,
                self.guide_card(p, cx),
                self.shortcut_table(p),
            ))
            .child(work_row(width, data, license))
    }
}
