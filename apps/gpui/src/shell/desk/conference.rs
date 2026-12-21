use super::briefs::section;
use super::*;
use gpui_kit::{PromptButton, PromptLevel};

impl Desktop {
    pub(in crate::shell) fn save_meeting(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(b) = self.action_named("保存记录") {
            self.send_key(&b.key.clone(), false, w, cx);
        }
    }
    fn meeting_bar(&self, width: f32, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let old = self.screen.desk["legacy"] == true;
        let changed = self.dirty(cx);
        let state = if old {
            "旧版 · 将另存副本"
        } else if changed {
            "有未保存的修改"
        } else if self.screen.desk["saved"] == true {
            "已保存"
        } else {
            "新会议"
        };
        let mut top = line()
            .flex_wrap()
            .child(div().text_color(rgb(p.accent)).child(icon("meetings", 21.)));
        if let Some(FormField::Single(field)) = self.fields.get("title") {
            top = top.child(
                div().min_w(px(148.)).flex_1().child(
                    Input::new(field)
                        .aria_label("会议名称")
                        .appearance(false)
                        .text_size(px(19.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .h(px(38.))
                        .disabled(!self.ready),
                ),
            );
        }
        if width >= 700. || old {
            top = top.child(caption(p, state).when(changed || old, |t| t.text_color(rgb(p.accent))))
        }
        top = top.child(
            div()
                .when(self.recording.is_some(), |b| b.opacity(0.55))
                .child(
                    line()
                        .flex_wrap()
                        .child(self.named("保存记录", cx))
                        .child(self.named("保存并整理纪要", cx)),
                ),
        );
        let mut tools = line()
            .flex_wrap()
            .px_3()
            .py_2()
            .border_t_1()
            .border_color(rgb(p.line))
            .child(self.recording_tool(p, "开始录音", cx))
            .child(self.file_tool(p, "导入音视频", "audio", cx))
            .child(self.file_tool(p, "导入文档", "filein", cx))
            .child(div().flex_1());
        if width < 700. && !old {
            tools = tools.child(caption(p, state))
        }
        if width >= 735. {
            tools = tools.child(
                line()
                    .text_color(rgb(p.muted))
                    .child(icon("lock", 15.))
                    .child(caption(p, "每段最长 10 分钟  ·  云端转写前需确认")),
            )
        }
        tools = tools.child(
            chip(p, "new-meeting", "新建会议", false)
                .child(icon("plus", 16.))
                .on_click(cx.listener(|this, _, w, cx| this.navigate("meetings", w, cx))),
        );
        surface(p)
            .gap_0()
            .p_0()
            .child(top.px_4().py_2())
            .child(tools)
    }
    fn transcript(&self, h: f32, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let body = self.text_value("message", cx);
        let summary = format!(
            "{} 字  ·  {} 段",
            body.chars().count(),
            body.lines().filter(|l| !l.trim().is_empty()).count()
        );
        let top = line()
            .flex_wrap()
            .px_5()
            .py_2()
            .border_b_1()
            .border_color(rgb(p.line))
            .child(section(p, "align", "会议实录"))
            .child(caption(p, summary))
            .child(div().flex_1())
            .child(self.zoom_bar(p, cx));
        let mut footer = line()
            .flex_wrap()
            .gap_1()
            .border_t_1()
            .border_color(rgb(p.line))
            .px_4()
            .py_2()
            .child(caption(p, "追加到末尾"));
        for (key, label, content) in [
            ("agenda", "议题", "【议题】"),
            ("speaker", "发言", "发言人："),
            ("decision", "议定事项", "【议定事项】"),
            ("todo", "待确认", "【待确认】"),
        ] {
            footer = footer.child(
                chip(p, key, label, false)
                    .aria_label(format!("在实录末尾添加{label}"))
                    .text_color(rgb(p.accent))
                    .child(icon("plus", 13.))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.append_text("message", content, w, cx)
                    })),
            );
        }
        let font = 17. * (1. + self.office.zoom as f32 / 10.);
        let mut panel = surface(p).p_0().gap_0().h(px(h)).child(top);
        if let Some(FormField::Multi(input)) = self.fields.get("message") {
            panel = panel.child(
                div().min_h_0().flex_1().px_5().py_3().child(
                    Textarea::new(input)
                        .appearance(false)
                        .h_full()
                        .aria_label("会议实录")
                        .text_size(px(font))
                        .line_height(px(font * 1.75))
                        .disabled(!self.ready),
                ),
            );
        }
        panel.child(footer)
    }
    fn meeting_notes(&self, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let mut page = stack().gap_3().p_4();
        for key in ["when", "place", "host"] {
            page = page.child(self.form_field(key, cx))
        }
        for (key, label, height) in [
            ("people", "参会人员", 76.),
            ("followup", "议定事项与责任分工", 108.),
        ] {
            page = page.child(
                stack()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(label),
                    )
                    .child(self.multiline(key, label, height, 15., true)),
            )
        }
        page.child(caption(
            p,
            "保存并整理纪要时，这些信息和实录会一起带入任务简报。",
        ))
    }
    fn meeting_change_allowed(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.ready || self.confirming {
            return false;
        }
        if self.recording.is_some() || self.pending_recording.is_some() {
            self.status = "请先处理当前录音，再管理会议记录。".into();
        } else if self.dirty(cx) {
            self.status = "当前会议有未保存的修改，请先保存记录。".into();
        } else {
            return true;
        }
        cx.notify();
        false
    }
    fn trash_meeting_button(&self, row: &Value, cx: &Context<Self>) -> Stateful<Div> {
        let title = string(row, "title");
        let key = string(row, "trash").to_owned();
        let detail = format!(
            "「{title}」\n更新时间  {}\n\n可在左侧「回收站」中恢复会议实录和会议信息。已另存的纪要和原始音视频会保留。",
            string(row, "updated")
        );
        chip(palette(cx), &key, "移入回收站", false)
            .aria_label(format!("将会议记录「{title}」移入回收站"))
            .child(icon("trash", 14.))
            .on_click(cx.listener(move |this, _, window, cx| {
                if !this.meeting_change_allowed(cx) {
                    return;
                }
                this.confirming = true;
                let result = window.prompt(
                    PromptLevel::Warning,
                    "将这条会议记录移入回收站？",
                    Some(&detail),
                    &[
                        PromptButton::Cancel("取消".into()),
                        PromptButton::Other("移入回收站".into()),
                    ],
                    cx,
                );
                let screen = this.screen.id.clone();
                let key = key.clone();
                cx.spawn_in(window, async move |view, cx| {
                    let confirmed = matches!(result.await, Ok(1));
                    let _ = view.update_in(cx, |this, w, cx| {
                        this.confirming = false;
                        if confirmed && this.screen.id == screen && this.meeting_change_allowed(cx)
                        {
                            let mut values = this.values(w, cx);
                            values.insert("_confirmedMeeting".into(), key.clone());
                            this.request(json!({"screen":screen,"action":key,"values":values}), cx);
                            cx.notify();
                        }
                    });
                })
                .detach();
            }))
    }
    fn recent_meetings(&self, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let mut page = stack().p_3().gap_1();
        let filter = self.text_value("findMeeting", cx).trim().to_lowercase();
        let rows = items(&self.screen.desk, "recent");
        let blocked = !self.ready
            || self.recording.is_some()
            || self.pending_recording.is_some()
            || self.dirty(cx);
        let mut count = 0;
        for row in rows {
            let name = string(row, "title");
            if !filter.is_empty() && !name.to_lowercase().contains(&filter) {
                continue;
            }
            count += 1;
            let mut card = stack()
                .gap_0()
                .py_1()
                .border_b_1()
                .border_color(rgb(p.line));
            let title = line()
                .child(
                    div()
                        .text_color(rgb(p.accent))
                        .child(icon("timerange", 16.)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight::MEDIUM)
                        .child(name.to_owned()),
                );
            let key = string(row, "key").to_owned();
            let current = row["current"] == true;
            let tag = if row["legacy"] == true {
                "旧版 · 仅另存".into()
            } else if current {
                "正在编辑".into()
            } else {
                format!("{} 字", string(row, "chars"))
            };
            card = card.child(
                control(
                    key.clone(),
                    format!("{}会议 {name}", if current { "当前" } else { "打开" }),
                )
                .flex()
                .flex_col()
                .gap_1()
                .rounded_lg()
                .p_2()
                .when(current, |s| s.bg(rgb(p.tint)))
                .hover(move |s| s.bg(rgb(p.tint)))
                .child(title)
                .child(
                    line()
                        .child(caption(p, string(row, "updated").to_owned()))
                        .child(div().flex_1())
                        .child(caption(p, tag)),
                )
                .on_click(cx.listener(move |this, _, w, cx| {
                    if !current {
                        this.send_key(&key, true, w, cx)
                    }
                })),
            );
            if row["trash"].is_string() {
                card = card.child(
                    line()
                        .justify_end()
                        .when(blocked, |b| b.opacity(0.55))
                        .child(self.trash_meeting_button(row, cx)),
                );
            }
            page = page.child(card);
        }
        if count == 0 {
            page = page.child(if !filter.is_empty() && !rows.is_empty() {
                empty(p, "search", "没有匹配的会议", "请缩短关键词或清空搜索框。")
            } else {
                empty(p, "calendar", "暂无会议记录", "保存后可在这里继续整理。")
            });
        }
        page
    }
    fn meeting_panel(&self, h: f32, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let history = self.office.tab == 1;
        let mut panel = div().flex().flex_col().h(px(h)).min_w_0();
        if history && let Some(FormField::Single(input)) = self.fields.get("findMeeting") {
            panel = panel.child(
                div().px_4().pt_3().child(
                    Input::new(input)
                        .aria_label("搜索会议名称")
                        .h(px(36.))
                        .disabled(!self.ready),
                ),
            );
            if self.dirty(cx) {
                panel = panel.child(caption(p, "保存当前修改后可管理会议记录。").px_4().pt_2());
            }
        }
        let view = if history {
            self.recent_meetings(cx)
        } else {
            self.meeting_notes(cx)
        };
        panel
            .child(
                div()
                    .relative()
                    .min_h_0()
                    .flex_1()
                    .child(
                        div()
                            .id("meeting-panel")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.office.side)
                            .child(view),
                    )
                    .vertical_scrollbar(&self.office.side),
            )
            .text_color(rgb(p.ink))
    }
    pub(in crate::shell) fn conference_view(
        &self,
        width: f32,
        height: f32,
        cx: &Context<Self>,
    ) -> Div {
        let p = palette(cx);
        let width = width.min(1450.);
        let wide = width >= 820.;
        let side = (width * 0.32).clamp(315., 410.);
        let h = (height - 124.).max(395.);
        let mut tabs = line()
            .flex_wrap()
            .px_3()
            .py_2()
            .gap_1()
            .border_b_1()
            .border_color(rgb(p.line));
        for (i, label) in [(2, "会议实录"), (0, "会议信息"), (1, "近期会议")] {
            if i == 2 && wide {
                continue;
            }
            tabs = tabs.child(
                chip(
                    p,
                    &format!("meeting-tab-{i}"),
                    label,
                    self.office.tab == i || (wide && self.office.tab == 2 && i == 0),
                )
                .when(i == 1, |b| {
                    b.child(
                        div()
                            .text_size(px(12.))
                            .child(items(&self.screen.desk, "recent").len().to_string()),
                    )
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.office.tab = i;
                    this.office.side = ScrollHandle::new();
                    cx.notify()
                })),
            );
        }
        let mut view = stack()
            .gap_3()
            .w_full()
            .mx_auto()
            .max_w(px(width))
            .child(self.meeting_bar(width, cx));
        if wide {
            let panel = surface(p)
                .p_0()
                .gap_0()
                .w(px(side))
                .flex_none()
                .child(tabs)
                .child(self.meeting_panel(h - 50., cx));
            view = view.child(
                div()
                    .flex()
                    .gap_4()
                    .items_start()
                    .child(div().min_w_0().flex_1().child(self.transcript(h, cx)))
                    .child(panel),
            );
        } else {
            view = view.child(surface(p).p_0().gap_0().child(tabs));
            view = view.child(if self.office.tab == 2 {
                self.transcript(h - 34., cx)
            } else {
                surface(p).p_0().child(self.meeting_panel(h - 34., cx))
            });
        }
        view
    }
}
