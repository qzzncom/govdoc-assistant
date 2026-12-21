use super::layout::icon;
use super::*;
use gpui_kit::StyledImage;
use gpui_kit::{Div, FontWeight, rgba};

fn handle(label: &str, glyph: &str, p: Palette) -> Div {
    div()
        .flex()
        .gap_2()
        .items_center()
        .flex_1()
        .child(div().text_color(rgb(p.accent)).child(icon(glyph, 19.)))
        .child(heading(label.to_owned()))
}
fn glyph_tile(key: &str, fg: u32, tint: u32, p: Palette) -> Div {
    let (fg, tint) = if p.dark {
        match key {
            "knowledge" => (0x6edfd0, 0x1c4148),
            "meetings" => (0xc1adff, 0x3b3559),
            "learning" => (0xffcd83, 0x463b32),
            _ => (0x91baff, 0x2a3d59),
        }
    } else {
        (fg, tint)
    };
    div()
        .flex_none()
        .size(px(46.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_xl()
        .bg(rgb(tint))
        .text_color(rgb(fg))
        .child(icon(key, 23.))
}
fn page_miniature(index: usize) -> Div {
    let color = match index {
        0 | 2 | 3 => 0xbd4546,
        1 | 4 => 0x385f99,
        _ => 0x127566,
    };
    let mut page = div()
        .flex_none()
        .w(px(42.))
        .h(px(54.))
        .flex()
        .flex_col()
        .px(px(6.))
        .pt(px(7.))
        .bg(rgb(0xffffff))
        .rounded(px(3.))
        .border_1()
        .border_color(rgb(0xd9e2ef))
        .shadow_sm()
        .child(
            div()
                .w(px(if index == 3 { 15. } else { 23. }))
                .mx_auto()
                .h(px(3.))
                .bg(rgb(color)),
        )
        .child(div().h(px(1.)).mt(px(3.)).bg(rgb(color)))
        .child(
            div()
                .h(px(2.))
                .mt(px(4.))
                .w(px(16.))
                .mx_auto()
                .bg(rgb(0x879bb6)),
        );
    for width in [26., 26., 19., 26., 14.] {
        page = page.child(div().mt(px(3.)).h(px(1.)).w(px(width)).bg(rgb(0xbecde0)));
    }
    page.child(
        div()
            .mt(px(3.))
            .h(px(1.))
            .w(px(10.))
            .ml_auto()
            .bg(rgb(0xb0bfd0)),
    )
}
impl Desktop {
    fn composer_view(&self, available: f32, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let recording = self.recording.is_some();
        let show_art = available >= 795.;
        let Some(FormField::Multi(field)) = self.fields.get("message") else {
            return div();
        };
        let submit = self.screen.blocks.iter().find(|b| b.primary);
        let mut banner = div()
            .relative()
            .overflow_hidden()
            .rounded(px(16.))
            .bg(rgb(p.hero))
            .border_1()
            .border_color(rgb(if p.dark { p.line } else { 0xd3e3f8 }))
            .p(px(24.));
        if show_art {
            let art_w = (available * 0.54).clamp(610., 695.);
            banner = banner.child(
                div()
                    .absolute()
                    .right_0()
                    .bottom_0()
                    .w(px(art_w))
                    .top_0()
                    .when(p.dark, |d| d.opacity(0.79))
                    .child(
                        img(self.landscape.clone())
                            .size_full()
                            .object_fit(gpui_kit::ObjectFit::Cover)
                            .rounded(px(15.)),
                    ),
            )
        }
        let composer = div()
            .flex()
            .flex_col()
            .gap_2()
            .rounded_xl()
            .bg(rgb(p.paper))
            .border_1()
            .border_color(rgb(p.line))
            .shadow_sm()
            .p(px(12.))
            .child(
                Textarea::new(field)
                    .aria_label("交办要求")
                    .appearance(false)
                    .disabled(!self.ready)
                    .h(px(61.))
                    .text_size(px(16.)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        control(
                            "voice-brief",
                            if recording {
                                "结束录音并转写"
                            } else {
                                "语音输入"
                            },
                        )
                        .rounded_lg()
                        .flex()
                        .gap_2()
                        .items_center()
                        .h(px(34.))
                        .px_2()
                        .text_size(px(14.))
                        .text_color(rgb(if recording {
                            if p.dark { 0xffa399 } else { 0xb12d2d }
                        } else {
                            p.muted
                        }))
                        .hover(move |s| s.bg(rgb(p.tint)))
                        .child(icon("mic", 17.))
                        .child(if recording {
                            "结束录音并转写"
                        } else {
                            "语音输入"
                        })
                        .on_click(cx.listener(|this, _, w, cx| this.record(w, cx))),
                    )
                    .child(div().flex_1())
                    .when_some(submit, |d, b| d.child(self.block(b, cx))),
            );
        banner.child(
            div()
                .relative()
                .flex()
                .flex_col()
                .gap(px(15.))
                .when(show_art, |d| d.w(px((available * 0.605).min(850.))))
                .child(
                    div()
                        .flex()
                        .gap_3()
                        .items_center()
                        .child(div().text_color(rgb(p.accent)).child(icon("spark", 24.)))
                        .child(
                            div()
                                .text_size(px(23.))
                                .font_weight(FontWeight::BOLD)
                                .child("智能交办"),
                        )
                        .child(div().w(px(1.)).h(px(15.)).bg(rgba(0x718bb667)))
                        .child(
                            div()
                                .text_size(px(14.))
                                .text_color(rgb(if p.dark { p.muted } else { 0x405b80 }))
                                .child("匹配本地资料，整理写作要求"),
                        ),
                )
                .child(composer),
        )
    }
    fn shortcuts(&self, available: f32, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let items = self
            .screen
            .blocks
            .iter()
            .filter(|b| b.presentation == "shortcut")
            .collect::<Vec<_>>();
        let mut cards = div().flex().flex_col().gap_3();
        let cols = if available >= 950. { 4 } else { 2 };
        for group in items.chunks(cols) {
            let mut row = div().flex().gap(px(14.));
            for item in group {
                let id = item.icon.clone();
                let (fg, bg) = match id.as_str() {
                    "knowledge" => (0x0b807d, 0xe0f6f1),
                    "meetings" => (0x7551c5, 0xefeaff),
                    "learning" => (0xb06a12, 0xfff2dc),
                    _ => (0x2768d2, 0xe6f0ff),
                };
                row = row.child(
                    control(item.key.clone(), item.label.clone())
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_3()
                        .p(px(if available < 1080. { 13. } else { 18. }))
                        .bg(rgb(p.paper))
                        .rounded_xl()
                        .border_1()
                        .border_color(rgb(p.line))
                        .hover(move |s| s.border_color(rgb(p.accent)).shadow_sm())
                        .child(glyph_tile(&id, fg, bg, p))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .text_size(px(16.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(item.label.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(rgb(p.muted))
                                        .child(item.detail.clone()),
                                ),
                        )
                        .when(available > 1060. || cols == 2, |d| {
                            d.child(div().text_color(rgb(p.muted)).child(icon("next", 15.)))
                        })
                        .on_click(cx.listener(move |this, _, w, cx| this.navigate(&id, w, cx))),
                );
            }
            cards = cards.child(row)
        }
        cards
    }
    pub(super) fn kinds(&self, p: Palette, columns: usize, cx: &Context<Self>) -> Div {
        let items = self
            .screen
            .blocks
            .iter()
            .filter(|b| b.presentation == "doc-kind")
            .collect::<Vec<_>>();
        let mut kinds = surface(p).child(
            div()
                .flex()
                .items_center()
                .child(handle("常用文种", "types", p))
                .child(
                    control("more-kinds", "全部文种")
                        .h(px(28.))
                        .flex()
                        .gap_1()
                        .items_center()
                        .text_size(px(13.))
                        .text_color(rgb(p.accent))
                        .child("全部文种")
                        .child(icon("next", 14.))
                        .hover(|s| s.underline())
                        .on_click(cx.listener(|this, _, w, cx| this.navigate("new", w, cx))),
                ),
        );
        for (n, group) in items.chunks(columns).enumerate() {
            let mut row = div().flex().gap_3();
            for (i, b) in group.iter().enumerate() {
                let key = b.key.clone();
                row = row.child(
                    control(key.clone(), format!("新建{}", b.label))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .min_w_0()
                        .flex_1()
                        .min_h(px(104.))
                        .rounded_lg()
                        .bg(rgb(p.canvas))
                        .hover(move |s| s.bg(rgb(p.tint)).text_color(rgb(p.accent)))
                        .child(page_miniature(n * columns + i))
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(b.label.clone()),
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            if this.ready && this.recording.is_none() {
                                let values = this.values(w, cx);
                                this.request(
                                    json!({"screen":this.screen.id,"action":key,"values":values}),
                                    cx,
                                );
                                cx.notify();
                            }
                        })),
                );
            }
            kinds = kinds.child(row);
        }
        kinds
    }
    fn recent(&self, p: Palette, cx: &Context<Self>) -> Div {
        let mut items = surface(p).flex_1().gap_2().child(
            div()
                .flex()
                .items_center()
                .mb_1()
                .child(handle("最近文稿", "recent", p))
                .child(
                    control("all-docs", "查看全部文稿")
                        .h(px(28.))
                        .flex()
                        .gap_1()
                        .items_center()
                        .text_size(px(13.))
                        .text_color(rgb(p.accent))
                        .child("查看全部")
                        .child(icon("next", 14.))
                        .hover(|s| s.underline())
                        .on_click(cx.listener(|this, _, w, cx| this.navigate("workspace", w, cx))),
                ),
        );
        let mut none = true;
        for b in self
            .screen
            .blocks
            .iter()
            .filter(|b| b.presentation == "list")
        {
            items = items.child(self.block(b, cx));
            none = false;
        }
        if none {
            items = items.child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .min_h(px(213.))
                    .child(
                        div()
                            .relative()
                            .w(px(98.))
                            .h(px(76.))
                            .child(
                                div()
                                    .absolute()
                                    .bottom(px(5.))
                                    .left(px(1.))
                                    .w(px(96.))
                                    .h(px(24.))
                                    .rounded_full()
                                    .bg(rgb(p.tint)),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top(px(10.))
                                    .left(px(13.))
                                    .w(px(70.))
                                    .h(px(49.))
                                    .rounded_lg()
                                    .bg(rgb(0x96baf3)),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left(px(26.))
                                    .child(page_miniature(1)),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top(px(29.))
                                    .left(px(10.))
                                    .w(px(76.))
                                    .h(px(35.))
                                    .rounded(px(6.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(gpui_kit::linear_gradient(
                                        155.,
                                        gpui_kit::linear_color_stop(rgb(0x88b7fa), 0.),
                                        gpui_kit::linear_color_stop(rgb(0x487dd3), 1.),
                                    ))
                                    .child(
                                        div()
                                            .w(px(24.))
                                            .h(px(3.))
                                            .rounded_full()
                                            .bg(rgba(0xffffffbd)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("还没有文稿"),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .text_color(rgb(p.muted))
                            .child("从常用文种开始，或直接交办写作任务。"),
                    )
                    .child(
                        control("first-draft", "新建第一份文稿")
                            .flex()
                            .gap_1()
                            .items_center()
                            .h(px(34.))
                            .text_color(rgb(p.accent))
                            .text_size(px(14.))
                            .hover(|s| s.underline())
                            .child(icon("plus", 15.))
                            .child("新建第一份文稿")
                            .on_click(cx.listener(|this, _, w, cx| this.navigate("new", w, cx))),
                    ),
            );
        }
        items
    }
    pub(super) fn dashboard(&self, available: f32, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let width = available.min(1440.);
        let mut body = div()
            .w_full()
            .max_w(px(width))
            .mx_auto()
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(self.composer_view(width, cx));
        if self.screen.page == "home" {
            let horizontal = width >= 850.;
            let columns = if horizontal || width < 680. { 3 } else { 6 };
            body = body.child(self.shortcuts(width, cx)).child(
                div()
                    .flex()
                    .gap(px(20.))
                    .when(!horizontal, |d| d.flex_col())
                    .child(self.recent(p, cx))
                    .child(
                        div()
                            .flex_none()
                            .when(horizontal, |d| d.w(px((width * 0.36).clamp(345., 482.))))
                            .child(self.kinds(p, columns, cx)),
                    ),
            );
        } else {
            let mut examples = surface(p).child(handle("交办示例", "tips", p));
            for (i,(name,example)) in [
                ("起草通知","请根据上周的防汛检查台账，向各乡镇发一份整改通知，按问题分类列出整改要求，明确反馈时间。"),
                ("撰写请示","请就更新会议室设备向上级部门起草请示，说明现有问题、采购理由和经费来源，缺少的数据留待核实。"),
                ("整理纪要","根据专题会记录整理会议纪要，按议题归纳会议意见、责任单位和完成时限。")
            ].into_iter().enumerate(){
                examples=examples.child(control(format!("example-{i}"),format!("填入示例 {name}")).flex().items_center().gap_3().px_3().py_3().rounded_lg().bg(rgb(p.canvas)).hover(move|s|s.bg(rgb(p.tint)))
                    .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(name))
                    .child(div().flex_1().text_size(px(14.)).text_color(rgb(p.muted)).child(example))
                    .child(icon("upRight",16.)).on_click(cx.listener(move|this,_,w,cx|{
                        if this.ready && let Some(f)=this.fields.get("message"){
                            let prev=f.value(cx);
                            f.set_value(format!("{}{example}",if prev.is_empty(){String::new()}else{format!("{prev}\n")}),w,cx);f.focus(w,cx);
                        }
                    })));
            }
            body = body
                .child(examples)
                .child(self.kinds(p, if width < 700. { 3 } else { 6 }, cx));
        }
        body
    }
}
