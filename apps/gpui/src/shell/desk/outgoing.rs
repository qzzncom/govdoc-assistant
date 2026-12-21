use super::*;
use std::collections::HashMap;

// Restore only tokens in the original preview. A permitted value can itself
// contain text that looks like another token and must not be processed twice.
fn sending_text(review: &PendingReview) -> String {
    let allowed = review
        .request
        .items
        .iter()
        .zip(&review.choices)
        .filter(|(_, answer)| **answer == Some(true))
        .map(|(item, _)| (item.substitute.as_str(), item.original.as_str()))
        .collect::<HashMap<_, _>>();
    let preview = &review.request.preview;
    let mut text = String::with_capacity(preview.len());
    for chunk in preview.split_inclusive('】') {
        if let Some(at) = chunk.rfind('【')
            && let Some(original) = allowed.get(&chunk[at..])
        {
            text.push_str(&chunk[..at]);
            text.push_str(original);
        } else {
            text.push_str(chunk)
        }
    }
    text
}

fn review_width() -> Div {
    stack().w_full().max_w(px(1050.)).mx_auto()
}

impl Desktop {
    fn review_option(
        &self,
        idx: usize,
        allow: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let pending = self.outgoing.as_ref().unwrap();
        let item = &pending.request.items[idx];
        let selected = pending.choices[idx] == Some(allow);
        let title = match (pending.request.audio, allow) {
            (true, true) => "放行原声",
            (true, false) => "本机转写",
            (false, true) => "放行原文",
            (false, false) => "替换",
        };
        let name = format!(
            "第 {} 项，{}，{}，{}{}",
            idx + 1,
            item.category,
            item.original,
            if selected { "已选，" } else { "" },
            title
        );
        control(format!("outbound-{idx}-{allow}"), name)
            .aria_selected(selected)
            .flex()
            .items_center()
            .justify_center()
            .min_h(px(36.))
            .gap_2()
            .px_3()
            .rounded_lg()
            .border_1()
            .text_size(px(14.))
            .border_color(rgb(if selected { p.accent } else { p.line }))
            .when(selected, |s| {
                s.bg(rgb(p.tint))
                    .text_color(rgb(p.accent))
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .hover(move |s| s.border_color(rgb(p.accent)))
            .child(icon(if selected { "radio" } else { "circle" }, 16.))
            .child(title)
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(pending) = this.outgoing.as_mut()
                    && let Some(answer) = pending.choices.get_mut(idx)
                {
                    *answer = Some(allow);
                    cx.notify();
                }
            }))
    }

    fn review_item(&self, index: usize, p: Palette, cx: &Context<Self>) -> Div {
        let pending = self.outgoing.as_ref().unwrap();
        let req = &pending.request;
        let item = &req.items[index];
        let mut row = surface(p).p_4().px_5().gap_2().child(
            line()
                .flex_wrap()
                .child(badge(p, format!("{:02}", index + 1)))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(item.category))
                .when(!req.audio, |b| {
                    b.child(caption(p, format!("共 {} 处", item.occurrences)))
                })
                .child(div().flex_1())
                .child(self.review_option(index, false, p, cx))
                .child(self.review_option(index, true, p, cx)),
        );
        let mut values = stack().p_3().rounded_lg().bg(rgb(p.canvas)).gap_2().child(
            line()
                .items_start()
                .child(
                    caption(p, if req.audio { "文件" } else { "原值" })
                        .flex_none()
                        .w(px(64.)),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .line_height(px(23.))
                        .child(item.original.clone()),
                ),
        );
        if !req.audio {
            values = values.child(
                line()
                    .items_start()
                    .child(caption(p, "占位符").flex_none().w(px(64.)))
                    .child(
                        div()
                            .text_color(rgb(p.accent))
                            .min_w_0()
                            .flex_1()
                            .child(item.substitute.clone()),
                    ),
            )
        }
        row = row.child(values);
        if !item.effect.is_empty() {
            row = row.child(caption(p, item.effect));
        }
        row
    }

    fn finish_outgoing(&mut self, send: bool, cx: &mut Context<Self>) {
        let Some(pending) = self.outgoing.as_ref() else {
            return;
        };
        let answer = if send {
            if pending.choices.len() != pending.request.items.len() {
                return;
            }
            let Some(all) = pending
                .choices
                .iter()
                .copied()
                .collect::<Option<Vec<bool>>>()
            else {
                return;
            };
            Some(all)
        } else {
            None
        };
        if let Some(pending) = self.outgoing.take() {
            let _ = pending.answer.send(answer);
            cx.notify();
        }
    }

    pub(in crate::shell) fn outgoing_view(&self, cx: &Context<Self>) -> gpui_kit::Div {
        let Some(pending) = self.outgoing.as_ref() else {
            return div();
        };
        let p = palette(cx);
        let req = &pending.request;
        let count = req.items.len();
        let answered = pending.choices.iter().flatten().count();
        let allow = pending.choices.iter().filter(|a| **a == Some(true)).count();
        let complete = answered == count && count == pending.choices.len();
        let preview = !req.audio && (pending.preview_open || count == 0);
        let title = if req.audio {
            "云端转写确认"
        } else {
            "发送前核对"
        };
        let notice = if req.audio {
            "原声无法自动匿名化，可能包含说话人身份或敏感内容。放行的录音会分段上传，可能产生费用。"
        } else if count == 0 {
            "本轮未识别出需要逐项处理的内容，请核对全文和接收方后再决定是否发送。"
        } else {
            "相同内容合并为一项。选择替换后，接收方会看到占位符。选择放行后，所有对应位置都会发送原值。"
        };
        let mut header = line()
            .flex_wrap()
            .child(
                div()
                    .text_color(rgb(p.accent))
                    .child(icon(if req.audio { "audio" } else { "privacy" }, 22.)),
            )
            .child(heading(title).text_size(px(20.)))
            .child(badge(p, "仅限本次"))
            .child(div().flex_1());
        if !req.audio && count > 0 {
            for (idx, name) in [(false, "逐项确认"), (true, "发送预览")] {
                header = header.child(
                    chip(p, &format!("outgoing-mode-{idx}"), name, preview == idx)
                        .aria_selected(preview == idx)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(review) = this.outgoing.as_mut()
                                && review.preview_open != idx
                            {
                                review.preview_open = idx;
                                review.scroll = ScrollHandle::new();
                                cx.notify();
                            }
                        })),
                );
            }
        }
        let header = div()
            .bg(rgb(p.paper))
            .border_b_1()
            .border_color(rgb(p.line))
            .flex_none()
            .child(
                review_width()
                    .gap_2()
                    .px_5()
                    .py_4()
                    .child(header.when(cfg!(target_os = "macos"), |row| row.pl(px(72.))))
                    .child(
                        line()
                            .items_start()
                            .child(caption(p, "接收方").flex_none())
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(req.destination.clone()),
                            ),
                    )
                    .child(
                        line()
                            .items_start()
                            .child(caption(p, "操作").flex_none())
                            .child(caption(p, req.stage.clone()).min_w_0().flex_1()),
                    ),
            );
        let mut content = review_width().p_5().child(
            line()
                .items_start()
                .child(
                    div()
                        .pt(px(2.))
                        .text_color(rgb(p.accent))
                        .child(icon("lock", 16.)),
                )
                .child(caption(p, notice).text_size(px(14.)).flex_1().min_w_0()),
        );
        if preview {
            let mut paper = surface(p).p_5().gap_3().child(
                line()
                    .flex_wrap()
                    .child(heading("本次发送内容"))
                    .when(!complete, |s| s.child(badge(p, "待选项暂以占位符显示"))),
            );
            for line in sending_text(pending)
                .split("\n\n")
                .filter(|line| !line.is_empty())
            {
                paper = paper.child(
                    div()
                        .text_size(px(16.))
                        .line_height(px(27.))
                        .child(line.to_owned()),
                );
            }
            content = content.child(paper);
        } else {
            if req.audio && !req.preview.trim().is_empty() {
                content = content.child(caption(p, req.preview.clone()));
            }
            for i in 0..count {
                content = content.child(self.review_item(i, p, cx))
            }
        }
        let body = div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("outgoing-body")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&pending.scroll)
                    .child(content),
            )
            .vertical_scrollbar(&pending.scroll);
        let status = if count == 0 {
            "本轮需单独确认".into()
        } else {
            format!(
                "已选 {answered} / {count}   ·   {} {} 项",
                if req.audio { "本机转写" } else { "替换" },
                answered - allow
            )
        };
        let action = if req.audio {
            if allow == 0 && complete {
                "放行 0 项 · 全部本机转写".to_owned()
            } else {
                format!("放行 {allow} 项并转写")
            }
        } else if count == 0 {
            "确认本次发送".to_owned()
        } else if allow == 0 && complete {
            "放行 0 项 · 发送替换稿".to_owned()
        } else {
            format!("放行 {allow} 项并发送")
        };
        let mut footer = line()
            .w_full()
            .max_w(px(1050.))
            .mx_auto()
            .px_5()
            .py_4()
            .flex_wrap()
            .child(
                button("abort-outgoing".into(), "终止发送".into(), false)
                    .on_click(cx.listener(|this, _, _, cx| this.finish_outgoing(false, cx))),
            )
            .child(div().flex_1())
            .child(caption(p, status));
        if complete {
            footer = footer.child(
                button("confirm-outgoing".into(), action, true)
                    .on_click(cx.listener(|this, _, _, cx| this.finish_outgoing(true, cx))),
            )
        } else {
            footer = footer.child(
                line()
                    .min_h(px(36.))
                    .rounded_lg()
                    .px_3()
                    .bg(rgb(p.canvas))
                    .child(caption(
                        p,
                        format!(
                            "放行 {allow} 项 · 还有 {} 项待选",
                            count.saturating_sub(answered)
                        ),
                    )),
            );
        }
        div()
            .size_full()
            .track_focus(&self.root_focus)
            .key_context("OutgoingReview")
            .on_action(
                cx.listener(|this, _: &crate::AbortOutgoing, _, cx| {
                    this.finish_outgoing(false, cx)
                }),
            )
            .flex()
            .flex_col()
            .bg(rgb(p.canvas))
            .text_color(rgb(p.ink))
            .text_size(px(15.))
            .on_action(cx.listener(|this, _: &crate::Quit, w, cx| {
                if this.leave(None, w, cx) {
                    cx.quit()
                }
            }))
            .child(header)
            .child(body)
            .child(
                div()
                    .flex_none()
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .bg(rgb(p.paper))
                    .child(footer),
            )
    }
}
