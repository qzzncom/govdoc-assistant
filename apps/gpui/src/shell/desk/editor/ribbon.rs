use super::*;
use gpui_kit::component::{
    Disableable,
    button::Button,
    menu::{DropdownMenu, PopupMenuItem},
};

const FONTS: &[(&str, &str)] = &[
    ("仿宋", "仿宋"),
    ("宋体", "宋体"),
    ("楷体", "楷体"),
    ("黑体", "黑体"),
];
const SIZES: &[(&str, &str)] = &[
    ("14", "四号"),
    ("15", "小三"),
    ("16", "三号"),
    ("18", "小二"),
    ("22", "二号"),
];
const LINES: &[(&str, &str)] = &[
    ("24", "24 磅"),
    ("28", "28 磅"),
    ("32", "32 磅"),
    ("36", "36 磅"),
];
const INDENTS: &[(&str, &str)] = &[("0", "不缩进"), ("2", "首行 2 字")];

impl Desktop {
    fn picker_button(
        &self,
        key: &'static str,
        place: &'static str,
        cx: &Context<Self>,
    ) -> gpui_kit::AnyElement {
        let (label, options, width) = match key {
            "bodyFont" => ("正文字体", FONTS, 92.),
            "bodySize" => ("正文字号", SIZES, 78.),
            "linePt" => ("固定行距", LINES, 112.),
            _ => ("导出首行缩进", INDENTS, 106.),
        };
        let current = self.choices.get(key).cloned().unwrap_or_default();
        let name = options
            .iter()
            .find(|(k, _)| *k == current)
            .map_or("", |(_, n)| *n);
        let owner = cx.weak_entity();
        Button::new(SharedString::from(format!("manuscript-{place}-{key}")))
            .accessibility_label(format!("{label}，{name}"))
            .label(if key == "linePt" {
                format!("行距 {name}")
            } else {
                name.to_string()
            })
            .dropdown_caret(true)
            .w(px(width))
            .h(px(32.))
            .disabled(!self.ready)
            .dropdown_menu(move |mut menu, _, _| {
                for &(value, title) in options {
                    let view = owner.clone();
                    let item = if key == "bodySize" {
                        format!("{title}   {value} 磅")
                    } else {
                        title.to_string()
                    };
                    menu = menu.item(PopupMenuItem::new(item).checked(value == current).on_click(
                        move |_, _, cx| {
                            let _ = view.update(cx, |this, cx| {
                                if this.ready {
                                    this.choices.insert(key.into(), value.into());
                                    this.preview = None;
                                    cx.notify();
                                }
                            });
                        },
                    ));
                }
                menu
            })
            .into_any_element()
    }

    pub(super) fn format_options(&self, p: Palette, cx: &Context<Self>) -> Div {
        let mut controls = stack().gap_2();
        for (key, name) in [
            ("bodyFont", "正文字体"),
            ("bodySize", "正文字号"),
            ("linePt", "固定行距"),
            ("indentChars", "段落首行"),
        ] {
            controls = controls.child(
                line()
                    .justify_between()
                    .child(caption(p, name))
                    .child(self.picker_button(key, "pane", cx)),
            );
        }
        controls
    }

    pub(super) fn body_changed(&self, cx: &App) -> bool {
        self.manuscript.baseline != self.manuscript.rich
            || self.official_changed(cx)
            || self.fields.get("content").is_some_and(|field| {
                let text = field.value(cx);
                self.screen
                    .blocks
                    .iter()
                    .any(|b| b.key == "content" && b.value.as_str() != text.as_ref())
            })
    }

