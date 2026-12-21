use super::editor::{note, typeface};
use super::*;
use gpui_kit::StrikethroughStyle;

fn column(p: Palette, row: &Value, old: bool, changed: bool, wide: bool, size: f32) -> Div {
    let (body, line_key, side) = if old {
        (string(row, "old"), "oldLine", 0)
    } else {
        (string(row, "new"), "newLine", 1)
    };
    let first = num(row, line_key);
    let (fg, bg) = match (p.dark, old) {
        (true, true) => (0xffc4bf, 0x482e37),
        (false, true) => (0x842d22, 0xffefec),
        (true, false) => (0xace8d2, 0x1a413f),
        (false, false) => (0x19543f, 0xe5f6ed),
    };
    let prefix = if !changed {
        ""
    } else if old {
        "− "
    } else {
        "+ "
    };
    let text = body.trim_end_matches(['\r', '\n']).replace('\t', " │ ");
    let accents = row["inline"][side]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|range| {
            let start = range[0].as_u64()? as usize;
            let end = range[1].as_u64()? as usize;
            let bytes = start..end;
            text.get(bytes.clone())?;
            let emphasis = match (p.dark, old) {
                (true, true) => 0x773e4a,
                (true, false) => 0x2a5e4b,
                (false, true) => 0xffd3c9,
                (false, false) => 0xc3ebd8,
            };
            Some((
                bytes,
                HighlightStyle {
                    color: Some(rgb(fg).into()),
                    background_color: Some(rgb(emphasis).into()),
                    font_weight: Some(FontWeight::SEMIBOLD),
                    strikethrough: old.then_some(StrikethroughStyle {
                        thickness: px(1.),
                        color: Some(rgb(fg).into()),
                    }),
                    ..Default::default()
                },
            ))
        })
        .collect::<Vec<_>>();
    let inline = row["inline"].as_array().is_some_and(|sides| {
        sides
            .iter()
            .any(|ranges| ranges.as_array().is_some_and(|ranges| !ranges.is_empty()))
    });
    let color = if changed && !inline { fg } else { p.ink };
    div()
        .min_w_0()
        .when(wide, |b| b.flex_1())
        .px_3()
        .py_2()
        .flex()
        .gap_2()
        .when(body.is_empty(), |b| b.bg(rgb(p.canvas)))
        .when(!body.is_empty(), |b| {
            b.when(changed, |b| b.bg(rgb(bg)))
                .child(
                    caption(p, format!("{prefix}{first}"))
                        .w(px(37.))
                        .pt_1()
                        .flex_none(),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .whitespace_normal()
                        .text_size(px(size))
                        .font_family(typeface())
                        .line_height(px(size * 1.65))
                        .text_color(rgb(color))
                        .child(StyledText::new(text).with_highlights(accents)),
                )
        })
}

