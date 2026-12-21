use super::*;
use crate::shell::manuscript::Grid;

fn cell(value: &str, w: &mut Window, cx: &mut Context<Desktop>) -> Entity<InputState> {
    let text = value.to_owned();
    cx.new(|cx| InputState::new(w, cx).default_value(text))
}

fn surround(
    body: &str,
    range: std::ops::Range<usize>,
    value: &str,
) -> (String, std::ops::Range<usize>) {
    let before = if range.start > 0 && !body[..range.start].ends_with('\n') {
        "\n"
    } else {
        ""
    };
    let after = if body[range.end..].starts_with('\n') {
        ""
    } else {
        "\n"
    };
    let start = range.start + before.len();
    (
        format!("{before}{value}{after}"),
        start..start + value.len(),
    )
}

impl Desktop {
    /// Use the input's actual wrapped row bounds so the grid tracks zoom,
    /// scroll and window resizing without changing the underlying text offsets.
    pub(super) fn block_overlays(
        &self,
        field: &TextareaState,
        size: f32,
        p: Palette,
        cx: &Context<Self>,
    ) -> Vec<gpui_kit::AnyElement> {
        let d = &self.manuscript;
        let mut overlays = vec![];
        if d.rich.tables.is_empty() && d.rich.breaks.is_empty() {
            return overlays;
        }
        let Some(origin) = field.row_bounds(0) else {
            return overlays;
        };
        let mut starts = vec![0usize];
        starts.extend(d.mirror.match_indices('\n').map(|(p, _)| p + 1));
        let bounds = |at: usize| field.row_bounds(starts.binary_search(&at).ok()?);
        for &at in &d.rich.breaks {
            let Some(row) = bounds(at) else { continue };
            overlays.push(
                control(format!("page-at-{at}"), "取消此处分页")
                    .absolute()
                    .top(row.top() - origin.top())
                    .left(-px(45.))
                    .w(px(42.))
                    .h(row.size.height)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(rgb(p.accent))
                    .child("分页")
                    .hover(move |s| s.bg(rgb(p.tint)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.before_style();
                        this.manuscript.rich.breaks.retain(|&x| x != at);
                        this.paint_styles(cx);
                        this.checkpoint_styles(cx);
                    }))
                    .into_any_element(),
            );
        }
        for (index, t) in d.rich.tables.iter().enumerate() {
            let at = t.start;
            let Some(grid) = d.mirror.get(t.clone()) else {
                continue;
            };
            let Some(first) = bounds(at) else { continue };
            let selection = field.selected_range();
            if !selection.is_empty() && selection.start < t.end && selection.end > at {
                continue;
            }
            let rule = if p.dark { 0x75849b } else { 0x9aa6b8 };
            let mut view = control(
                format!("body-table-{index}"),
                format!("编辑第 {} 张表格", index + 1),
            )
            .absolute()
            .top(first.top() - origin.top())
            .left_0()
            .right_0()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(rgb(rule))
            .bg(rgb(if p.dark { 0x253043 } else { 0xffffff }))
            .text_size(px(size.min(21.)))
            .text_color(rgb(p.ink));
            let mut offset = at;
            for (i, row) in grid.split('\n').enumerate() {
                let Some(area) = bounds(offset) else { break };
                let mut cells = line()
                    .gap_0()
                    .w_full()
                    .flex_none()
                    .h(area.size.height)
                    .border_b_1()
                    .border_color(rgb(rule))
                    .when(i == 0, |b| b.border_t_1().border_color(rgb(rule)));
                for value in row.split('\t') {
                    let style = d.rich.style(offset);
                    let mut cell = div()
                        .min_w_0()
                        .flex_1()
                        .h_full()
                        .flex()
                        .items_center()
                        .px_2()
                        .border_r_1()
                        .border_color(rgb(rule));
                    if style & govdoc_core::rich::BOLD != 0 {
                        cell = cell.font_weight(FontWeight::BOLD)
                    }
                    if style & govdoc_core::rich::ITALIC != 0 {
                        cell = cell.italic()
                    }
                    if style & govdoc_core::rich::UNDERLINE != 0 {
                        cell = cell.underline()
                    }
                    if style & govdoc_core::rich::MARK != 0 {
                        cell = cell.bg(rgb(0xffe58b)).text_color(rgb(0x27200e))
                    }
                    cells = cells
                        .child(cell.child(div().min_w_0().truncate().child(value.to_string())));
                    offset += value.len() + 1;
                }
                view = view.child(cells);
            }
            overlays.push(
                view.hover(move |s| s.bg(rgb(p.tint)))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.manuscript.selection = at..at;
                        this.open_table(w, cx);
                    }))
                    .into_any_element(),
            );
        }
        overlays
    }
    pub(super) fn open_table(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.ready {
            return;
        }
        self.sync_rich(cx);
        let m = &self.manuscript;
        let current = m
            .rich
            .tables
            .iter()
            .find(|t| t.start <= m.selection.start && m.selection.start <= t.end);
        let target = current.unwrap_or(&m.selection).clone();
        if current.is_none()
            && m.rich
                .tables
                .iter()
                .any(|t| t.start < target.end && t.end > target.start)
        {
            self.style_status("选区跨越现有表格，请将光标放在要编辑的表格内", cx);
            return;
        }
        let Some(selected) = m.mirror.get(target.clone()) else {
            return;
        };
        let content = if selected.is_empty() {
            "\t\t\n\t\t\n\t\t"
        } else {
            selected
        };
        let rows = content.split('\n').collect::<Vec<_>>();
        let cols = rows
            .iter()
            .map(|s| s.split('\t').count())
            .max()
            .unwrap_or(1)
            .max(if current.is_some() { 1 } else { 2 });
        if rows.len() > 200 || cols > 16 {
            self.style_status("一次最多编辑 200 行、16 列，请缩小所选范围", cx);
            return;
        }
        let cells = rows
            .into_iter()
            .map(|row| {
                row.split('\t')
                    .chain(std::iter::repeat(""))
                    .take(cols)
                    .map(|s| cell(s, w, cx))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let first = cells[0][0].clone();
        self.manuscript.grid = Some(Grid {
            existing: current.is_some(),
            cells,
            target,
            scroll: ScrollHandle::new(),
        });
        first.update(cx, |s, cx| s.focus(w, cx));
        cx.notify();
    }
    fn resize_grid(&mut self, operation: &str, w: &mut Window, cx: &mut Context<Self>) {
        let Some(grid) = self.manuscript.grid.as_mut() else {
            return;
        };
        let n = grid.cells.len();
        let k = grid.cells[0].len();
        let empty = |e: &Entity<InputState>| e.read(cx).value().is_empty();
        match operation {
            "row" if n < 200 => grid.cells.push((0..k).map(|_| cell("", w, cx)).collect()),
            "col" if k < 16 => {
                for row in &mut grid.cells {
                    row.push(cell("", w, cx))
                }
            }
            "less-row" if n > 1 && grid.cells[n - 1].iter().all(empty) => {
                grid.cells.pop();
            }
            "less-col" if k > 1 && grid.cells.iter().all(|r| empty(&r[k - 1])) => {
                for row in &mut grid.cells {
                    row.pop();
                }
            }
            "less-row" | "less-col" => {
                self.style_status("仅可删除空白末行或末列，表格至少保留一行一列", cx)
            }
            _ => self.style_status("表格最多 200 行、16 列", cx),
        }
        cx.notify();
    }
    fn finish_grid(&mut self, action: &str, w: &mut Window, cx: &mut Context<Self>) {
        let Some(FormField::Multi(body)) = self.fields.get("content").cloned() else {
            return;
        };
        let Some(grid) = self.manuscript.grid.take() else {
            return;
        };
        if action == "cancel" {
            body.update(cx, |s, cx| s.focus(w, cx));
            cx.notify();
            return;
        }
        let target = grid.target.clone();
        let mut plain = grid
            .cells
            .iter()
            .map(|row| {
                row.iter()
                    .map(|v| v.read(cx).value().replace(['\r', '\n', '\t'], " "))
                    .collect::<Vec<_>>()
                    .join("\t")
            })
            .collect::<Vec<_>>()
            .join("\n");
        if plain.is_empty() {
            plain.push(' ')
        }
        self.before_style();
        if grid.existing {
            self.manuscript.rich.tables.retain(|t| t != &target)
        }
        let (text, range) = if grid.existing {
            let end = target.start + plain.len();
            (plain, target.start..end)
        } else {
            surround(&self.manuscript.mirror, target.clone(), &plain)
        };
        if self.manuscript.mirror.get(target.clone()) != Some(&text) {
            body.update(cx, |s, cx| {
                s.focus(w, cx);
                s.set_selected_range(target, cx);
                s.replace(text, w, cx);
            });
            self.sync_rich(cx);
        }
        let at = range.start;
        if action != "flatten" {
            let d = &mut self.manuscript.rich;
            d.breaks.retain(|&a| a <= range.start || a > range.end);
            d.tables.push(range);
            d.tables.sort_by_key(|r| r.start);
        }
        body.update(cx, |s, cx| {
            s.focus(w, cx);
            s.set_selected_range(at..at, cx);
        });
        self.remember_structural_edit();
        self.paint_styles(cx);
        self.checkpoint_styles(cx);
        self.style_status(
            if action == "flatten" {
                "已转换为制表符分隔的正文"
            } else {
                "表格已更新。点击正文中的表格可继续编辑。"
            },
            cx,
        );
    }
    pub(super) fn table_view(&self, width: f32, p: Palette, cx: &Context<Self>) -> Div {
        let grid = self.manuscript.grid.as_ref().unwrap();
        let (rows, cols) = (grid.cells.len(), grid.cells[0].len());
        let mut bar = line()
            .flex_none()
            .flex_wrap()
            .p_3()
            .border_b_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.paper))
            .child(heading(if grid.existing {
                "编辑表格"
            } else {
                "插入表格"
            }))
            .child(caption(p, format!("{rows} 行 × {cols} 列")));
        for (op, label) in [
            ("row", "加行"),
            ("col", "加列"),
            ("less-row", "删末行"),
            ("less-col", "删末列"),
        ] {
            bar = bar.child(
                chip(p, op, label, false)
                    .on_click(cx.listener(move |this, _, w, cx| this.resize_grid(op, w, cx))),
            );
        }
        bar = bar.child(div().flex_1());
        for (op, label) in [
            ("cancel", "取消"),
            ("flatten", "转为文本"),
            (
                "commit",
                if grid.existing {
                    "更新表格"
                } else {
                    "插入表格"
                },
            ),
        ] {
            if !grid.existing && op == "flatten" {
                continue;
            }
            bar = bar.child(
                button(format!("grid-{op}"), label.into(), op == "commit")
                    .on_click(cx.listener(move |this, _, w, cx| this.finish_grid(op, w, cx))),
            );
        }
        let size = ((width - 96.) / cols as f32).clamp(112., 330.);
        let sheet = |value: String| {
            div()
                .bg(rgb(p.tint))
                .text_center()
                .text_color(rgb(p.muted))
                .text_size(px(14.))
                .py_2()
                .child(value)
        };
        let mut content = stack()
            .gap_0()
            .flex_none()
            .w(px(size * cols as f32 + 44.))
            .bg(rgb(p.paper))
            .border_1()
            .border_color(rgb(p.line));
        content = content.child(
            line()
                .gap_0()
                .child(sheet("行".into()).w(px(42.)))
                .children(
                    (0..cols).map(|c| sheet(((b'A' + c as u8) as char).to_string()).w(px(size))),
                ),
        );
        for (i, row) in grid.cells.iter().enumerate() {
            let mut line = line()
                .gap_0()
                .border_t_1()
                .border_color(rgb(p.line))
                .child(sheet((i + 1).to_string()).w(px(42.)));
            for (j, field) in row.iter().enumerate() {
                line = line.child(
                    div()
                        .w(px(size))
                        .border_l_1()
                        .border_color(rgb(p.line))
                        .child(
                            Input::new(field)
                                .aria_label(format!("第{}行第{}列", i + 1, j + 1))
                                .appearance(false)
                                .bordered(false)
                                .w_full()
                                .h(px(40.)),
                        ),
                );
            }
            content = content.child(line);
        }
        stack()
            .flex_1()
            .min_h_0()
            .gap_0()
            .bg(rgb(p.canvas))
            .child(bar)
            .child(
                caption(
                    p,
                    "按 Tab 切换单元格。清空末行或末列后可删除，表格随正文保存。",
                )
                .p_3(),
            )
            .child(
                div()
                    .id("grid-sheet")
                    .flex_1()
                    .min_h_0()
                    .p_4()
                    .overflow_scroll()
                    .track_scroll(&grid.scroll)
                    .child(content),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn insertion_never_swallows_the_following_paragraph() {
        let (t, r) = surround("甲乙", 3..3, "A\tB\n1\t2");
        let result = format!("甲{t}乙");
        assert_eq!(result, "甲\nA\tB\n1\t2\n乙");
        assert_eq!(&result[r], "A\tB\n1\t2");
    }
}
