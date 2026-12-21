use super::*;

pub(super) fn section(p: Palette, glyph: &str, label: &str) -> Div {
    line()
        .child(div().text_color(rgb(p.accent)).child(icon(glyph, 19.)))
        .child(heading(label.to_string()))
}
pub(super) fn work_row(width: f32, primary: Div, aside: Div) -> Div {
    let wide = width >= 820.;
    div()
        .flex()
        .items_start()
        .gap_4()
        .min_w_0()
        .when(!wide, |s| s.flex_col())
        .child(
            div()
                .min_w_0()
                .when(wide, |b| b.flex_1())
                .when(!wide, |b| b.w_full())
                .child(primary),
        )
        .child(
            div()
                .flex_none()
                .when(wide, |b| b.w(px((width * 0.32).clamp(312., 400.))))
                .when(!wide, |b| b.w_full())
                .child(aside),
        )
}
fn example_grid(width: f32, p: Palette, cx: &Context<Desktop>) -> Div {
    let mut examples = surface(p).gap_3().p_4().child(
        line()
            .child(section(p, "tips", "常用交办示例"))
            .child(div().flex_1())
            .child(caption(p, "点击追加到交办内容")),
    );
    let entries = [
        (
            "通知",
            "send",
            "工作部署",
            "根据检查台账起草整改通知，明确整改措施和反馈时限。",
        ),
        (
            "请示",
            "stamp",
            "事项请示",
            "起草设备更新请示，说明现状、采购必要性和经费来源。",
        ),
        (
            "报告",
            "document",
            "工作汇报",
            "根据季度工作台账撰写报告，归纳成效、问题和下一步安排。",
        ),
        (
            "纪要",
            "meetings",
            "会议纪要",
            "按议题整理会议纪要，列出议定事项、责任单位和完成时限。",
        ),
    ];
    for row in entries.chunks(if width >= 990. {
        4
    } else if width >= 580. {
        2
    } else {
        1
    }) {
        let mut tiles = div().flex().gap_3();
        for &(kind, glyph, name, text) in row {
            tiles = tiles.child(
                control(
                    format!("sample-{kind}"),
                    format!("追加示例，{name}，{text}"),
                )
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_2()
                .px_3()
                .py_3()
                .rounded_lg()
                .bg(rgb(p.canvas))
                .hover(move |s| s.bg(rgb(p.tint)))
                .child(
                    line()
                        .child(div().text_color(rgb(p.accent)).child(icon(glyph, 17.)))
                        .child(div().font_weight(FontWeight::MEDIUM).child(name))
                        .child(div().flex_1())
                        .child(div().text_color(rgb(p.muted)).child(icon("upRight", 15.))),
                )
                .child(caption(p, text))
                .on_click(cx.listener(move |this, _, w, cx| {
                    if !this.ready {
                        return;
                    }
                    if this.text_value("message", cx).trim().is_empty()
                        && this.choices.get("docType").is_some_and(|v| v == "auto")
                    {
                        this.choices.insert("docType".into(), kind.into());
                    }
                    this.append_text("message", text, w, cx)
                })),
            );
        }
        examples = examples.child(tiles);
    }
    examples
}

