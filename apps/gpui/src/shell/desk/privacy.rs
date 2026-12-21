use super::briefs::section;
use super::*;

fn note(p: Palette, glyph: &str, text: &str) -> Div {
    line()
        .items_start()
        .text_color(rgb(p.muted))
        .child(div().pt(px(2.)).child(icon(glyph, 16.)))
        .child(caption(p, text.to_owned()).flex_1())
}

fn preview_text(p: Palette, text: &str) -> StyledText {
    let prefix = "【隐去-";
    let ranges = text
        .match_indices(prefix)
        .filter_map(|(start, _)| {
            let end = start + prefix.len() + 8;
            let token = text.get(start + prefix.len()..end)?;
            if !token.bytes().all(|b| b.is_ascii_hexdigit()) || !text.get(end..)?.starts_with('】')
            {
                return None;
            }
            Some((
                start..end + '】'.len_utf8(),
                HighlightStyle {
                    background_color: Some(rgb(p.tint).into()),
                    color: Some(rgb(p.accent).into()),
                    ..Default::default()
                },
            ))
        })
        .collect::<Vec<_>>();
    StyledText::new(text.to_owned()).with_highlights(ranges)
}

fn audit_row(p: Palette, entry: Option<&Block>, compact: bool) -> Div {
    let mut row = line()
        .px_5()
        .gap_3()
        .py_3()
        .flex_none()
        .border_b_1()
        .border_color(rgb(p.line));
    if let Some(item) = entry {
        let status = item.presentation.as_str();
        let (ink, bg) = match status {
            "完成" | "同意" => {
                if p.dark {
                    (0xb9edd9, 0x204b47)
                } else {
                    (0x19543f, 0xdef3e9)
                }
            }
            "未完成" | "拒绝" => {
                if p.dark {
                    (0xffe4ab, 0x634719)
                } else {
                    (0x68400d, 0xffedbd)
                }
            }
            _ => (p.accent, p.tint),
        };
        row = row
            .text_size(px(14.))
            .line_height(px(21.))
            .hover(move |s| s.bg(rgb(p.canvas)));
        if compact {
            row = row.child(
                stack()
                    .flex_1()
                    .gap_1()
                    .child(item.label.clone())
                    .child(caption(p, format!("{}  ·  {}", item.value, item.detail))),
            );
        } else {
            row = row
                .child(caption(p, item.value.clone()).w(px(155.)).flex_none())
                .child(div().flex_1().min_w_0().child(item.label.clone()))
                .child(div().flex_1().min_w_0().child(item.detail.clone()));
        }
        row.child(
            badge(p, item.presentation.clone())
                .w(px(66.))
                .text_center()
                .text_color(rgb(ink))
                .bg(rgb(bg)),
        )
    } else {
        row = row.bg(rgb(p.canvas)).py_2();
        if compact {
            row = row.child(caption(p, "模型与操作").flex_1());
        } else {
            row = row
                .child(caption(p, "本地时间").w(px(155.)).flex_none())
                .child(caption(p, "模型或组件").flex_1())
                .child(caption(p, "操作").flex_1());
        }
        row.child(caption(p, "结果").w(px(66.)).text_center())
    }
}

