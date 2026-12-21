use super::*;
use gpui_kit::{PromptButton, PromptLevel, relative};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct Progress {
    started: Option<Instant>,
    pub stage: String,
    pub percent: Option<u8>,
    pub stopping: bool,
    expanded: bool,
}

fn elapsed(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

impl Desktop {
    pub(super) fn start_timer(&mut self, cx: &mut Context<Self>) {
        let started = Instant::now();
        self.progress = Progress {
            started: Some(started),
            ..Default::default()
        };
        cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let ticking = view.update(cx, |this, cx| {
                    if this.progress.started != Some(started) {
                        return false;
                    }
                    cx.notify();
                    true
                });
                if !matches!(ticking, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    // A close request may proceed synchronously only when no confirmation is pending.
    pub(crate) fn leave(
        &mut self,
        target: Option<Value>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.confirming {
            return false;
        }
        let quitting = target.is_none();
        let dirty = self.dirty(cx);
        let detail = if self.recording.is_some() || self.pending_recording.is_some() {
            "录音还没有转成文字，离开后将丢失这段录音和未保存的修改。"
        } else if !self.ready {
            "当前操作还没完成，退出可能中断处理。"
        } else if self.manuscript.grid.is_some() {
            "表格还有未提交的内容，离开会丢失本次单元格修改。"
        } else if dirty && self.screen.draft_id.is_some() {
            "请确认正文改动已保存为新版本。未提交的意见和修改理由可能丢失。"
        } else if dirty {
            "您填写的内容还没有保存，离开后可能丢失。"
        } else {
            if let Some(request) = target {
                self.request(request, cx);
                cx.notify();
            }
            return quitting;
        };
        self.confirming = true;
        let answer = window.prompt(
            PromptLevel::Warning,
            if quitting {
                "确定退出公文助手？"
            } else {
                "确定离开当前页面？"
            },
            Some(detail),
            &[
                PromptButton::Cancel("留在此页".into()),
                PromptButton::Other(
                    if quitting {
                        "仍要退出"
                    } else {
                        "仍要离开"
                    }
                    .into(),
                ),
            ],
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            let confirmed = matches!(answer.await, Ok(1));
            let _ = view.update_in(cx, |this, _, cx| {
                this.confirming = false;
                if confirmed {
                    match target {
                        Some(request) => {
                            this.pending_recording = None;
                            this.request(request, cx)
                        }
                        None => cx.quit(),
                    }
                }
                cx.notify();
            });
        })
        .detach();
        false
    }

    pub(super) fn status_view(&self, cx: &Context<Self>) -> gpui_kit::Div {
        let pal = palette(cx);
        let state = &self.progress;
        let recorded = self.recording.as_ref().map(Recording::seconds);
        let recording = recorded.is_some();
        let accent = if self.error || recording {
            if pal.dark { 0xffb2a0 } else { 0x9a3429 }
        } else {
            pal.accent
        };
        let mut text = div().min_w_0().flex_1().flex().flex_col().gap_1();
        if let Some(start) = state.started {
            let mut label = if state.stopping {
                "正在停止".to_string()
            } else if recorded.is_some_and(|s| s >= Recording::LIMIT_SECONDS) {
                "已达录音上限".to_string()
            } else if recording {
                "正在录音".to_string()
            } else if !state.stage.is_empty() {
                state.stage.clone()
            } else if self.can_stop {
                "处理中".to_string()
            } else {
                "处理中".to_string()
            };
            if let Some(percent) = state.percent {
                label.push_str(&format!("  {}%", percent.min(100)));
            }
            if let Some(seconds) = recorded {
                label.push_str(&format!("   ·   已录制 {}", elapsed(seconds as u64)));
            } else {
                label.push_str(&format!(
                    "   ·   已用时 {}",
                    elapsed(start.elapsed().as_secs())
                ));
            }
            text = text.child(
                div()
                    .truncate()
                    .text_color(rgb(accent))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(label),
            );
        }
        let more = self.status.chars().count() > 24 || self.status.contains('\n');
        text = text.child(
            div()
                .id("status-message")
                .text_color(rgb(if self.error { accent } else { pal.ink }))
                .when(!state.expanded, |d| d.truncate())
                .when(state.expanded, |d| d.max_h(px(104.)).overflow_y_scroll())
                .child(self.status.clone()),
        );
        let controls = div()
            .flex()
            .items_center()
            .gap_2()
            .px_4()
            .py_2()
            .child(text)
            .when(more || state.expanded, |d| {
                d.child(
                    button(
                        "status-detail".into(),
                        if state.expanded { "收起" } else { "详情" }.into(),
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.progress.expanded = !this.progress.expanded;
                        cx.notify();
                    })),
                )
            })
            .when(self.can_stop, |d| {
                d.child(
                    button("cancel-generation".into(), "取消操作".into(), false).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.backend.send(json!({"stopStream":true}));
                            this.can_stop = false;
                            this.progress.stopping = true;
                            this.status = "正在停止操作，请稍候…".into();
                            cx.notify();
                        }),
                    ),
                )
            })
            .when(recording, |d| {
                d.child(
                    button("finish-recording".into(), "结束并转写".into(), true)
                        .on_click(cx.listener(|this, _, w, cx| this.record(w, cx))),
                )
            })
            .when(self.playback.is_some(), |d| {
                d.child(
                    button("stop-playback".into(), "停止回听".into(), false).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.playback = None;
                            this.status.clear();
                            cx.notify();
                        },
                    )),
                )
            })
            .when(self.ready && self.pending_recording.is_some(), |d| {
                d.child(
                    button("retry-recording".into(), "重新转写".into(), true)
                        .on_click(cx.listener(|this, _, w, cx| this.record(w, cx))),
                )
                .child(
                    button("discard-recording".into(), "放弃录音".into(), false).on_click(
                        cx.listener(|_, _, w, cx| {
                            let choice = w.prompt(
                                PromptLevel::Warning,
                                "放弃这段未转写的录音？",
                                Some(
                                    "这段录音只保存在内存中，放弃后无法恢复。已录入的文字会保留。",
                                ),
                                &[
                                    PromptButton::Cancel("保留录音".into()),
                                    PromptButton::Other("放弃录音".into()),
                                ],
                                cx,
                            );
                            cx.spawn_in(w, async move |view, cx| {
                                if matches!(choice.await, Ok(1)) {
                                    let _ = view.update(cx, |this, cx| {
                                        this.pending_recording = None;
                                        this.status.clear();
                                        this.error = false;
                                        cx.notify()
                                    });
                                }
                            })
                            .detach();
                        }),
                    ),
                )
            })
            .when(
                self.ready
                    && self.pending_recording.is_none()
                    && !recording
                    && self.playback.is_none(),
                |d| {
                    d.child(
                        button("dismiss-status".into(), "关闭".into(), false).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.status.clear();
                                this.error = false;
                                this.progress = Progress::default();
                                cx.notify();
                            }),
                        ),
                    )
                },
            );
        div()
            .flex_none()
            .text_sm()
            .border_t_1()
            .border_color(rgb(pal.line))
            .bg(rgb(if self.error || recording {
                if pal.dark { 0x44252d } else { 0xfff2ee }
            } else {
                pal.paper
            }))
            .when_some(state.percent, |d, percent| {
                d.child(
                    div().bg(rgb(0xdbe7f7)).h(px(3.)).w_full().child(
                        div()
                            .h_full()
                            .bg(rgb(accent))
                            .w(relative(percent.min(100) as f32 / 100.)),
                    ),
                )
            })
            .child(controls)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn elapsed_time_does_not_wrap_after_an_hour() {
        assert_eq!(elapsed(8), "00:08");
        assert_eq!(elapsed(3781), "63:01");
    }
}
