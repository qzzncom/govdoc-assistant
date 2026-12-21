use super::*;
use std::ops::Range;

fn heading_level(text: &str) -> Option<usize> {
    let cjk = |c: char| "一二三四五六七八九十百零〇".contains(c);
    let number = |v: &str| {
        !v.is_empty() && v.chars().count() <= 6 && v.chars().all(|c| cjk(c) || c.is_ascii_digit())
    };
    if let Some(v) = text.strip_prefix('第') {
        if let Some((n, _)) = v.split_once(['章', '节', '条', '部'])
            && number(n)
        {
            return Some(0);
        }
    }
    if let Some((n, title)) = text.split_once('、')
        && number(n)
        && !title.trim().is_empty()
    {
        return Some(if n.chars().all(cjk) { 0 } else { 2 });
    }
    if let Some(v) = text.strip_prefix(['（', '('])
        && let Some((n, title)) = v.split_once(['）', ')'])
        && number(n)
        && !title.trim().is_empty()
    {
        return Some(if n.chars().all(cjk) { 1 } else { 3 });
    }
    if let Some((n, title)) = text.split_once(['.', '．'])
        && n.len() <= 3
        && number(n)
        && !title.trim().is_empty()
        && !title.starts_with(|c: char| c.is_ascii_digit())
    {
        return Some(2);
    }
    None
}

// Keep byte offsets from the original buffer, including CRLF and paragraph indent.
fn headings(text: &str) -> impl Iterator<Item = (usize, &str, Range<usize>)> {
    let mut pos = 0;
    text.split_inclusive('\n').filter_map(move |line| {
        let start = pos + line.len() - line.trim_start().len();
        pos += line.len();
        let title = line.trim();
        let level = heading_level(title)?;
        let label = title.split(['。', '；']).next().unwrap_or(title);
        Some((level, label, start..start + label.len()))
    })
}

impl Desktop {
    pub(super) fn outline_view(&self, p: Palette, cx: &Context<Self>) -> Div {
        let mut list = stack().gap_1();
        let Some(FormField::Multi(body)) = self.fields.get("content") else {
            return list;
        };
        let value = body.read(cx).value();
        let cursor = body.read(cx).cursor();
        let entries = headings(&value).collect::<Vec<_>>();
        if entries.is_empty() {
            return empty(
                p,
                "list",
                "暂无可跳转的标题",
                "使用“一、”“（一）”或“第一章”等编号起行，目录会随正文更新。",
            );
        }
        let active = entries
            .partition_point(|(_, _, r)| r.start <= cursor)
            .checked_sub(1);
        for (i, (level, label, range)) in entries.into_iter().enumerate() {
            let current = Some(i) == active;
            list = list.child(
                control(format!("outline-{i}"), format!("定位到{label}"))
                    .flex()
                    .items_center()
                    .min_h(px(34.))
                    .rounded_md()
                    .px_2()
                    .pl(px(8. + level as f32 * 14.))
                    .text_size(px(14.))
                    .text_color(rgb(if current { p.accent } else { p.ink }))
                    .when(current, |d| {
                        d.bg(rgb(p.tint)).font_weight(FontWeight::SEMIBOLD)
                    })
                    .hover(move |d| d.bg(rgb(p.tint)))
                    .child(div().min_w_0().truncate().child(label.to_owned()))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        if !this.ready {
                            return;
                        }
                        if let Some(FormField::Multi(input)) = this.fields.get("content") {
                            this.preview = None;
                            this.narrow_inspector = false;
                            input.update(cx, |s, cx| {
                                s.focus(w, cx);
                                s.set_selected_range(range.start..range.start, cx);
                            });
                            this.reveal_caret(w, cx);
                            cx.notify();
                        }
                    })),
            );
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn outline_preserves_unicode_offsets_and_distinguishes_amounts() {
        let body = "开头🙂\r\n　　一、情况说明\r\n（一）主要成效。补充说明\n1. 防汛\n1.25万元\n2026.12.01\n第二章  工作安排\n（1）处置";
        let mut levels = vec![];
        for (level, name, range) in headings(body) {
            assert_eq!(&body[range], name);
            levels.push(level);
        }
        assert_eq!(levels, vec![0, 1, 2, 0, 3]);
    }
}