impl Desktop {
    fn privacy_policy(&self, p: Palette, height: f32, cx: &Context<Self>) -> Div {
        let words = self.text_value("words", cx);
        let count = words
            .lines()
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .collect::<HashSet<_>>()
            .len();
        let mut choices = stack().gap_2();
        let field = self.screen.blocks.iter().find(|b| b.key == "external");
        for choice in field.into_iter().flat_map(|b| b.choices.iter()) {
            let id = choice.value.clone();
            let selected = self.choices.get("external") == Some(&id);
            let detail = if id == "on" {
                "允许内网、云端和命令行客户端。发送材料和原声前仍需确认。"
            } else {
                "写作和语音仅使用本机模型，停用可能联网的命令行客户端。"
            };
            choices = choices.child(
                control(
                    format!("privacy-{id}"),
                    format!(
                        "{}{}，{detail}",
                        if selected { "已选，" } else { "" },
                        choice.label
                    ),
                )
                .flex()
                .items_start()
                .gap_3()
                .rounded_lg()
                .p_3()
                .border_1()
                .border_color(rgb(if selected { p.accent } else { p.line }))
                .when(selected, |s| s.bg(rgb(p.tint)))
                .hover(move |s| s.border_color(rgb(p.accent)))
                .child(
                    div()
                        .pt(px(2.))
                        .text_color(rgb(if selected { p.accent } else { p.muted }))
                        .child(icon(if selected { "radio" } else { "circle" }, 17.)),
                )
                .child(
                    stack()
                        .gap_1()
                        .flex_1()
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .when(selected, |s| s.text_color(rgb(p.accent)))
                                .child(choice.label.clone()),
                        )
                        .child(caption(p, detail)),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.ready {
                        this.choices.insert("external".into(), id.clone());
                        cx.notify();
                    }
                })),
            );
        }
        surface(p)
            .p_5()
            .child(section(p, "privacy", "模型调用范围"))
            .child(choices)
            .child(note(
                p,
                "lock",
                "每次发送均需确认，深度起草的每轮请求单独核对。查询模型和下载文件会连接对应服务。",
            ))
            .child(
                stack()
                    .gap_2()
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .pt_4()
                    .child(
                        line()
                            .child(section(p, "list", "自定义脱敏词"))
                            .child(div().flex_1())
                            .child(caption(p, format!("{count} 个词")))
                            .when(count > 0, |bar| {
                                bar.child(
                                    chip(p, "clear-words", "清空词表", false)
                                        .aria_label("清空自定义脱敏词，保存设置后生效")
                                        .on_click(cx.listener(|this, _, w, cx| {
                                            if this.ready
                                                && !this.confirming
                                                && let Some(field) = this.fields.get("words")
                                            {
                                                field.set_value(String::new(), w, cx);
                                                this.office.preview_input = None;
                                                cx.notify();
                                            }
                                        })),
                                )
                            }),
                    )
                    .child(caption(
                        p,
                        "人名、项目名等每行一项。编辑或清空词表后，点击“保存设置”生效。",
                    ))
                    .child(self.multiline(
                        "words",
                        "自定义脱敏词，每行一个",
                        (height - 505.).clamp(115., 340.),
                        15.,
                        true,
                    )),
            )
    }

    fn privacy_preview(&self, p: Palette, height: f32, cx: &Context<Self>) -> Div {
        let sample = self.text_value("sample", cx);
        let words = self.text_value("words", cx);
        let output = self.text_value("masked", cx);
        let current = self
            .office
            .preview_input
            .as_ref()
            .is_some_and(|(a, b)| *a == sample && *b == words);
        let has_preview = current && !output.is_empty();
        let mut actions = line()
            .flex_wrap()
            .child(caption(p, format!("{} 字", sample.chars().count())))
            .child(div().flex_1());
        if sample.is_empty() {
            actions = actions.child(
                chip(p, "preview-example", "填入示例", false)
                    .text_color(rgb(p.accent))
                    .on_click(cx.listener(|this, _, w, cx| {
                        if this.text_value("sample", cx).is_empty() {
                            this.append_text(
                                "sample",
                                "请将反馈材料发送至 office@example.org。",
                                w,
                                cx,
                            );
                        }
                    })),
            );
        }
        if let Some(action) = self.action_named("本机预览") {
            let id = action.key.clone();
            actions = actions.child(
                button(id.clone(), "本机预览".into(), false)
                    .child(icon("eye", 16.))
                    .text_color(rgb(p.accent))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        if !this.ready {
                            return;
                        }
                        let input = this.text_value("sample", cx);
                        if input.trim().is_empty() {
                            if let Some(field) = this.fields.get("sample") {
                                field.focus(w, cx);
                            }
                            return;
                        }
                        this.office.preview_input = Some((input, this.text_value("words", cx)));
                        if let Some(field) = this.fields.get("masked") {
                            field.set_value(String::new(), w, cx);
                        }
                        this.office.paper = ScrollHandle::new();
                        this.send_key(&id, false, w, cx);
                    })),
            );
        }
        let mut result = div()
            .rounded_lg()
            .bg(rgb(p.canvas))
            .h(px((height - 480.).clamp(144., 320.)))
            .text_size(px(15.))
            .line_height(px(25.));
        if has_preview {
            result = result
                .relative()
                .child(
                    div()
                        .id("privacy-output")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.office.paper)
                        .p_4()
                        .child(preview_text(p, output.as_ref())),
                )
                .vertical_scrollbar(&self.office.paper);
        } else {
            let msg = if !current && self.office.preview_input.is_some() {
                "文字或脱敏词已变化，请重新预览。"
            } else if !self.ready && current {
                "正在本机处理…"
            } else {
                "输入测试文字，选择“本机预览”查看替换结果。"
            };
            result = result
                .flex()
                .items_center()
                .justify_center()
                .p_4()
                .child(caption(p, msg).text_center());
        }
        surface(p)
            .p_5()
            .child(
                line()
                    .flex_wrap()
                    .child(section(p, "eye", "脱敏预览"))
                    .child(div().flex_1())
                    .child(badge(p, "仅在本机处理")),
            )
            .child(caption(
                p,
                "预览使用当前输入的词表，并尝试识别手机号、身份证号和邮箱。无需保存或调用模型。",
            ))
            .child(
                stack()
                    .gap_2()
                    .child(div().font_weight(FontWeight::MEDIUM).child("测试文字"))
                    .child(self.multiline(
                        "sample",
                        "测试文字",
                        (height * 0.2).clamp(110., 200.),
                        15.,
                        true,
                    ))
                    .child(actions),
            )
            .child(
                stack()
                    .gap_2()
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .pt_4()
                    .child(
                        line()
                            .flex_wrap()
                            .child(div().font_weight(FontWeight::MEDIUM).child("预览结果"))
                            .when(has_preview, |s| {
                                s.child(div().flex_1()).child(caption(
                                    p,
                                    if output == sample {
                                        "未发现匹配项"
                                    } else {
                                        "已替换匹配文字"
                                    },
                                ))
                            }),
                    )
                    .child(result),
            )
            .child(note(
                p,
                "tips",
                "请勿输入涉密材料。自动识别可能遗漏信息，发送前请逐项核对。",
            ))
    }

    fn privacy_audit(
        &self,
        p: Palette,
        rows: &[&Block],
        width: f32,
        height: f32,
        cx: &Context<Self>,
    ) -> Div {
        let filter = self.office.method;
        let compact = width < 665.;
        let mut options = line().flex_wrap().gap_1();
        for (i, name) in ["全部", "未完成", "资料授权"].into_iter().enumerate() {
            options = options.child(
                chip(p, &format!("audit-filter-{i}"), name, i == filter)
                    .aria_label(format!(
                        "{}筛选，{name}",
                        if filter == i { "已选，" } else { "" }
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.office.method = i;
                        this.office.side = ScrollHandle::new();
                        cx.notify();
                    })),
            );
        }
        let mut list = stack().gap_0();
        let mut count = 0;
        for row in rows {
            let show = match filter {
                1 => row.presentation == "未完成",
                2 => row.detail == "补充资料授权",
                _ => true,
            };
            if show {
                list = list.child(audit_row(p, Some(row), compact));
                count += 1;
            }
        }
        if count == 0 {
            list = list.child(if rows.is_empty() {
                empty(
                    p,
                    "history",
                    "暂无调用记录",
                    "发起模型任务后，这里会显示调用时间、操作与结果。",
                )
            } else {
                empty(
                    p,
                    "history",
                    "没有匹配的记录",
                    "切换到“全部”查看最近的调用和授权。",
                )
            });
        }
        surface(p).p_0().gap_0().overflow_hidden()
            .child(line().flex_wrap().p_4().child(section(p, "history", "最近调用记录"))
                .child(caption(p, format!("{count} 条"))).child(div().flex_1()).child(options))
            .child(audit_row(p, None, compact))
            .child(div().relative().h(px((height - 234.).max(190.))).child(
                div().id("audit-rows").size_full().overflow_y_scroll().track_scroll(&self.office.side).child(list)
            ).vertical_scrollbar(&self.office.side))
            .child(div().border_t_1().border_color(rgb(p.line)).py_3().px_5()
                .child(note(p, "db", "按时间倒序显示最近 50 条模型调用和补充资料授权记录。一次深度起草可能产生多条记录。")))
    }

    pub(in crate::shell) fn privacy_view(
        &self,
        width: f32,
        height: f32,
        cx: &Context<Self>,
    ) -> Div {
        let p = palette(cx);
        let audit = self.office.tab == 1;
        let rows = self
            .screen
            .blocks
            .iter()
            .filter(|b| b.kind == "audit")
            .collect::<Vec<_>>();
        let allowed = self
            .screen
            .blocks
            .iter()
            .any(|b| b.key == "external" && b.value == "on");
        let mut header = line().flex_wrap().gap_2();
        for (i, name, glyph) in [(0, "防护设置", "controls"), (1, "调用记录", "history")] {
            let selected = self.office.tab == i;
            header = header.child(
                chip(p, &format!("privacy-tab-{i}"), name, selected)
                    .aria_label(format!("{}{name}", if selected { "已选，" } else { "" }))
                    .child(icon(glyph, 16.))
                    .when(i == 1, |s| {
                        s.child(div().text_size(px(12.)).child(rows.len().to_string()))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.office.tab = i;
                        cx.notify();
                    })),
            );
        }
        header = header
            .child(div().flex_1())
            .child(badge(
                p,
                if allowed {
                    "当前允许确认后外发"
                } else {
                    "当前仅限本机模型"
                },
            ))
            .when(self.dirty(cx), |s| s.child(caption(p, "有未保存的修改")));
        if !audit {
            header = header.child(self.named("保存设置", cx));
        }
        let content = if audit {
            self.privacy_audit(p, &rows, width, height, cx)
        } else {
            let wide = width >= 825.;
            div()
                .flex()
                .items_start()
                .gap_4()
                .min_w_0()
                .when(!wide, |s| s.flex_col())
                .child(
                    div()
                        .min_w_0()
                        .when(wide, |s| s.flex_1())
                        .when(!wide, |s| s.w_full())
                        .child(self.privacy_policy(p, height, cx)),
                )
                .child(
                    div()
                        .min_w_0()
                        .when(wide, |s| s.flex_1())
                        .when(!wide, |s| s.w_full())
                        .child(self.privacy_preview(p, height, cx)),
                )
        };
        stack()
            .w_full()
            .mx_auto()
            .max_w(px(1350.))
            .gap_4()
            .child(surface(p).p_3().px_4().child(header))
            .child(content)
    }
}
