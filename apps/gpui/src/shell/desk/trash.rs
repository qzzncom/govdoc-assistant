use super::{briefs::section, directory::scroller, *};
use gpui_kit::{PromptButton, PromptLevel, component::tooltip::Tooltip};

const PAGE: usize = 25;
const TYPES: [(&str, &str, &str); 6] = [
    ("", "全部", "layers"),
    ("draft", "文稿", "document"),
    ("meeting", "会议记录", "meetings"),
    ("source", "资料索引", "knowledge"),
    ("org", "单位档案", "organization"),
    ("rule", "自定义规则", "learning"),
];

impl Office {
    pub(in crate::shell) fn reset_trash_filter(&mut self) {
        self.checked.clear();
        self.trash_page = 0;
        self.side = ScrollHandle::new();
    }
}

fn kind(item: &Value) -> usize {
    TYPES
        .iter()
        .position(|(k, _, _)| item["kind"] == *k)
        .unwrap_or(0)
}
fn tick(p: Palette, on: bool, some: bool) -> Div {
    line()
        .size(px(17.))
        .flex_none()
        .justify_center()
        .rounded_sm()
        .border_1()
        .border_color(rgb(if on || some { 0x245dc1 } else { p.muted }))
        .bg(rgb(if on || some { 0x245dc1 } else { p.paper }))
        .text_color(rgb(0xffffff))
        .when(on || some, |b| {
            b.child(icon(if on { "check" } else { "minus" }, 13.))
        })
}

