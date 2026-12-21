use super::*;

const A4: f32 = 794.;
const LEFT: f32 = 28. / 210.;
const RIGHT: f32 = 26. / 210.;

fn ruler(p: Palette, paper: f32) -> Div {
    let start = paper * LEFT;
    let end = paper * (1. - RIGHT);
    let mut band = div()
        .relative()
        .mx_auto()
        .w(px(paper))
        .h(px(21.))
        .bg(rgb(if p.dark { 0x354256 } else { 0xd0d9e6 }))
        .border_1()
        .border_color(rgb(p.line))
        .child(
            div()
                .absolute()
                .left(px(start))
                .right(px(paper - end))
                .top_0()
                .bottom_0()
                .bg(rgb(p.paper)),
        );
    for step in 0..=78 {
        let pos = start + step as f32 * paper / 105.;
        if step % 5 == 0 && step != 0 {
            band = band.child(
                div()
                    .absolute()
                    .top(px(1.))
                    .left(px(pos - 9.))
                    .w(px(18.))
                    .text_center()
                    .text_size(px(11.))
                    .text_color(rgb(p.muted))
                    .line_height(px(16.))
                    .child((step / 5).to_string()),
            );
        } else {
            band = band.child(
                div()
                    .absolute()
                    .bottom_0()
                    .left(px(pos))
                    .w(px(1.))
                    .h(px(if step == 0 { 12. } else { 4. }))
                    .bg(rgb(if p.dark { 0x8592a4 } else { 0x8b98aa })),
            );
        }
    }
    for x in [start, end] {
        band = band.child(
            div()
                .absolute()
                .bottom_0()
                .left(px(x - 1.))
                .w(px(2.))
                .h(px(14.))
                .bg(rgb(p.accent)),
        );
    }
    band
}

