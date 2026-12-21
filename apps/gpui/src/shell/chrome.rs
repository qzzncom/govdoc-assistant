use super::layout::{icon, sidebar_width};
use super::*;
use gpui_kit::{Div, FontWeight, rgba};

const WEBSITE: &str = "https://qzzn.com/gw";

impl Desktop {
    pub(super) fn toolbar(&self, compact: bool, available: f32, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let page = &self.screen.page;
        if self.screen.desk["kind"] == "editor" {
            return self.manuscript_header(compact, available, cx);
        }
        let title = match page.as_str() {
            "home" => "工作台".to_string(),
            "new" => "新建公文".to_string(),
            "trash" => "回收站".to_string(),
            _ => self
                .titles
                .get(page)
                .map(|v| v[0].clone())
                .unwrap_or_default(),
        };
        let width = if available < 620. {
            140.
        } else if available < 780. {
            195.
        } else if available < 1100. {
            250.
        } else {
            310.
        };
        div()
            .flex_none()
            .h(px(64.))
            .px_5()
            .gap_3()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.paper))
            .child(
                control(
                    "toggle-navigation",
                    if compact {
                        "展开侧栏"
                    } else {
                        "收起侧栏"
                    },
                )
                .size(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_md()
                .text_color(rgb(p.muted))
                .hover(move |s| s.bg(rgb(p.tint)))
                .child(icon(if compact { "expand" } else { "collapse" }, 18.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.compact = Some(!compact);
                    cx.notify();
                })),
            )
            .child(
                div()
                    .id("window-title")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .gap_2()
                    .items_center()
                    .when(cfg!(target_os = "macos"), |d| {
                        d.on_mouse_down(
                            gpui_kit::MouseButton::Left,
                            cx.listener(|this, e: &gpui_kit::MouseDownEvent, w, _| {
                                this.dragging_title = e.click_count == 1;
                                if e.click_count == 2 {
                                    w.titlebar_double_click();
                                }
                            }),
                        )
                        .on_mouse_up(
                            gpui_kit::MouseButton::Left,
                            cx.listener(|this, _, _, _| this.dragging_title = false),
                        )
                        .on_mouse_move(cx.listener(
                            |this, e: &gpui_kit::MouseMoveEvent, w, _| {
                                if this.dragging_title
                                    && e.pressed_button == Some(gpui_kit::MouseButton::Left)
                                {
                                    this.dragging_title = false;
                                    w.start_window_move();
                                }
                            },
                        ))
                    })
                    .when(page != "home" && available >= 830., |d| {
                        d.child(
                            control("crumb-home", "工作台")
                                .flex()
                                .items_center()
                                .h(px(32.))
                                .text_size(px(14.))
                                .text_color(rgb(p.muted))
                                .hover(move |s| s.text_color(rgb(p.accent)))
                                .on_click(
                                    cx.listener(|this, _, w, cx| this.navigate("home", w, cx)),
                                )
                                .child("工作台"),
                        )
                        .child(div().text_color(rgb(p.muted)).child(icon("next", 14.)))
                    })
                    .child(
                        div()
                            .text_size(px(19.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(title),
                    ),
            )
            .when(!matches!(page.as_str(), "knowledge" | "trash"), |bar| {
                bar.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .w(px(width))
                        .px_2()
                        .h(px(36.))
                        .rounded_lg()
                        .border_1()
                        .border_color(rgb(p.line))
                        .bg(rgb(p.canvas))
                        .text_color(rgb(p.muted))
                        .child(
                            control("global-submit", "搜索本地资料")
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(28.))
                                .rounded_md()
                                .hover(move |s| s.bg(rgb(p.tint)))
                                .child(icon("search", 16.))
                                .on_click(cx.listener(|this, _, w, cx| this.search_library(w, cx))),
                        )
                        .child(
                            Input::new(&self.search)
                                .aria_label("搜索本地资料")
                                .appearance(false)
                                .flex_1()
                                .min_w_0()
                                .text_size(px(14.))
                                .text_color(rgb(p.ink)),
                        )
                        .when(available >= 780., |d| {
                            d.child(
                                div()
                                    .text_size(px(12.))
                                    .px_1()
                                    .rounded_md()
                                    .border_1()
                                    .border_color(rgb(p.line))
                                    .bg(rgb(p.paper))
                                    .child(if cfg!(target_os = "macos") {
                                        "⌘ K"
                                    } else {
                                        "Ctrl K"
                                    }),
                            )
                        }),
                )
            })
            .child(self.appearance_picker(false, cx))
            .when(page != "new", |d| {
                d.child(
                    control("new-document", "新建公文")
                        .h(px(36.))
                        .px_3()
                        .flex()
                        .gap_1()
                        .items_center()
                        .rounded_lg()
                        .bg(rgb(0x245dc1))
                        .text_color(rgb(0xffffff))
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .hover(|s| s.bg(rgb(0x164ea9)))
                        .child(icon("plus", 17.))
                        .when(available >= 580., |b| b.child("新建公文"))
                        .when(available < 580., |b| {
                            b.tooltip(|w, cx| {
                                gpui_kit::component::tooltip::Tooltip::new("新建公文").build(w, cx)
                            })
                        })
                        .on_click(cx.listener(|this, _, w, cx| this.navigate("new", w, cx))),
                )
            })
    }

    pub(super) fn sidebar_view(
        &self,
        compact: bool,
        window_height: f32,
        cx: &Context<Self>,
    ) -> Div {
        let titlebar_height = if cfg!(target_os = "macos") { 32. } else { 0. };
        let brand_padding = if window_height >= 640. {
            16.
        } else if compact {
            8.
        } else {
            2.
        };
        let native = matches!(self.backend, crate::runtime::Backend::Native(..));
        let trash_height = if native { 55. } else { 0. };
        let footer_height = if compact {
            0.
        } else if self.version.is_empty() {
            51.
        } else {
            71.
        };
        let available = window_height
            - titlebar_height
            - (38. + 2. * brand_padding)
            - trash_height
            - footer_height
            - 2.;
        let sections = self.sections.len() as f32;
        let breaks = self.sections.len().saturating_sub(1) as f32;
        let rows = self
            .sections
            .iter()
            .map(|s| s.items.len())
            .sum::<usize>()
            .max(1) as f32;
        let full_row = if compact { 36. } else { 38. };
        let full_headers = if compact {
            breaks * 17.
        } else {
            33. + breaks * 43.
        };
        let roomy = available >= rows * (full_row + 3.) + full_headers;
        let min_row = 28.;
        let group_height = 18.;
        let divider_margin = if roomy { 8. } else { 3. };
        let show_dividers =
            compact && available >= rows * min_row + breaks * (2. * divider_margin + 1.);
        let show_groups = !compact && (roomy || available >= rows * min_row + sections * 24.);
        let headers = if roomy {
            full_headers
        } else if show_groups {
            sections * 24.
        } else if show_dividers {
            breaks * (2. * divider_margin + 1.)
        } else {
            0.
        };
        let row_space = (available - headers) / rows;
        let row_gap = if roomy {
            3.
        } else {
            (row_space - min_row).floor().clamp(0., 2.)
        };
        let row_height = (row_space - row_gap).floor().clamp(min_row, full_row);
        let mut nav = div()
            .id("navigation")
            .track_scroll(&self.nav_scroll)
            .min_h_0()
            .flex_1()
            .overflow_y_scroll()
            .px(px(12.));
        for (n, section) in self.sections.iter().enumerate() {
            if show_groups {
                let group = match n {
                    0 => "写作",
                    1 => "资料与审阅",
                    2 => "管理",
                    _ => &section.group,
                };
                nav = nav.child(
                    div()
                        .mt(px(if !roomy {
                            4.
                        } else if n == 0 {
                            8.
                        } else {
                            18.
                        }))
                        .mb(px(if roomy { 7. } else { 2. }))
                        .h(px(group_height))
                        .px_3()
                        .flex()
                        .items_center()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(0x9bb0cf))
                        .child(group.to_string()),
                );
            } else if show_dividers && n > 0 {
                nav = nav.child(
                    div()
                        .mt(px(divider_margin))
                        .mb(px(divider_margin))
                        .h(px(1.))
                        .bg(rgba(0xffffff22)),
                );
            }
            for item in &section.items {
                let id = item.id.clone();
                let selected = self.screen.page == id;
                let label = match id.as_str() {
                    "home" => "工作台",
                    "new" => "新建公文",
                    "capabilities" => "文件工具",
                    _ => &item.label,
                }
                .to_string();
                let tooltip = label.clone();
                nav = nav.child(
                    control(format!("nav-{id}"), label.clone())
                        .aria_selected(selected)
                        .flex()
                        .items_center()
                        .gap_3()
                        .h(px(row_height))
                        .mb(px(row_gap))
                        .rounded_lg()
                        .text_size(px(15.))
                        .text_color(rgb(0xd6e2f6))
                        .when(!selected, |d| {
                            d.hover(|s| s.bg(rgba(0xffffff13)).text_color(rgb(0xffffff)))
                        })
                        .when(selected, |d| {
                            d.bg(rgb(0x235dbd))
                                .text_color(rgb(0xffffff))
                                .font_weight(FontWeight::SEMIBOLD)
                        })
                        .when(compact, |d| {
                            d.justify_center().tooltip(move |w, cx| {
                                gpui_kit::component::tooltip::Tooltip::new(tooltip.clone())
                                    .build(w, cx)
                            })
                        })
                        .when(!compact, |d| d.px_3())
                        .child(icon(&id, 18.))
                        .when(!compact, |d| d.child(label))
                        .on_click(cx.listener(move |this, _, w, cx| this.navigate(&id, w, cx))),
                );
            }
        }
        div()
            .flex_none()
            .w(px(sidebar_width(compact)))
            .h_full()
            .flex()
            .flex_col()
            .pt(px(titlebar_height))
            .bg(gpui_kit::linear_gradient(
                173.,
                gpui_kit::linear_color_stop(rgb(0x162e53), 0.),
                gpui_kit::linear_color_stop(rgb(0x0f1e38), 1.),
            ))
            .child(
                div()
                    .flex_none()
                    .px_4()
                    .py(px(brand_padding))
                    .flex()
                    .gap_3()
                    .items_center()
                    .when(compact, |d| d.justify_center())
                    .child(
                        img(self.logo.clone())
                            .size(px(38.))
                            .flex_none()
                            .rounded_lg(),
                    )
                    .when(!compact, |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(1.))
                                .child(
                                    div()
                                        .text_size(px(18.))
                                        .line_height(px(21.))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xffffff))
                                        .child("公文助手"),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .line_height(px(15.))
                                        .text_color(rgb(0xb5c9e6))
                                        .child("求知指南   QZZN"),
                                ),
                        )
                    }),
            )
            .child(
                div()
                    .relative()
                    .min_h_0()
                    .overflow_hidden()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .child(nav)
                    .vertical_scrollbar(&self.nav_scroll),
            )
            .when(native, |sidebar| {
                sidebar.child(self.trash_shortcut(compact, cx))
            })
            .when(!compact, |sidebar| {
                sidebar.child(
                    control("app-website", "打开求知指南公文助手官网")
                        .role(gpui_kit::Role::Link)
                        .flex_none()
                        .mx_3()
                        .border_t_1()
                        .border_color(rgba(0xffffff20))
                        .py_4()
                        .px_3()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .hover(|s| s.bg(rgba(0xffffff13)))
                        .tooltip(|w, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(format!(
                                "访问官网  {WEBSITE}"
                            ))
                            .build(w, cx)
                        })
                        .on_click(|_, _, cx| cx.open_url(WEBSITE))
                        .child(
                            div()
                                .text_size(px(14.))
                                .line_height(px(18.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(0xe0ebfc))
                                .child("求知指南公文助手"),
                        )
                        .when(!self.version.is_empty(), |footer| {
                            footer.child(
                                div()
                                    .text_size(px(12.))
                                    .line_height(px(16.))
                                    .text_color(rgb(0xaac0df))
                                    .child(format!("v{}", self.version)),
                            )
                        }),
                )
            })
    }
}