impl Desktop {
    fn process_trash(
        &mut self,
        ids: &[usize],
        purge: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if ids.is_empty() || !self.ready || self.confirming || self.screen.page != "trash" {
            return;
        }
        let d = &self.screen.desk;
        let rows = items(d, "rows");
        let mut counts = [0usize; TYPES.len()];
        let mut tokens = Vec::with_capacity(ids.len());
        let mut titles = Vec::new();
        for &idx in ids {
            let Some(row) = rows.get(idx) else { return };
            if purge && row["locked"] == true {
                return;
            }
            counts[kind(row)] += 1;
            tokens.push(string(row, "token").to_owned());
            if titles.len() < 3 {
                let name = string(row, "title");
                titles.push(format!(
                    "“{}{}”",
                    name.chars().take(36).collect::<String>(),
                    if name.chars().count() > 36 { "…" } else { "" }
                ));
            }
        }
        let verb = if purge { "彻底删除" } else { "恢复" };
        let one = ids.len() == 1;
        let question = if one {
            format!("{verb}{}？", titles[0])
        } else {
            format!("{verb}所选的 {} 项？", ids.len())
        };
        let summary = TYPES
            .iter()
            .enumerate()
            .filter(|(i, _)| counts[*i] > 0)
            .map(|(i, (_, label, _))| format!("{label} {} 项", counts[i]))
            .collect::<Vec<_>>()
            .join("、");
        let mut lines = vec![summary];
        if one {
            let row = &rows[ids[0]];
            lines.push(format!(
                "{}  ·  {}",
                string(row, "date"),
                string(row, "detail")
            ));
        } else {
            lines.push(format!(
                "{}{}",
                titles.join("、"),
                if ids.len() > 3 { "等" } else { "" }
            ));
        }
        if purge {
            lines.push("此操作无法撤销。".to_owned());
            if counts[1] > 0 {
                lines.push(
                    "文稿的全部版本、临时稿、批注及专属交办、审稿和学习记录会一并删除。".into(),
                );
            }
            if counts[2] > 0 {
                lines.push("会议实录和会议信息会一并删除，独立保存的纪要和原始音视频保留。".into());
            }
            if counts[3] > 0 {
                lines.push("本机索引和正文片段会删除，后续扫描可重新建立索引。".into());
            }
            if counts[1] + counts[3] > 0 {
                lines.push("原文件和已导出的文件保留。".into());
            }
        } else {
            lines.push("所选内容将恢复到各自的原栏目。".into());
            if counts[3] > 0 {
                lines.push("恢复的资料索引会重新参与检索和扫描更新。".into());
            }
        }
        let action = string(d, if purge { "purge" } else { "restore" }).to_owned();
        let screen = self.screen.id.clone();
        let query = self.text_value("query", cx).to_string();
        self.confirming = true;
        let answer = w.prompt(
            if purge {
                PromptLevel::Warning
            } else {
                PromptLevel::Info
            },
            &question,
            Some(&lines.join("\n")),
            &[
                PromptButton::Cancel("取消".into()),
                PromptButton::Other(verb.into()),
            ],
            cx,
        );
        cx.spawn_in(w, async move |view, cx| {
            let approved = matches!(answer.await, Ok(1));
            let _ = view.update(cx, |this, cx| {
                this.confirming = false;
                if approved && this.ready && this.screen.id == screen {
                    this.request(
                        json!({"screen":screen,"action":action,
                        "values":{"selection":tokens,"confirmation":action,"query":query}}),
                        cx,
                    );
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn trash_actions(&self, p: Palette, chosen: &[usize], locked: bool, cx: &Context<Self>) -> Div {
        let count = chosen.len();
        let mut bar = line().flex_wrap();
        if count > 0 {
            bar = bar.child(badge(p, format!("已选 {count} 项"))).child(
                chip(p, "trash-unselect", "取消选择", false).on_click(cx.listener(
                    |this, _, _, cx| {
                        if this.ready && !this.confirming {
                            this.office.checked.clear();
                            cx.notify();
                        }
                    },
                )),
            );
        } else {
            bar = bar.child(caption(p, "勾选后可批量恢复或彻底删除。"));
        }
        bar = bar.child(div().flex_1());
        for (purge, verb) in [(false, "恢复所选"), (true, "彻底删除")] {
            let enabled = count > 0 && !(locked && purge) && self.ready && !self.confirming;
            let ids = chosen.to_vec();
            let danger = if p.dark { 0xffaea8 } else { 0xa32a24 };
            bar = bar.child(
                button(
                    format!("trash-batch-{purge}"),
                    verb.into(),
                    !purge && enabled,
                )
                .aria_label(format!("{verb}，已选择 {count} 项"))
                .when(purge, |b| b.text_color(rgb(danger)))
                .when(!enabled, |b| b.opacity(0.48).cursor_default())
                .when(enabled, |b| {
                    b.on_click(
                        cx.listener(move |this, _, w, cx| this.process_trash(&ids, purge, w, cx)),
                    )
                }),
            );
        }
        bar
    }

    fn trash_row(
        &self,
        idx: usize,
        row: &Value,
        wide: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let (_, label, glyph) = TYPES[kind(row)];
        let name = string(row, "title");
        let date = string(row, "date");
        let detail = string(row, "detail");
        let checked = self.office.checked.contains(&idx);
        let locked = row["locked"] == true;
        let meta = if wide {
            detail.to_string()
        } else {
            format!("{label}  ·  {date}  ·  {detail}")
        };
        let tooltip = format!("{label}  ·  {name}\n{detail}\n移入时间  {date}");
        let mut info = stack()
            .gap_1()
            .flex_1()
            .child(
                div()
                    .truncate()
                    .text_size(px(15.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(name.to_owned()),
            )
            .child(caption(p, meta).truncate());
        if locked {
            info = info.child(
                caption(p, "有关联记录，仅可恢复。").text_color(rgb(if p.dark {
                    0xffcd83
                } else {
                    0x915000
                })),
            );
        }
        let handler = control(
            format!("select-trash-{idx}"),
            format!("选择{label}，{name}，移入时间 {date}"),
        )
        .aria_selected(checked)
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap_3()
        .py_3()
        .child(tick(p, checked, false))
        .when(wide, |s| {
            s.child(
                line()
                    .size(px(34.))
                    .flex_none()
                    .rounded_lg()
                    .justify_center()
                    .bg(rgb(p.canvas))
                    .text_color(rgb(p.accent))
                    .child(icon(glyph, 18.)),
            )
        })
        .child(info)
        .when(wide, |s| {
            s.child(caption(p, label).w(px(94.)).flex_none())
                .child(caption(p, date.to_owned()).w(px(144.)).flex_none())
        })
        .tooltip(move |w, cx| Tooltip::new(tooltip.clone()).build(w, cx))
        .on_click(cx.listener(move |this, _, _, cx| {
            if this.ready && !this.confirming {
                if !this.office.checked.remove(&idx) {
                    this.office.checked.insert(idx);
                }
                cx.notify();
            }
        }));
        let mut buttons = line().w(px(136.)).justify_end().flex_none();
        for (purge, verb) in [(false, "恢复"), (true, "彻底删除")] {
            if locked && purge {
                continue;
            }
            buttons = buttons.child(
                chip(p, &format!("trash-{purge}-{idx}"), verb, false)
                    .aria_label(format!("{verb}{label}，{name}"))
                    .text_color(rgb(if !purge {
                        p.accent
                    } else if p.dark {
                        0xffaea8
                    } else {
                        0xa32a24
                    }))
                    .on_click(
                        cx.listener(move |this, _, w, cx| this.process_trash(&[idx], purge, w, cx)),
                    ),
            );
        }
        line()
            .flex_none()
            .border_b_1()
            .border_color(rgb(p.line))
            .px_4()
            .when(checked, |s| s.bg(rgb(p.tint)))
            .when(!checked, |s| s.hover(move |h| h.bg(rgb(p.canvas))))
            .child(handler)
            .child(buttons)
    }

    pub(in crate::shell) fn trash_view(&self, width: f32, height: f32, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let rows = items(&self.screen.desk, "rows");
        let query = self.text_value("query", cx).trim().to_lowercase();
        let mut counts = [0usize; TYPES.len()];
        let mut matched = Vec::new();
        for (idx, row) in rows.iter().enumerate() {
            if !query.is_empty()
                && !["title", "detail"]
                    .iter()
                    .any(|key| string(row, key).to_lowercase().contains(&query))
            {
                continue;
            }
            let ty = kind(row);
            counts[0] += 1;
            counts[ty] += 1;
            if self.office.tab == 0 || self.office.tab == ty {
                matched.push(idx);
            }
        }
        let wide = width >= 815.;
        let mut tabs = line().flex_wrap().gap_1();
        for (i, (_, label, _)) in TYPES.iter().enumerate() {
            let active = i == self.office.tab;
            tabs = tabs.child(
                chip(
                    p,
                    &format!("trash-type-{i}"),
                    &format!("{label}  {}", counts[i]),
                    active,
                )
                .aria_selected(active)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.ready && !this.confirming && this.office.tab != i {
                        this.office.tab = i;
                        this.office.reset_trash_filter();
                        cx.notify();
                    }
                })),
            );
        }
        let mut card = surface(p)
            .gap_0()
            .p_0()
            .overflow_hidden()
            .h(px(height.max(484.)))
            .w_full()
            .max_w(px(1400.))
            .mx_auto();
        let top = stack()
            .flex_none()
            .gap_3()
            .p_4()
            .child(
                line()
                    .flex_wrap()
                    .child(section(p, "trash", "已删除的内容"))
                    .child(badge(p, format!("{} 项", rows.len())))
                    .child(div().flex_1())
                    .child(
                        self.directory_search(p, "搜索名称或资料路径", cx)
                            .w(px(if wide { 300. } else { 214. })),
                    ),
            )
            .child(tabs);
        card = card.child(top);
        if matched.is_empty() {
            let (title, detail) = if rows.is_empty() {
                (
                    "回收站为空",
                    "删除文稿、会议、资料索引、单位档案和自定义规则后，可在这里恢复。",
                )
            } else if !query.is_empty() {
                ("没有匹配的条目", "请更换关键词，或切换类型查看其他结果。")
            } else {
                ("此分类暂无内容", "切换到“全部”查看其他已删除的内容。")
            };
            return card.child(
                stack()
                    .flex_1()
                    .justify_center()
                    .child(empty(p, "trash", title, detail)),
            );
        }
        let chosen = matched
            .iter()
            .copied()
            .filter(|idx| self.office.checked.contains(idx))
            .collect::<Vec<_>>();
        let locked = chosen
            .iter()
            .copied()
            .filter(|i| rows[*i]["locked"] == true)
            .collect::<Vec<_>>();
        let mut actions = stack()
            .flex_none()
            .gap_2()
            .px_4()
            .pb_3()
            .child(self.trash_actions(p, &chosen, !locked.is_empty(), cx));
        if !locked.is_empty() {
            actions = actions.child(
                line()
                    .flex_wrap()
                    .child(caption(
                        p,
                        format!(
                            "所选单位中有 {} 项仍被文稿、交办或审稿档案引用。",
                            locked.len()
                        ),
                    ))
                    .child(
                        chip(p, "trash-skip-linked", "取消勾选关联单位", false)
                            .text_color(rgb(p.accent))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.ready && !this.confirming {
                                    for i in &locked {
                                        this.office.checked.remove(i);
                                    }
                                    cx.notify();
                                }
                            })),
                    ),
            );
        }
        let total = matched.len();
        let pages = total.div_ceil(PAGE);
        let page = self.office.trash_page.min(pages - 1);
        let start = page * PAGE;
        let end = (start + PAGE).min(total);
        let all = chosen.len() == total;
        let visible = matched[start..end].to_vec();
        let mut header = line()
            .px_4()
            .py_2()
            .flex_none()
            .bg(rgb(p.canvas))
            .border_t_1()
            .border_b_1()
            .border_color(rgb(p.line));
        let selection = control(
            "trash-select-all",
            format!("全选当前筛选结果，共 {total} 项"),
        )
        .aria_selected(all)
        .flex()
        .items_center()
        .gap_3()
        .h(px(28.))
        .child(tick(p, all, !chosen.is_empty()))
        .child(caption(
            p,
            if all {
                format!("取消全选  ·  {total} 项")
            } else {
                if pages > 1 {
                    format!("全选所有页  ·  {total} 项")
                } else {
                    format!("全选  ·  {total} 项")
                }
            },
        ))
        .on_click(cx.listener(move |this, _, _, cx| {
            if this.ready && !this.confirming {
                this.office.checked.clear();
                if !all {
                    this.office.checked.extend(matched.iter().copied());
                }
                cx.notify();
            }
        }));
        header = header
            .child(selection)
            .child(div().flex_1())
            .when(wide, |h| {
                h.child(caption(p, "类型").w(px(98.)))
                    .child(caption(p, "移入时间").w(px(144.)))
            })
            .child(caption(p, "操作").text_right().w(px(136.)).pr_2());
        let mut body = stack().gap_0();
        // Only render one page at a time. A batch may span every matching page.
        for i in visible {
            body = body.child(self.trash_row(i, &rows[i], wide, p, cx));
        }
        let mut footer = line()
            .px_4()
            .py_3()
            .flex_none()
            .border_t_1()
            .border_color(rgb(p.line))
            .child(caption(
                p,
                format!("第 {}–{} 项，共 {total} 项", start + 1, end),
            ))
            .child(div().flex_1());
        if pages > 1 {
            for (forward, glyph, label, enabled) in [
                (false, "prev", "上一页", page > 0),
                (true, "next", "下一页", page + 1 < pages),
            ] {
                if forward {
                    footer = footer.child(caption(p, format!("{} / {pages}", page + 1)));
                }
                footer = footer.child(
                    tool(p, &format!("trash-{glyph}"), label, glyph)
                        .when(!enabled, |b| b.opacity(0.4).cursor_default())
                        .when(enabled, |b| {
                            b.on_click(cx.listener(move |this, _, _, cx| {
                                if this.ready && !this.confirming {
                                    this.office.trash_page = if forward {
                                        page + 1
                                    } else {
                                        page.saturating_sub(1)
                                    };
                                    this.office.side = ScrollHandle::new();
                                    cx.notify();
                                }
                            }))
                        }),
                );
            }
        }
        card.child(actions)
            .child(header)
            .child(scroller(&self.office.side, "trash-list", body))
            .child(footer)
    }
}