impl Desktop {
    fn editor_paper(&self, width: f32, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let backdrop = if p.dark { 0x101723 } else { 0xe4e9f0 };
        let mut canvas = stack()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .h_full()
            .gap_0()
            .bg(rgb(backdrop));
        if let Some(preview) = &self.preview {
            let scroll = &self.manuscript.preview_scroll;
            return canvas
                .relative()
                .child(
                    div()
                        .id("docx-preview")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(scroll)
                        .py_5()
                        .text_color(rgb(0x191919))
                        .child(preview.render(width - 38., cx)),
                )
                .vertical_scrollbar(scroll);
        }
        let Some(FormField::Multi(input)) = self.fields.get("content") else {
            return canvas;
        };
        let zoom = 1. + self.office.zoom as f32 / 10.;
        let paper_width = (A4 * zoom).min(width - 32.);
        let scale = paper_width / A4;
        let font = self.choices.get("bodyFont").map_or("仿宋", String::as_str);
        let number = |key: &str, default: f32| {
            self.choices
                .get(key)
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(default)
        };
        let size = number("bodySize", 16.) * 4. / 3. * zoom;
        let line = (number("linePt", 28.) * 4. / 3. * zoom).max(size * 1.2);
        let top = paper_width * 0.116;
        let left = paper_width * LEFT;
        let right = paper_width * RIGHT;
        let mark = if p.dark { 0x5c6c80 } else { 0xb4bec8 };
        let color = if p.dark { 0xf0f2f6 } else { 0x171c24 };
        // Balance wrapped Chinese headings without inserting newlines into the document.
        let target = (29. * scale).max(22. * zoom);
        let available = paper_width - left - right - 4.;
        let columns = self
            .screen
            .title
            .chars()
            .map(|c| if c.is_ascii() { 0.56 } else { 1. })
            .sum::<f32>()
            .max(1.);
        let title_size = target.min(available / (columns + 0.75)).max(target * 0.91);
        let rows = ((columns + 0.5) * title_size / available).ceil().max(1.);
        let title_width = if rows > 1. {
            ((columns / rows).ceil() + 1.) * title_size
        } else {
            available
        };
        let title = div()
            .w(px(title_width.min(available)))
            .mx_auto()
            .text_center()
            .text_size(px(title_size))
            .line_height(px(title_size * 1.42))
            .font_family(typeface())
            .font_weight(FontWeight::SEMIBOLD)
            .child(self.screen.title.clone());
        let body = Textarea::new(input)
            .aria_label("正文")
            .appearance(false)
            .bordered(false)
            .disabled(!self.ready)
            .w_full()
            .p_0()
            .text_size(px(size))
            .line_height(px(line))
            .text_color(rgb(color))
            .font_family(crate::preview::display_family(font, cx));
        let sheet = stack()
            .relative()
            .mx_auto()
            .w(px(paper_width))
            .min_h(px(paper_width * 297. / 210.))
            .flex_none()
            .gap_0()
            .bg(rgb(if p.dark { 0x253043 } else { 0xffffff }))
            .text_color(rgb(color))
            .border_1()
            .border_color(rgb(if p.dark { 0x445368 } else { 0xc8d0db }))
            .shadow_md()
            .pl(px(left))
            .pr(px(right))
            .pt(px(top))
            .pb(px(top))
            .child(
                div()
                    .absolute()
                    .top(px(top - 17.))
                    .left(px(left - 17.))
                    .size(px(17.))
                    .border_b_1()
                    .border_r_1()
                    .border_color(rgb(mark)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(top - 17.))
                    .right(px(right - 17.))
                    .size(px(17.))
                    .border_b_1()
                    .border_l_1()
                    .border_color(rgb(mark)),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(top - 17.))
                    .left(px(left - 17.))
                    .size(px(17.))
                    .border_t_1()
                    .border_r_1()
                    .border_color(rgb(mark)),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(top - 17.))
                    .right(px(right - 17.))
                    .size(px(17.))
                    .border_t_1()
                    .border_l_1()
                    .border_color(rgb(mark)),
            )
            .when(
                !input
                    .read(cx)
                    .value()
                    .lines()
                    .next()
                    .is_some_and(|line| line.trim() == self.screen.title.trim()),
                |d| d.child(title),
            )
            .child(
                div()
                    .relative()
                    .mt(px(22. * scale))
                    .w_full()
                    .flex_none()
                    .child(body)
                    .children(self.block_overlays(input.read(cx), size, p, cx)),
            )
            .child(
                div()
                    .id("blank-paper")
                    .flex_1()
                    .min_h(px(32.))
                    .cursor_text()
                    .on_click(cx.listener(|this, _, w, cx| {
                        if let Some(FormField::Multi(input)) = this.fields.get("content") {
                            input.update(cx, |f, cx| {
                                let pos = f.value().len();
                                f.focus(w, cx);
                                f.set_selected_range(pos..pos, cx);
                            });
                        }
                    })),
            );
        let scroll = &self.manuscript.paper;
        canvas = canvas.child(
            div()
                .flex_none()
                .pt(px(7.))
                .pb(px(6.))
                .child(ruler(p, paper_width)),
        );
        canvas.child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .id("manuscript-viewport")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(scroll)
                        .pb(px(28.))
                        .pt(px(7.))
                        .child(sheet),
                )
                .vertical_scrollbar(scroll),
        )
    }

    fn manuscript_footer(&self, width: f32, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let content = self
            .fields
            .get("content")
            .map(|s| s.value(cx))
            .unwrap_or_default();
        let selection = self.manuscript.selection.clone();
        let n = content.chars().filter(|c| !c.is_whitespace()).count();
        let chosen = content
            .get(selection)
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_whitespace())
            .count();
        let length = if chosen > 0 && self.preview.is_none() {
            format!("选中 {chosen} 字 / 共 {n} 字")
        } else {
            format!("{n} 字")
        };
        let kind = string(&self.screen.desk, "docType");
        let kind = if kind.is_empty() || kind == "auto" {
            "文稿"
        } else {
            kind
        };
        let mut footer = line()
            .flex_none()
            .h(px(36.))
            .border_t_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.paper))
            .px_4()
            .child(caption(p, format!("A4  ·  {kind}")))
            .child(divider(p))
            .child(caption(p, length));
        if width >= 720. {
            footer = footer.child(divider(p)).child(caption(
                p,
                format!(
                    "{} 段",
                    content.lines().filter(|s| !s.trim().is_empty()).count()
                ),
            ));
        }
        footer = footer.child(div().flex_1());
        if self.preview.is_some() {
            return footer.child(caption(p, "打印版式 · 估算分页"));
        }
        if width >= 770. {
            footer = footer
                .child(caption(
                    p,
                    if self.format_changed() {
                        "排版尚未保存"
                    } else {
                        "连续编辑"
                    },
                ))
                .child(divider(p));
        }
        footer.child(self.zoom_bar(p, cx))
    }

    pub(in crate::shell) fn editor_view(
        &self,
        width: f32,
        _height: f32,
        cx: &Context<Self>,
    ) -> Div {
        let p = palette(cx);
        let narrow = width < 880.;
        let side = if narrow {
            self.narrow_inspector
        } else {
            self.inspector_visible.unwrap_or(false)
        };
        let inspector = if narrow {
            width
        } else {
            (width * 0.29).clamp(318., 366.)
        };
        let mut view = stack()
            .flex_1()
            .min_h_0()
            .gap_0()
            .w_full()
            .child(self.editor_tools(width, side, narrow, cx));
        if self.preview.is_none() && !(narrow && side) {
            if self.manuscript.grid.is_some() {
                return stack()
                    .flex_1()
                    .min_h_0()
                    .child(self.table_view(width, p, cx));
            }
            view = view.child(self.rich_bar(width, narrow, side, p, cx));
        }
        if self.manuscript.find_open && self.preview.is_none() && !(narrow && side) {
            view = view.child(self.find_toolbar(width, p, cx));
        }
        if self.screen.desk["recovery"] == true {
            view = view.child(
                line()
                    .flex_none()
                    .bg(rgb(p.tint))
                    .px_3()
                    .py_1()
                    .child(icon("history", 17.))
                    .child(caption(p, "已加载本机临时稿，可保存为新版本。").flex_1())
                    .child(self.named("放弃临时改动", cx)),
            );
        }
        let mut split = div().flex().flex_1().min_h_0().min_w_0().w_full();
        if !narrow || !side {
            split = split.child(self.editor_paper(width - if side { inspector } else { 0. }, cx));
        }
        if side {
            split = split.child(
                div()
                    .flex_none()
                    .w(px(inspector))
                    .h_full()
                    .child(self.editor_side(cx)),
            );
        }
        view.child(split).child(self.manuscript_footer(width, cx))
    }
}
