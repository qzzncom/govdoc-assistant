use super::*;
use gpui_kit::component::ActiveTheme;
use gpui_kit::{Div, FontWeight, Role, Stateful, rgba};

#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub dark: bool,
    pub canvas: u32,
    pub paper: u32,
    pub ink: u32,
    pub muted: u32,
    pub accent: u32,
    pub line: u32,
    pub tint: u32,
    pub hero: u32,
}
pub(super) fn palette(cx: &App) -> Palette {
    if cx.theme().is_dark() {
        Palette {
            dark: true,
            canvas: 0x141b28,
            paper: 0x202b3c,
            ink: 0xf0f4fc,
            muted: 0xb6c5da,
            accent: 0x91baff,
            line: 0x394960,
            tint: 0x2a3d59,
            hero: 0x253958,
        }
    } else {
        Palette {
            dark: false,
            canvas: 0xf3f6fb,
            paper: 0xffffff,
            ink: 0x182940,
            muted: 0x536780,
            accent: 0x215cc4,
            line: 0xdfe6f0,
            tint: 0xeaf1fc,
            hero: 0xe6f0ff,
        }
    }
}
pub(super) fn control(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    div()
        .id(id.into())
        .role(Role::Button)
        .aria_label(label)
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .focus_visible(|s| s.border_2().border_color(rgb(0x3575da)))
}
pub(super) fn heading(t: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(18.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(t.into())
}
pub(super) fn surface(p: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_4()
        .min_w_0()
        .p(px(22.))
        .rounded_xl()
        .border_1()
        .border_color(rgb(p.line))
        .bg(rgb(p.paper))
}
pub(super) fn button(key: String, label: String, primary: bool) -> Stateful<Div> {
    control(key, label.clone())
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .rounded_lg()
        .px(px(14.))
        .min_h(px(36.))
        .py(px(6.))
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .when(primary, |d| {
            d.bg(rgb(0x245dc1))
                .text_color(rgb(0xffffff))
                .hover(|s| s.bg(rgb(0x174aa6)))
        })
        .when(!primary, |d| {
            d.bg(rgba(0x7594bf16))
                .border_1()
                .border_color(rgba(0x6785b73d))
                .hover(|s| s.bg(rgba(0x719adb30)))
        })
        .child(label)
}