impl Desktop {
    pub(super) fn text_value(&self, key: &str, cx: &App) -> SharedString {
        self.fields
            .get(key)
            .map(|f| f.value(cx))
            .unwrap_or_default()
    }
    pub(super) fn form_field(&self, key: &str, cx: &Context<Self>) -> gpui_kit::AnyElement {
        self.screen
            .blocks
            .iter()
            .find(|b| b.key == key)
            .map(|b| self.block(b, cx))
            .unwrap_or_else(|| div().into_any_element())
    }
    pub(super) fn multiline(
        &self,
        key: &str,
        label: &str,
        h: f32,
        size: f32,
        border: bool,
    ) -> gpui_kit::AnyElement {
        let Some(FormField::Multi(state)) = self.fields.get(key) else {
            return div().into_any_element();
        };
        Textarea::new(state)
            .aria_label(label.to_string())
            .appearance(border)
            .disabled(!self.ready)
            .h(px(h))
            .text_size(px(size))
            .line_height(px(size * 1.62))
            .into_any_element()
    }
    pub(super) fn append_text(
        &mut self,
        key: &str,
        value: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.ready {
            return;
        }
        if let Some(FormField::Multi(state)) = self.fields.get(key) {
            state.update(cx, |input, cx| {
                let old = input.value();
                let end = old.encode_utf16().count();
                let newline = if old.is_empty() || old.ends_with('\n') {
                    ""
                } else {
                    "\n"
                };
                input.focus(w, cx);
                input.replace_text_in_range(Some(end..end), &format!("{newline}{value}"), w, cx);
            });
            cx.notify();
        }
    }
    pub(super) fn recording_tool(
        &self,
        p: Palette,
        start: &str,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let active = self.recording.is_some();
        let label = if let Some(recording) = &self.recording {
            let seconds = recording.seconds();
            if seconds >= Recording::LIMIT_SECONDS {
                "已录满 10 分钟，点击转写".to_string()
            } else {
                format!("结束并转写  {:02}:{:02}", seconds / 60, seconds % 60)
            }
        } else {
            start.to_string()
        };
        control("capture-speech", label.clone())
            .flex()
            .gap_2()
            .flex_none()
            .items_center()
            .min_h(px(36.))
            .px_3()
            .text_size(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .rounded_lg()
            .when(active, |b| {
                b.bg(rgb(if p.dark { 0x522f37 } else { 0xffebe8 }))
                    .text_color(rgb(if p.dark { 0xffc2b7 } else { 0x992c20 }))
            })
            .when(!active, |b| {
                b.bg(rgb(p.tint))
                    .text_color(rgb(p.accent))
                    .hover(move |s| s.bg(rgb(p.hero)))
            })
            .child(icon(if active { "stop" } else { "mic" }, 17.))
            .child(label)
            .on_click(cx.listener(|this, _, w, cx| this.record(w, cx)))
    }
    pub(super) fn file_tool(
        &self,
        p: Palette,
        action: &str,
        glyph: &str,
        cx: &Context<Self>,
    ) -> gpui_kit::AnyElement {
        let Some(b) = self.action_named(action) else {
            return div().into_any_element();
        };
        let mode = b.presentation.clone();
        let key = b.key.clone();
        control(key.clone(), action.to_owned())
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .px_3()
            .h(px(36.))
            .border_1()
            .border_color(rgb(p.line))
            .rounded_lg()
            .text_size(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(p.accent))
            .hover(move |s| s.bg(rgb(p.tint)))
            .child(icon(glyph, 16.))
            .child(action.to_owned())
            .when(self.recording.is_some() || !self.ready, |b| b.opacity(0.55))
            .on_click(cx.listener(move |this, _, w, cx| this.choose_paths(&key, &mode, w, cx)))
            .into_any_element()
    }
    pub(in crate::shell) fn dispatch_view(
        &self,
        width: f32,
        height: f32,
        cx: &Context<Self>,
    ) -> Div {
        let width = width.min(1350.);
        let p = palette(cx);
        let size = self.text_value("message", cx).chars().count();
        let materials = self.text_value("materials", cx).chars().count();
        let entry = surface(p)
            .p_0()
            .gap_0()
            .overflow_hidden()
            .child(
                line()
                    .px_5()
                    .pt_4()
                    .child(section(p, "spark", "交办内容"))
                    .child(div().flex_1())
                    .child(badge(p, "本机整理")),
            )
            .child(div().px_4().py_3().child(self.multiline(
                "message",
                "交办要求",
                (height * 0.21).clamp(134., 230.),
                17.,
                false,
            )))
            .child(
                line()
                    .flex_wrap()
                    .px_4()
                    .py_3()
                    .bg(rgb(p.canvas))
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(self.recording_tool(p, "语音输入", cx))
                    .child(caption(p, format!("{size} 字")))
                    .child(div().flex_1())
                    .child(
                        div()
                            .when(self.recording.is_some(), |b| b.opacity(0.5))
                            .child(self.named("整理简报", cx)),
                    ),
            );
        let attachment = surface(p)
            .p_4()
            .gap_3()
            .child(
                line()
                    .flex_wrap()
                    .child(section(p, "attach", "随附材料"))
                    .child(caption(p, format!("{materials} 字")))
                    .child(div().flex_1())
                    .child(self.file_tool(p, "导入材料", "filein", cx)),
            )
            .child(self.multiline(
                "materials",
                "随附材料",
                (height * 0.15).clamp(86., 160.),
                15.,
                true,
            ))
            .child(caption(
                p,
                "材料随简报带入新建公文，确认调用模型前可以继续调整。",
            ));
        let options = surface(p)
            .p_5()
            .gap_4()
            .child(section(p, "controls", "交办信息"))
            .child(self.form_field("docType", cx))
            .child(self.form_field("recipients", cx))
            .child(
                stack()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .child("时限与其他要求"),
                    )
                    .child(self.multiline("constraints", "时限与其他要求", 90., 15., true)),
            )
            .child(
                stack()
                    .gap_2()
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(self.form_field("query", cx))
                    .child(caption(
                        p,
                        "在本地知识库查找相关片段，整理简报后选择要引用的内容。",
                    )),
            );
        stack()
            .w_full()
            .max_w(px(width))
            .mx_auto()
            .gap_4()
            .child(work_row(
                width,
                stack().gap_4().child(entry).child(attachment),
                options,
            ))
            .child(example_grid(width, p, cx))
    }