impl Desktop {
    pub(super) fn set_appearance(&mut self, mode: &str, w: &mut Window, cx: &mut Context<Self>) {
        if self.confirming {
            return;
        }
        if let Err(error) = crate::appearance::select(mode, w, cx) {
            self.error = true;
            self.status = error;
        }
        cx.notify();
    }
    pub(in crate::shell) fn appearance_picker(&self, labeled: bool, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let current = crate::appearance::current(cx);
        let mut group = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.))
            .p(px(3.))
            .border_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.canvas))
            .rounded_lg();
        for (mode, label) in [("system", "跟随系统"), ("light", "浅色"), ("dark", "深色")] {
            let selected = mode == current;
            let hint = if mode == "system" && !selected {
                "跟随系统外观".to_owned()
            } else if mode == "system" {
                format!("跟随系统（当前为{}）", if p.dark { "深色" } else { "浅色" })
            } else {
                format!("{label}模式")
            };
            group = group.child(
                control(
                    format!(
                        "{}-appearance-{mode}",
                        if labeled { "settings" } else { "toolbar" }
                    ),
                    hint.clone(),
                )
                .aria_selected(selected)
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .h(px(if labeled { 32. } else { 28. }))
                .rounded_md()
                .text_size(px(14.))
                .text_color(rgb(if selected { p.accent } else { p.muted }))
                .when(labeled, |item| item.w(px(86.)))
                .when(!labeled, |item| item.w(px(30.)))
                .when(selected, |item| {
                    item.bg(rgb(p.paper))
                        .shadow_sm()
                        .font_weight(FontWeight::MEDIUM)
                })
                .when(!selected, |item| {
                    item.hover(move |s| s.bg(rgb(p.tint)).text_color(rgb(p.ink)))
                })
                .when(!labeled, |item| item.child(icon(mode, 16.)))
                .when(labeled, |item| item.child(label))
                .tooltip(move |w, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(hint.clone()).build(w, cx)
                })
                .on_click(cx.listener(move |this, _, w, cx| {
                    this.set_appearance(mode, w, cx);
                })),
            );
        }
        group
    }

    fn trash_shortcut(&self, compact: bool, cx: &Context<Self>) -> Div {
        let selected = self.screen.page == "trash";
        let count = self.screen.trash_count.unwrap_or(0);
        let hint = if count == 0 {
            "回收站".to_owned()
        } else {
            format!("回收站，{count} 项")
        };
        div()
            .flex_none()
            .mx_3()
            .py_2()
            .border_t_1()
            .border_color(rgba(0xffffff20))
            .child(
                control("nav-trash", hint.clone())
                    .aria_selected(selected)
                    .flex()
                    .items_center()
                    .gap_3()
                    .h(px(38.))
                    .rounded_lg()
                    .text_size(px(15.))
                    .text_color(rgb(0xd6e2f6))
                    .when(selected, |d| {
                        d.bg(rgb(0x235dbd))
                            .text_color(rgb(0xffffff))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!selected, |d| {
                        d.hover(|s| s.bg(rgba(0xffffff13)).text_color(rgb(0xffffff)))
                    })
                    .when(compact, |d| {
                        d.justify_center().tooltip(move |w, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(hint.clone()).build(w, cx)
                        })
                    })
                    .when(!compact, |d| d.px_3())
                    .child(icon("trash", 18.))
                    .when(!compact, |d| {
                        d.child("回收站")
                            .child(div().flex_1())
                            .when(count > 0, |d| {
                                d.child(
                                    div()
                                        .rounded_md()
                                        .px_2()
                                        .py(px(2.))
                                        .bg(rgba(0xffffff20))
                                        .text_size(px(12.))
                                        .child(count.to_string()),
                                )
                            })
                    })
                    .on_click(cx.listener(|this, _, w, cx| this.navigate("trash", w, cx))),
            )
    }
}