    pub(in crate::shell) fn manuscript_header(
        &self,
        compact: bool,
        width: f32,
        cx: &Context<Self>,
    ) -> Div {
        let p = palette(cx);
        let state = if self.body_changed(cx) {
            "有改动"
        } else if self.screen.desk["recovery"] == true {
            "临时稿"
        } else if self.format_changed() {
            "排版有改动"
        } else {
            "已保存"
        };
        let editing_title = self.manuscript.renaming;
        let mut head = line()
            .h(px(54.))
            .flex_none()
            .bg(rgb(p.paper))
            .gap_2()
            .px_3()
            .border_b_1()
            .border_color(rgb(p.line))
            .child(
                tool(
                    p,
                    "toggle-navigation",
                    if compact {
                        "展开侧栏"
                    } else {
                        "收起侧栏"
                    },
                    if compact { "expand" } else { "collapse" },
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.compact = Some(!compact);
                    cx.notify();
                })),
            )
            .child(self.back_tool(p, "文稿列表", true, cx))
            .child(divider(p));
        if editing_title && let Some(input) = &self.manuscript.title {
            return head
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(input).aria_label("文稿标题").h(px(34.))),
                )
                .child(chip(p, "cancel-title", "取消", false).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.manuscript.renaming = false;
                        cx.notify();
                    },
                )))
                .child(
                    button("save-title".into(), "确定".into(), true)
                        .on_click(cx.listener(|this, _, _, cx| this.rename_current(cx))),
                );
        }
        let title = div()
            .id("editor-title-drag")
            .flex()
            .items_center()
            .h_full()
            .gap_2()
            .min_w_0()
            .flex_1()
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
            .when(width >= 760., |d| {
                d.child(div().text_color(rgb(p.accent)).child(icon("document", 18.)))
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.screen.title.clone()),
            )
            .when(
                self.screen.desk["rename"].is_string() && self.preview.is_none(),
                |d| {
                    d.child(
                        tool(p, "rename-manuscript", "重命名文稿", "pen")
                            .on_click(cx.listener(|this, _, w, cx| this.edit_title(w, cx))),
                    )
                },
            );
        head = head.child(title);
        if self.manuscript.grid.is_some() {
            return head.child(badge(p, "编辑表格"));
        }
        if width >= 690. {
            head = head
                .child(badge(
                    p,
                    format!("V{}", string(&self.screen.desk, "version")),
                ))
                .child(
                    caption(p, state)
                        .flex_none()
                        .when(state != "已保存", |d| d.text_color(rgb(p.accent))),
                );
        }
        let label = if self.format_changed()
            && !self.body_changed(cx)
            && self.screen.desk["recovery"] != true
        {
            "保存排版"
        } else {
            "保存新版本"
        };
        let master = self.preview.is_some() && self.manuscript.master_preview;
        head.when(width >= 735., |d| {
            d.child(self.named(
                if master {
                    "按母版导出"
                } else {
                    "导出 Word"
                },
                cx,
            ))
        })
        .child(self.named(
            if master {
                "母版导出到 WPS"
            } else {
                "导出到 WPS"
            },
            cx,
        ))
        .child(
            button("save-manuscript".into(), label.into(), true)
                .on_click(cx.listener(|this, _, w, cx| this.save_version(w, cx))),
        )
    }

    pub(in crate::shell) fn open_comments(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.inspector_tab = "意见".into();
        let compact = self.compact.unwrap_or(true);
        let width = f32::from(w.viewport_size().width) - layout::sidebar_width(compact);
        if width < 880. {
            self.narrow_inspector = true;
        } else {
            self.inspector_visible = Some(true);
        }
        self.office.side = ScrollHandle::new();
        if let Some(field) = self.fields.get("suggestion") {
            field.focus(w, cx);
        }
        cx.notify();
    }

    pub(super) fn editor_tools(
        &self,
        width: f32,
        side: bool,
        narrow: bool,
        cx: &Context<Self>,
    ) -> Div {
        let p = palette(cx);
        let preview = self.preview.is_some();
        let mut bar = line()
            .flex_none()
            .h(px(48.))
            .px_3()
            .gap_1()
            .border_b_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.paper));
        if preview {
            bar = bar
                .child(badge(
                    p,
                    if self.manuscript.master_preview {
                        "母版预览"
                    } else {
                        "A4 版式预览"
                    },
                ))
                .when(width > 730., |d| {
                    d.child(caption(p, "分页为估算，以 WPS 或 Word 为准"))
                });
        } else if !narrow || !side {
            bar = bar
                .child(self.undo_tool(p, false, cx))
                .child(self.undo_tool(p, true, cx))
                .child(divider(p));
            for (key, min) in [
                ("bodyFont", 0.),
                ("bodySize", 0.),
                ("linePt", 745.),
                ("indentChars", 940.),
            ] {
                if width >= min {
                    bar = bar.child(self.picker_button(key, "bar", cx));
                }
            }
            if self.action_named("保存排版").is_some() && width >= 645. {
                bar = bar.child(
                    chip(
                        p,
                        "open-layout",
                        "排版",
                        side && self.inspector_tab == "排版",
                    )
                    .child(icon("controls", 16.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let show = !side || this.inspector_tab != "排版";
                        this.inspector_tab = "排版".into();
                        this.office.side = ScrollHandle::new();
                        if narrow {
                            this.narrow_inspector = show;
                        } else {
                            this.inspector_visible = Some(show);
                        }
                        cx.notify();
                    })),
                );
            }
            bar = bar.child(divider(p)).child(
                tool(p, "find-text", "查找和替换正文", "search")
                    .when(self.manuscript.find_open, |b| {
                        b.bg(rgb(p.tint)).text_color(rgb(p.accent))
                    })
                    .on_click(cx.listener(|this, _, w, cx| {
                        if this.manuscript.find_open {
                            this.manuscript.find_open = false;
                            cx.notify();
                        } else {
                            this.open_find(w, cx)
                        }
                    })),
            );
        }
        bar = bar.child(div().flex_1());
        if preview {
            bar = bar.child(
                chip(p, "edit-view", "返回编辑", true)
                    .child(icon("pen", 16.))
                    .on_click(cx.listener(|this, _, w, cx| {
                        this.preview = None;
                        this.narrow_inspector = false;
                        if let Some(f) = this.fields.get("content") {
                            f.focus(w, cx);
                        }
                        cx.notify();
                    })),
            );
        } else if let Some(action) = self.action_named("版式预览") {
            let key = action.key.clone();
            bar = bar.child(
                chip(
                    p,
                    &key,
                    if width < 640. {
                        "预览"
                    } else {
                        "版式预览"
                    },
                    false,
                )
                .when(width >= 640., |b| b.child(icon("eye", 17.)))
                .on_click(cx.listener(move |this, _, w, cx| this.send_key(&key, false, w, cx))),
            );
        }
        if width >= 895.
            && let Some(a) = self.action_named("本地核查")
        {
            let key = a.key.clone();
            bar = bar.child(
                chip(p, "verify-local", "事实溯源", false)
                    .child(icon("filecheck", 16.))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        let saved = !this.body_changed(cx) && this.screen.desk["recovery"] != true;
                        this.send_key(&key, saved, w, cx);
                    })),
            );
        }
        if width >= 1000. {
            let n = self
                .screen
                .blocks
                .iter()
                .filter(|b| b.kind == "annotation")
                .count();
            let title = if n > 0 {
                format!("批注 {n}")
            } else {
                "批注".to_owned()
            };
            bar = bar.child(
                chip(
                    p,
                    "open-notes",
                    &title,
                    side && self.inspector_tab == "意见",
                )
                .child(icon("comment", 16.))
                .on_click(cx.listener(|this, _, w, cx| this.open_comments(w, cx))),
            );
        }
        let toggle = if side {
            if narrow {
                "返回正文"
            } else {
                "收起工具"
            }
        } else {
            "文稿工具"
        };
        bar.child(divider(p)).child(
            chip(
                p,
                "editor-inspector",
                if width < 620. && !side {
                    "工具"
                } else {
                    toggle
                },
                side,
            )
            .when(width >= 620., |b| b.child(icon("panel", 16.)))
            .on_click(cx.listener(move |this, _, _, cx| {
                if narrow {
                    this.narrow_inspector = !side
                } else {
                    this.inspector_visible = Some(!side)
                }
                cx.notify();
            })),
        )
    }

    pub(super) fn find_toolbar(&self, width: f32, p: Palette, cx: &Context<Self>) -> Div {
        let (Some(find), Some(replace)) = (&self.manuscript.find, &self.manuscript.replacement)
        else {
            return div();
        };
        let needle = find.read(cx).value();
        let hits = if needle.is_empty() {
            0
        } else {
            self.fields
                .get("content")
                .map_or(0, |f| f.value(cx).matches(needle.as_ref()).count())
        };
        let message = if !self.manuscript.notice.is_empty() {
            self.manuscript.notice.clone()
        } else if needle.is_empty() {
            String::new()
        } else {
            format!("{hits} 处")
        };
        let mut bar =
            line()
                .bg(rgb(p.paper))
                .h(px(48.))
                .flex_none()
                .gap_1()
                .px_3()
                .border_b_1()
                .border_color(rgb(p.line))
                .child(
                    div()
                        .flex_1()
                        .max_w(px(280.))
                        .min_w_0()
                        .child(Input::new(find).aria_label("查找正文").h(px(32.))),
                )
                .child(tool(p, "find-prev", "上一处", "prev").on_click(
                    cx.listener(|this, _, w, cx| this.find_text(true, false, false, w, cx)),
                ))
                .child(tool(p, "find-next", "下一处", "next").on_click(
                    cx.listener(|this, _, w, cx| this.find_text(false, false, false, w, cx)),
                ))
                .child(
                    div()
                        .flex_1()
                        .max_w(px(280.))
                        .min_w_0()
                        .child(Input::new(replace).aria_label("替换为").h(px(32.))),
                )
                .child(chip(p, "replace-selected", "替换", false).on_click(
                    cx.listener(|this, _, w, cx| this.find_text(false, true, false, w, cx)),
                ))
                .child(chip(p, "replace-all", "全部替换", false).on_click(
                    cx.listener(|this, _, w, cx| this.find_text(false, false, true, w, cx)),
                ));
        if width > 610. || !message.is_empty() {
            bar = bar.child(caption(p, message).max_w(px(104.)).truncate());
        }
        bar.child(
            tool(p, "close-find", "关闭查找", "cross").on_click(cx.listener(|this, _, w, cx| {
                this.manuscript.find_open = false;
                if let Some(field) = this.fields.get("content") {
                    field.focus(w, cx);
                }
                cx.notify();
            })),
        )
    }
}