    fn brief_settings(
        &self,
        p: Palette,
        method: usize,
        configured: bool,
        cx: &Context<Self>,
    ) -> Div {
        let mut side = stack().gap_4().child(section(p, "controls", "起草设置"));
        if configured {
            side = side
                .child(self.form_field("model", cx))
                .child(self.form_field("skill", cx));
        } else {
            side = side.child(
                stack()
                    .gap_2()
                    .rounded_lg()
                    .bg(rgb(p.canvas))
                    .p_3()
                    .child(
                        line().child(icon("layers", 16.)).child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .child("尚未配置写作模型"),
                        ),
                    )
                    .child(caption(
                        p,
                        "连接本机、内网或云端模型后，可拟定提纲和生成正文。",
                    ))
                    .child(self.named("配置写作模型", cx)),
            );
        }
        if !configured && self.choices.get("skill").is_some_and(|v| !v.is_empty()) {
            side = side.child(self.form_field("skill", cx));
        }
        let mut modes = stack().gap_2().child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .child("起草方式"),
        );
        let (deep_title, deep_note) = match self.choices.get("model").map(String::as_str) {
            Some("cli/codex") => (
                "Codex 深度起草",
                "复用 Codex 登录，按轮核对材料、起草、会审和修订。",
            ),
            Some("cli/dsh") => (
                "DSH 深度起草",
                "复用 DSH 登录，以 V4.1 Flash 逐轮起草并复核。",
            ),
            _ => ("DSH 深度起草", "按需启动智能体，保留初稿和会审后的修订稿。"),
        };
        for (i, (name, glyph, desc)) in [
            ("直接起草", "pen", "根据简报和已选材料生成正文。"),
            (deep_title, "dependencies", deep_note),
            ("手动撰写", "document", "以提纲为起点，在编辑器中自行撰写。"),
        ]
        .into_iter()
        .enumerate()
        {
            if !configured && i != 2 {
                continue;
            }
            let selected = method == i;
            modes = modes.child(
                control(
                    format!("method-{i}"),
                    format!("{}{}", if selected { "已选，" } else { "" }, name),
                )
                .flex()
                .flex_col()
                .gap_1()
                .p_3()
                .border_1()
                .rounded_lg()
                .border_color(rgb(if selected { p.accent } else { p.line }))
                .when(selected, |b| b.bg(rgb(p.tint)))
                .hover(move |b| b.border_color(rgb(p.accent)))
                .child(
                    line()
                        .text_size(px(15.))
                        .font_weight(FontWeight::MEDIUM)
                        .when(selected, |b| b.text_color(rgb(p.accent)))
                        .child(icon(glyph, 17.))
                        .child(name)
                        .child(div().flex_1())
                        .child(icon(if selected { "radio" } else { "circle" }, 16.)),
                )
                .child(caption(p, desc))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.ready {
                        this.office.method = i;
                        cx.notify()
                    }
                })),
            );
        }
        side.child(modes).child(
            line()
                .items_start()
                .text_color(rgb(p.muted))
                .child(icon("lock", 15.))
                .child(
                    caption(
                        p,
                        if method == 2 {
                            "手动撰写仅需标题，无需调用模型。"
                        } else if method == 1
                            && self
                                .choices
                                .get("model")
                                .is_some_and(|id| id.starts_with("cli/"))
                        {
                            "每轮使用临时会话。客户端可能联网，发送前请核对材料和账号。"
                        } else if method == 1 {
                            "需要支持工具调用的模型。每轮发送材料前会请你确认。"
                        } else {
                            "先预览本次发送内容，确认后调用模型。"
                        },
                    )
                    .flex_1(),
                ),
        )
    }
    fn brief_task(&self, p: Palette, width: f32, height: f32, cx: &Context<Self>) -> Div {
        let mut page = stack()
            .gap_4()
            .child(self.form_field("title", cx))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .when(width < 460., |b| b.flex_col())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(self.form_field("docType", cx)),
                    )
                    .child(div().flex_1().min_w_0().child(self.form_field("org", cx))),
            )
            .child(self.form_field("recipients", cx));
        for (key, name, h) in [
            ("topic", "背景与写作目标", (height * 0.16).clamp(118., 190.)),
            ("constraints", "篇幅、时限与其他要求", 92.),
        ] {
            let n = self.text_value(key, cx).chars().count();
            page = page.child(
                stack()
                    .gap_2()
                    .child(
                        line()
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(name),
                            )
                            .child(div().flex_1())
                            .child(caption(p, format!("{n} 字"))),
                    )
                    .child(self.multiline(key, name, h, 15., true)),
            )
        }
        page
    }
    fn references(&self, p: Palette, height: f32, cx: &Context<Self>) -> Div {
        let materials = self.text_value("materials", cx);
        let mut page = stack()
            .gap_3()
            .child(
                line()
                    .flex_wrap()
                    .child(section(p, "attach", "本次材料"))
                    .child(caption(p, format!("{} 字", materials.chars().count())))
                    .child(div().flex_1())
                    .child(self.file_tool(p, "选择本次素材", "filein", cx)),
            )
            .child(self.multiline(
                "materials",
                "本次材料",
                (height * 0.24).clamp(132., 240.),
                15.,
                true,
            ))
            .child(
                line()
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(section(p, "knowledge", "本地知识库")),
            );
        if let Some(FormField::Single(input)) = self.fields.get("query") {
            page = page.child(
                line()
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(input)
                                .aria_label("知识库检索词")
                                .disabled(!self.ready)
                                .h(px(36.)),
                        ),
                    )
                    .child(self.named("搜索", cx)),
            );
        }
        let hits = self
            .screen
            .blocks
            .iter()
            .filter(|b| b.presentation == "list")
            .collect::<Vec<_>>();
        if hits.is_empty() {
            return page.child(empty(
                p,
                "search",
                if self.screen.desk["searched"] == true {
                    "未找到相关片段"
                } else {
                    "查找政策依据和历史公文"
                },
                "输入关键词或文号，按回车搜索本地资料。",
            ));
        }
        page = page.child(caption(
            p,
            format!("共 {} 条推荐片段，点击加入本次材料。", hits.len()),
        ));
        for b in hits {
            let source = b.label.trim_start_matches("加入 · ");
            let key = b.key.clone();
            let included = materials.contains(&format!("【{source}】\n{}", &b.detail));
            let expanded = self.office.expanded_source.as_ref() == Some(&key);
            let mut heading = line().child(icon("bookmark", 16.)).child(
                div()
                    .min_w_0()
                    .flex_1()
                    .when(!expanded, |s| s.truncate())
                    .font_weight(FontWeight::MEDIUM)
                    .child(source.to_owned()),
            );
            let excerpt = if let Some((end, _)) = b.detail.char_indices().nth(130) {
                let id = key.clone();
                let label = if expanded { "收起" } else { "展开" };
                heading = heading.child(
                    chip(p, &format!("excerpt-{key}"), label, false)
                        .aria_label(format!("{label}片段，{source}"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.office.expanded_source = (!expanded).then(|| id.clone());
                            cx.notify();
                        })),
                );
                if expanded {
                    b.detail.clone()
                } else {
                    format!("{}…", &b.detail[..end])
                }
            } else {
                b.detail.clone()
            };
            heading = if included {
                heading.child(badge(p, "已加入"))
            } else {
                heading.child(
                    chip(p, &key, "加入", false)
                        .aria_label(format!("加入本次材料，{source}"))
                        .text_color(rgb(p.accent))
                        .child(icon("plus", 14.))
                        .on_click(
                            cx.listener(move |this, _, w, cx| this.send_key(&key, false, w, cx)),
                        ),
                )
            };
            page = page.child(
                stack()
                    .gap_2()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(p.line))
                    .p_3()
                    .child(heading)
                    .child(caption(p, excerpt)),
            );
        }
        page
    }
    pub(in crate::shell) fn brief_view(&self, width: f32, height: f32, cx: &Context<Self>) -> Div {
        let width = width.min(1350.);
        let wide = width >= 820.;
        let p = palette(cx);
        let configured = self.choices.contains_key("model");
        let method = if configured { self.office.method } else { 2 };
        let action = ["生成正文", "DSH 深度起草与复核", "手动撰写"][method];
        let active = if wide && self.office.tab == 3 {
            0
        } else {
            self.office.tab
        };
        let count = self
            .screen
            .blocks
            .iter()
            .filter(|b| b.presentation == "list")
            .count();
        let kind = self.choices.get("docType").cloned().unwrap_or_default();
        let mut bar = line()
            .flex_wrap()
            .child(section(p, "brief", "任务简报"))
            .child(badge(p, kind))
            .child(div().flex_1());
        if width >= 670. {
            bar = bar.child(caption(
                p,
                format!(
                    "材料 {} 字  ·  提纲 {} 字",
                    self.text_value("materials", cx).chars().count(),
                    self.text_value("outline", cx).chars().count()
                ),
            ));
        }
        if let Some(b) = self.action_named(action) {
            bar = bar.child(self.command(
                &b.key,
                if method == 1 {
                    "深度起草与复核"
                } else {
                    action
                },
                true,
                cx,
            ))
        }
        let mut tabs = line()
            .flex_wrap()
            .gap_1()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(rgb(p.line));
        for (i, (label, glyph)) in [
            ("写作任务", "task"),
            ("参考材料", "attach"),
            ("提纲", "list"),
            ("起草设置", "controls"),
        ]
        .into_iter()
        .enumerate()
        {
            if wide && i == 3 {
                continue;
            }
            let name = if i == 1 && count > 0 {
                format!("{label} · {count} 条推荐")
            } else {
                label.to_owned()
            };
            tabs = tabs.child(
                chip(p, &format!("brief-{i}"), &name, i == active)
                    .child(icon(glyph, 15.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.office.tab = i;
                        cx.notify()
                    })),
            );
        }
        let content = match active {
            1 => self.references(p, height, cx),
            2 => stack()
                .gap_3()
                .child(
                    line()
                        .child(section(p, "list", "写作提纲"))
                        .child(div().flex_1())
                        .when(configured, |b| b.child(self.named("拟定提纲", cx))),
                )
                .child(caption(
                    p,
                    if configured {
                        "可直接编辑提纲。重新拟定时会先预览发送内容。"
                    } else {
                        "每行写一个要点，手动撰写时会作为正文初稿。"
                    },
                ))
                .child(self.multiline(
                    "outline",
                    "写作提纲",
                    (height - 275.).clamp(260., 680.),
                    16.,
                    true,
                )),
            3 => self.brief_settings(p, method, configured, cx),
            _ => self.brief_task(
                p,
                if wide {
                    width - (width * 0.32).clamp(312., 400.) - 56.
                } else {
                    width - 40.
                },
                height,
                cx,
            ),
        };
        let main = surface(p)
            .p_0()
            .gap_0()
            .child(tabs)
            .child(div().p_5().child(content));
        let panels = if wide {
            work_row(
                width,
                main,
                surface(p)
                    .p_5()
                    .child(self.brief_settings(p, method, configured, cx)),
            )
        } else {
            main
        };
        stack()
            .gap_4()
            .w_full()
            .max_w(px(width))
            .mx_auto()
            .child(surface(p).p_3().px_4().child(bar))
            .child(panels)
    }
}
