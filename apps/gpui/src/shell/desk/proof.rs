use super::editor::{note, typeface};
use super::*;
use gpui_kit::InteractiveText;

const EVIDENCE_TAB: usize = 5;

impl Desktop {
    fn proof_header(&self, width: f32, narrow: bool, cx: &Context<Self>) -> Div {
        let d = &self.screen.desk;
        let p = palette(cx);
        let quick = d["save"].is_string();
        let mut top = line()
            .flex_wrap()
            .px_3()
            .py_2()
            .child(self.back_tool(
                p,
                if quick {
                    "修改原文"
                } else {
                    "返回编辑"
                },
                !quick,
                cx,
            ))
            .child(divider(p));
        if quick && let Some(FormField::Single(state)) = self.fields.get("title") {
            top = top
                .child(
                    div().flex_1().min_w(px(140.)).child(
                        Input::new(state)
                            .aria_label("存入工作区的标题")
                            .h(px(36.))
                            .disabled(!self.ready),
                    ),
                )
                .child(self.command(string(d, "save"), "保存到工作区", true, cx));
        } else {
            let model = string(d, "model").to_owned();
            top = top
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.screen.title.clone()),
                )
                .child(badge(p, format!("V{}", string(d, "version"))))
                .child(self.command(string(d, "reviewCenter"), "送审与修订", false, cx))
                .child(button(model.clone(), "模型会审".into(), true).on_click(
                    cx.listener(move |this, _, w, cx| this.send_key(&model, true, w, cx)),
                ));
        }
        let all = items(d, "issues").len();
        let done = self.office.checked.len();
        let mut meta = line()
            .flex_wrap()
            .border_t_1()
            .border_color(rgb(p.line))
            .px_3()
            .py_1()
            .child(
                div()
                    .text_color(rgb(p.accent))
                    .child(icon("filecheck", 17.)),
            )
            .child(caption(
                p,
                if quick {
                    "临时审稿 · 尚未保存"
                } else {
                    "核查已保存版本"
                },
            ));
        if width >= 690. {
            meta = meta.child(caption(p, format!("·  {} 字", num(d, "length"))))
        }
        if width >= 820. && all > 0 {
            meta = meta.child(divider(p)).child(
                div()
                    .w(px(90.))
                    .h(px(5.))
                    .rounded_full()
                    .bg(rgb(p.line))
                    .child(
                        div()
                            .w(px(90. * done as f32 / all as f32))
                            .h_full()
                            .rounded_full()
                            .bg(rgb(p.accent)),
                    ),
            );
        }
        meta = meta
            .child(caption(p, format!("本次已核对 {done} / {all}")))
            .child(div().flex_1());
        if !narrow || !self.office.proof_list {
            meta = meta.child(self.zoom_bar(p, cx))
        }
        if narrow {
            meta = meta.child(
                chip(
                    p,
                    "switch-proof",
                    if self.office.proof_list {
                        "查看原文"
                    } else {
                        "核查面板"
                    },
                    true,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.office.proof_list = !this.office.proof_list;
                    cx.notify()
                })),
            );
        }
        surface(p).p_0().gap_0().child(top).child(meta)
    }

    fn proof_paper(&self, height: f32, cx: &Context<Self>) -> Div {
        let d = &self.screen.desk;
        let p = palette(cx);
        let size = 18. * (1. + self.office.zoom as f32 / 10.);
        let marks = items(d, "issues");
        let mut current = 0;
        let mut paper = div()
            .id("proof-paper")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.office.paper)
            .pt_6()
            .pb_8()
            .px_4();
        let title = self.screen.title.trim();
        let first = string(d, "body")
            .trim_start()
            .lines()
            .next()
            .unwrap_or_default()
            .trim_end();
        // Keep the title slot so the scroll target is always the source line plus one.
        paper = paper.child(div().when(!d["save"].is_string() && first != title, |h| {
            h.text_center()
                .font_family(typeface())
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(24.))
                .line_height(px(36.))
                .px_5()
                .pb_5()
                .child(title.to_string())
        }));
        for (i, paragraph) in string(d, "body").split('\n').enumerate() {
            let mut highlights = Vec::new();
            let mut issue_indices = Vec::new();
            let mut selected = false;
            while current < marks.len() && num(&marks[current], "line") == i {
                let m = &marks[current];
                let active = self.office.mark == Some(current);
                let done = self.office.checked.contains(&current);
                let (fg, bg) = if active {
                    (0xffffff, 0x225cc0)
                } else if done {
                    if p.dark {
                        (0xb9edd9, 0x204b47)
                    } else {
                        (0x19543f, 0xdef3e9)
                    }
                } else if p.dark {
                    (0xffe4ab, 0x634719)
                } else {
                    (0x68400d, 0xffedbd)
                };
                let range = num(m, "start")..num(m, "end");
                if paragraph.get(range.clone()).is_some() {
                    issue_indices.push(current);
                    highlights.push((
                        range,
                        HighlightStyle {
                            background_color: Some(rgb(bg).into()),
                            color: Some(rgb(fg).into()),
                            ..Default::default()
                        },
                    ));
                }
                selected |= active;
                current += 1;
            }
            // Preserve UTF-8 offsets for evidence links while separating table cells visually.
            let display = if paragraph.contains('\t') {
                let sep = " │ ";
                let offset =
                    |pos: usize| pos + paragraph[..pos].matches('\t').count() * (sep.len() - 1);
                for (r, _) in &mut highlights {
                    *r = offset(r.start)..offset(r.end)
                }
                paragraph.replace('\t', sep)
            } else {
                paragraph.to_owned()
            };
            let ranges = highlights.iter().map(|(range, _)| range.clone()).collect();
            let styled = StyledText::new(display).with_highlights(highlights);
            let desktop = cx.entity().downgrade();
            let text = InteractiveText::new(("proof-facts", i), styled).on_click(
                ranges,
                move |index, _, cx| {
                    let _ = desktop.update(cx, |this, cx| {
                        this.open_proof_evidence(issue_indices[index], i + 1);
                        cx.notify();
                    });
                },
            );
            paper = paper.child(
                div()
                    .flex()
                    .gap_3()
                    .py_1()
                    .pr_4()
                    .min_h(px(size * 1.7))
                    .child(
                        caption(p, format!("{}", i + 1))
                            .flex_none()
                            .w(px(32.))
                            .text_right()
                            .pt(px((size * 1.7 - 20.) / 2.))
                            .when(selected, |s| {
                                s.text_color(rgb(p.accent)).font_weight(FontWeight::BOLD)
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(typeface())
                            .text_size(px(size))
                            .line_height(px(size * 1.75))
                            .child(text),
                    ),
            );
        }
        div()
            .flex_1()
            .min_w_0()
            .h(px(height))
            .relative()
            .rounded_md()
            .bg(rgb(p.paper))
            .shadow_sm()
            .border_1()
            .border_color(rgb(p.line))
            .child(paper)
            .vertical_scrollbar(&self.office.paper)
    }

    fn open_proof_evidence(&mut self, issue: usize, line_number: usize) {
        self.office.mark = Some(issue);
        self.office.tab = EVIDENCE_TAB;
        self.office.proof_list = true;
        self.office.side = ScrollHandle::new();
        self.office.paper.scroll_to_top_of_item(line_number);
    }

    fn proof_evidence(&self, cx: &Context<Self>) -> Div {
        let d = &self.screen.desk;
        let p = palette(cx);
        let Some(mark) = self.office.mark.and_then(|i| items(d, "issues").get(i)) else {
            return empty(
                p,
                "pinpoint",
                "请选择核查项",
                "点击正文中标记的文字，或从核查清单选择一项。",
            );
        };
        let quote = string(mark, "label");
        let line_number = num(mark, "line") + 1;
        let candidates = items(mark, "candidates");
        let total = num(mark, "candidateCount");
        let mut view = stack()
            .gap_3()
            .child(caption(
                p,
                format!("文稿第 {line_number} 行 · {}", string(mark, "category")),
            ))
            .child(heading(quote.to_owned()));
        if candidates.is_empty() {
            let detail = if string(mark, "category") == "待补内容" {
                "请补齐相关事实或说明，核实后再定稿。"
            } else if string(d, "materials").is_empty() {
                "此版本没有附参考材料，请对照原始资料。"
            } else {
                "此版本的参考材料未找到对应表述，请补查原始资料。"
            };
            return view.child(empty(p, "pinpoint", "无匹配依据", detail));
        }
        let summary = if total == candidates.len() {
            format!("共 {total} 处候选依据")
        } else {
            format!("共 {total} 处候选依据，显示前 {} 处", candidates.len())
        };
        view = view
            .child(caption(p, summary))
            .child(caption(p, "请核对原文上下文及其适用范围。"));
        for candidate in candidates {
            let text = string(candidate, "excerpt");
            let range = num(candidate, "start")..num(candidate, "end");
            let highlight = HighlightStyle {
                background_color: Some(rgb(p.tint).into()),
                color: Some(rgb(p.accent).into()),
                ..Default::default()
            };
            let styles = text.get(range.clone()).map(|_| (range, highlight));
            let mut line_text = stack().gap_1();
            if candidate["prefix"] == true {
                line_text = line_text.child(caption(p, "…"));
            }
            line_text = line_text.child(StyledText::new(text.to_owned()).with_highlights(styles));
            if candidate["suffix"] == true {
                line_text = line_text.child(caption(p, "…"));
            }
            let path = string(candidate, "path");
            let source_text = string(candidate, "sourceExcerpt");
            view = view.child(
                stack()
                    .gap_2()
                    .p_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(p.line))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(string(candidate, "title").to_owned()),
                    )
                    .child(caption(p, string(candidate, "location").to_owned()))
                    .when(!path.is_empty(), |card| {
                        card.child(caption(p, path.to_owned()).whitespace_normal())
                            .child(caption(p, "引用时保存的快照"))
                    })
                    .child(line_text)
                    .when(!source_text.is_empty(), |card| {
                        card.child(caption(p, "文件名称匹配 · 所选片段"))
                            .child(div().whitespace_normal().child(source_text.to_owned()))
                    }),
            );
        }
        view
    }

    fn marks_view(&self, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let d = &self.screen.desk;
        let marks = items(d, "issues");
        let done = self.office.tab == 1;
        let mut list = stack().gap_2().child(caption(
            p,
            if done {
                "仅保留本次核对进度，可撤回标记。"
            } else {
                "选中条目定位原文，核对后点右侧圆圈。"
            },
        ));
        if d["limited"] == true {
            list = list.child(
                caption(
                    p,
                    format!("仅列出前 {} 项，请分段检查余下内容。", marks.len()),
                )
                .text_color(rgb(p.accent)),
            )
        }
        let mut count = 0;
        for (i, m) in marks
            .iter()
            .enumerate()
            .filter(|(i, _)| self.office.checked.contains(i) == done)
        {
            count += 1;
            let selected = self.office.mark == Some(i);
            let ix = num(m, "line") + 1;
            let quote = string(m, "label");
            let category = string(m, "category");
            let jump = control(
                format!("locate-{i}"),
                format!("查看第 {ix} 行“{quote}”的依据"),
            )
            .flex()
            .flex_col()
            .gap_1()
            .flex_1()
            .min_w_0()
            .hover(move |s| s.text_color(rgb(p.accent)))
            .child(
                line()
                    .child(caption(p, format!("第 {ix} 行  ·  {category}")))
                    .when(selected, |b| {
                        b.child(div().text_color(rgb(p.accent)).child(icon("pinpoint", 14.)))
                    }),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(23.))
                    .child(quote.to_owned()),
            )
            .child(caption(p, string(m, "hint").to_owned()))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.open_proof_evidence(i, ix);
                cx.notify()
            }));
            let toggle = tool(
                p,
                &format!("mark-{i}"),
                &format!(
                    "{}第 {ix} 行 {quote}",
                    if done {
                        "撤回核对"
                    } else {
                        "标记已核对"
                    }
                ),
                if done { "verified" } else { "circle" },
            )
            .when(done, |b| b.text_color(rgb(p.accent)))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.office.checked.remove(&i) {
                    this.office.checked.insert(i);
                }
                if this.office.mark == Some(i) {
                    this.office.mark = None
                }
                cx.notify()
            }));
            list = list.child(
                line()
                    .items_start()
                    .rounded_lg()
                    .border_1()
                    .p_3()
                    .gap_1()
                    .border_color(rgb(if selected { p.accent } else { p.line }))
                    .when(selected, |s| s.bg(rgb(p.tint)))
                    .child(jump)
                    .child(toggle),
            );
        }
        if count == 0 {
            let (label, detail) = if done {
                ("还没有已核对项", "点击待核对条目右侧的圆圈，记录核对进度。")
            } else if marks.is_empty() {
                ("未匹配到核查项", "本地规则仅提示常见信息，仍需人工通读。")
            } else {
                ("本次列表已核对", "请继续核对行文依据、适用范围和表述。")
            };
            list = list.child(empty(p, "filecheck", label, detail))
        }
        list
    }
    fn proof_notes(&self, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let d = &self.screen.desk;
        let mut notes = stack();
        if let Some(m) = self.office.mark.and_then(|i| items(d, "issues").get(i)) {
            notes =
                notes.child(
                    line()
                        .rounded_md()
                        .bg(rgb(p.tint))
                        .px_2()
                        .child(
                            caption(
                                p,
                                format!("第 {} 行  ·  {}", num(m, "line") + 1, string(m, "label")),
                            )
                            .flex_1(),
                        )
                        .child(tool(p, "clear-anchor", "改为全文批注", "cross").on_click(
                            cx.listener(|this, _, _, cx| {
                                this.office.mark = None;
                                cx.notify()
                            }),
                        )),
                );
        } else {
            notes = notes.child(caption(p, "批注范围为全文。选择核查项可以引用原文。"))
        }
        if let Some(FormField::Multi(state)) = self.fields.get("suggestion") {
            notes = notes
                .child(
                    Textarea::new(state)
                        .aria_label("审稿批注")
                        .h(px(112.))
                        .disabled(!self.ready),
                )
                .child(self.named("添加批注", cx));
        }
        for pair in items(d, "notes") {
            notes = notes.child(note(
                p,
                pair[0].as_str().unwrap_or_default(),
                pair[1].as_str().unwrap_or_default(),
            ))
        }
        notes
    }
    fn proof_panel(&self, height: f32, cx: &Context<Self>) -> Div {
        let d = &self.screen.desk;
        let p = palette(cx);
        let all = items(d, "issues").len();
        let done = self.office.checked.len();
        let mut tabs = line()
            .flex_wrap()
            .gap_1()
            .p_2()
            .border_b_1()
            .border_color(rgb(p.line));
        let mut labels = vec![
            (0, format!("待核对 {}", all - done)),
            (1, format!("已核对 {done}")),
        ];
        if d["model"].is_string() {
            labels.push((2, "会审".into()));
            labels.push((3, "批注".into()));
            if !string(d, "materials").is_empty() {
                labels.push((4, "材料".into()))
            }
        }
        labels.push((EVIDENCE_TAB, "依据".into()));
        for (i, t) in labels {
            tabs = tabs.child(
                chip(p, &format!("proof-tab-{i}"), &t, self.office.tab == i).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.office.tab = i;
                        this.office.side = ScrollHandle::new();
                        cx.notify()
                    },
                )),
            );
        }
        let text = |t: &str| {
            div()
                .text_size(px(15.))
                .line_height(px(25.))
                .child(t.to_owned())
        };
        let panel = match self.office.tab {
            2 => {
                let advice = string(d, "advice");
                let initial = string(d, "initial");
                let mut view = stack();
                if advice.is_empty() {
                    view = view.child(empty(
                        p,
                        "spark",
                        "尚无本次会审意见",
                        "点击上方模型会审，核对待发送内容后再提交。",
                    ));
                } else {
                    view = view.child(heading("本次会审意见")).child(text(advice));
                }
                if !initial.is_empty() {
                    view = view.child(heading("起草时的意见")).child(text(initial))
                }
                view
            }
            3 => self.proof_notes(cx),
            4 => stack()
                .child(heading("起草参考材料"))
                .child(text(string(d, "materials"))),
            EVIDENCE_TAB => self.proof_evidence(cx),
            _ => self.marks_view(cx),
        };
        surface(p).p_0().gap_0().h(px(height)).child(tabs).child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .id("proof-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.office.side)
                        .child(div().p_3().child(panel)),
                )
                .vertical_scrollbar(&self.office.side),
        )
    }
    pub(in crate::shell) fn proof_view(&self, width: f32, height: f32, cx: &Context<Self>) -> Div {
        let narrow = width < 770.;
        let h = (height - 115.).max(365.);
        let side = if narrow {
            width
        } else {
            (width * 0.35).clamp(328., 430.)
        };
        let mut split = div().min_w_0().w_full().flex().gap_4();
        if !narrow || !self.office.proof_list {
            split = split.child(self.proof_paper(h, cx))
        }
        if !narrow || self.office.proof_list {
            split = split.child(div().w(px(side)).flex_none().child(self.proof_panel(h, cx)))
        }
        stack()
            .w_full()
            .max_w(px(1550.))
            .mx_auto()
            .child(self.proof_header(width, narrow, cx))
            .child(split)
    }
}