impl Desktop {
    fn revision_controls(&self, row: &Value, p: Palette, cx: &Context<Self>) -> Div {
        let mut bar = line().flex_wrap().px_3().py_2().bg(rgb(p.canvas));
        let kind = match string(row, "type") {
            "insert" => "新增",
            "delete" => "删除",
            "ending" => "调整换行",
            _ => "替换",
        };
        bar = bar.child(caption(p, kind));
        let decision = string(row, "decision");
        if !decision.is_empty() {
            bar = bar.child(caption(
                p,
                if decision == "accept" {
                    "已接受"
                } else {
                    "已拒绝"
                },
            ));
        }
        if row["index"].is_string() {
            let index = string(row, "index").to_owned();
            bar = bar.child(div().flex_1());
            for (code, label) in [
                ("accept", "接受"),
                ("reject", "拒绝"),
                ("reset", "清除选择"),
            ] {
                if code == "reset" && decision.is_empty() {
                    continue;
                }
                let index = index.clone();
                let selected = code == decision;
                bar = bar.child(
                    chip(p, &format!("revision-{index}-{code}"), label, selected)
                        .aria_label(format!("{label}该项{kind}"))
                        .aria_selected(selected)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let action = string(&this.screen.desk, "decide");
                            if this.ready && !action.is_empty() {
                                this.request(
                                    json!({"screen":this.screen.id,"action":action,
                                    "values":{"index":index,"decision":code}}),
                                    cx,
                                );
                                cx.notify();
                            }
                        })),
                );
            }
        }
        bar
    }

    pub(in crate::shell) fn compare_view(
        &self,
        width: f32,
        height: f32,
        cx: &Context<Self>,
    ) -> Div {
        let p = palette(cx);
        let d = &self.screen.desk;
        let groups = num(d, "changeGroups");
        let done = num(d, "decided");
        let filter = self.office.only_changes;
        let wide = width >= 700.;
        let old = string(d, "old");
        let new = string(d, "new");
        let mut head = line()
            .flex_wrap()
            .child(self.back_tool(p, "送审与修订", false, cx))
            .child(divider(p))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.screen.title.clone()),
            );
        if self.action_named("以历史稿创建新版本").is_some() {
            head = head.child(self.named("以历史稿创建新版本", cx));
        }
        let mut status = line()
            .flex_wrap()
            .child(heading("版本对照"))
            .child(badge(
                p,
                if groups == 0 {
                    "正文相同".into()
                } else {
                    format!("已处理 {done} / {groups} 项")
                },
            ))
            .child(div().flex_1());
        if let Some(output) = d["output"].as_u64() {
            status = status.child(caption(p, format!("已记录到 V{output}")));
        }
        if d["stale"] == true {
            status = status.child(caption(p, "已有更新版本，此处可回看原修订痕迹。"));
        }
        let apply = string(d, "apply");
        if !apply.is_empty() {
            let enabled = groups == done && self.ready;
            status = status.child(
                button(apply.to_owned(), "保存修订结果".into(), enabled)
                    .when(!enabled, |b| {
                        b.opacity(0.48).cursor_default().tab_stop(false)
                    })
                    .when(enabled, |b| {
                        let key = apply.to_owned();
                        b.on_click(
                            cx.listener(move |this, _, w, cx| this.send_key(&key, false, w, cx)),
                        )
                    }),
            );
        }
        let filters = line()
            .flex_wrap()
            .child(caption(p, format!("对照稿 V{old}　·　修改稿 V{new}")))
            .child(div().flex_1())
            .when(groups > 0, |b| {
                b.child(
                    chip(
                        p,
                        "diff-filter",
                        if filter {
                            "显示全文"
                        } else {
                            "只看改动"
                        },
                        filter,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.office.only_changes = !this.office.only_changes;
                        this.office.paper = ScrollHandle::new();
                        cx.notify()
                    })),
                )
            })
            .child(self.zoom_bar(p, cx));
        let size = 16. * (1. + self.office.zoom as f32 / 10.);
        let mut content = stack().gap_0();
        for row in items(d, "rows") {
            let changed = row["changed"] == true;
            if filter && !changed {
                continue;
            }
            let (before, after) = (string(row, "old"), string(row, "new"));
            let mut pair = div().flex().when(!wide, |s| s.flex_col());
            if wide || !before.is_empty() {
                pair = pair.child(column(p, row, true, changed, wide, size));
            }
            if wide || (changed && !after.is_empty()) {
                pair = pair.child(column(p, row, false, changed, wide, size));
            }
            content = content.child(
                stack()
                    .gap_0()
                    .border_b_1()
                    .border_color(rgb(p.line))
                    .when(changed, |row_view| {
                        row_view.child(self.revision_controls(row, p, cx))
                    })
                    .child(pair),
            );
        }
        for (key, version) in [("notes", old), ("proposedNotes", new)] {
            if !items(d, key).is_empty() {
                let mut notes = stack().p_4().child(heading(format!("V{version} 的批注")));
                for n in items(d, key) {
                    notes = notes.child(note(
                        p,
                        n[0].as_str().unwrap_or_default(),
                        n[1].as_str().unwrap_or_default(),
                    ));
                }
                content = content.child(notes);
            }
        }
        surface(p)
            .gap_0()
            .p_0()
            .overflow_hidden()
            .h(px(height.max(470.)))
            .child(
                stack()
                    .flex_none()
                    .gap_2()
                    .p_3()
                    .border_b_1()
                    .border_color(rgb(p.line))
                    .child(head)
                    .child(status)
                    .child(filters),
            )
            .child(directory::scroller(
                &self.office.paper,
                "compare-text",
                content,
            ))
    }
}
