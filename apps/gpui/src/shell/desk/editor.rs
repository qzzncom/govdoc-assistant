mod official;
mod outline;
mod paper;
mod ribbon;
mod rich;
mod table;
use super::*;
use gpui_kit::component::input::{Redo, Undo};

pub(super) fn typeface() -> &'static str {
    if cfg!(target_os = "macos") {
        "Songti SC"
    } else if cfg!(target_os = "windows") {
        "SimSun"
    } else {
        "Noto Serif CJK SC"
    }
}
pub(super) fn note(p: Palette, excerpt: &str, comment: &str) -> Div {
    stack()
        .py_3()
        .gap_2()
        .border_t_1()
        .border_color(rgb(p.line))
        .child(
            caption(p, excerpt.to_string())
                .border_l_2()
                .border_color(rgb(p.accent))
                .pl_2(),
        )
        .child(
            div()
                .text_size(px(15.))
                .line_height(px(24.))
                .child(comment.to_string()),
        )
}
impl Desktop {
    pub(in crate::shell) fn save_version(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.ready {
            return;
        }
        if self.manuscript.grid.is_some() {
            self.status = "请先完成或取消表格编辑".into();
            cx.notify();
            return;
        }
        if self.manuscript.renaming {
            self.rename_current(cx);
            return;
        }
        if !self.body_changed(cx) && !self.format_changed() && self.screen.desk["recovery"] != true
        {
            self.error = false;
            self.status = "正文和排版没有变化，已保留当前版本。".into();
            cx.notify();
            return;
        }
        let label = if self.format_changed()
            && !self.body_changed(cx)
            && self.screen.desk["recovery"] != true
        {
            "保存排版"
        } else {
            "保存新版本"
        };
        if self.screen.desk["kind"] == "editor"
            && let Some(b) = self.action_named(label)
        {
            self.send_key(&b.key.clone(), false, w, cx)
        }
    }
    fn undo_tool(&self, p: Palette, redo: bool, cx: &Context<Self>) -> Stateful<Div> {
        let (id, label) = if redo {
            ("redo", "重做")
        } else {
            ("undo", "撤销")
        };
        tool(p, id, label, id).on_click(cx.listener(move |this, _, w, cx| {
            if this.ready && this.fields.contains_key("content") {
                if this.style_undo(redo, cx) {
                    return;
                }
                let Some(field) = this.fields.get("content") else {
                    return;
                };
                field.focus(w, cx);
                if redo {
                    w.dispatch_action(Box::new(Redo), cx)
                } else {
                    w.dispatch_action(Box::new(Undo), cx)
                }
            }
        }))
    }
    pub(super) fn zoom_bar(&self, p: Palette, cx: &Context<Self>) -> Div {
        let value = 100 + 10 * self.office.zoom;
        line()
            .gap_0()
            .child(
                tool(p, "zoom-out", "缩小正文", "minus").on_click(cx.listener(|this, _, _, cx| {
                    this.office.zoom = (this.office.zoom - 1).max(-2);
                    cx.notify()
                })),
            )
            .child(
                chip(p, "zoom-reset", &format!("{value}%"), false)
                    .aria_label("恢复原始显示比例")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.office.zoom = 0;
                        cx.notify()
                    })),
            )
            .child(tool(p, "zoom-in", "放大正文", "plus").on_click(cx.listener(
                |this, _, _, cx| {
                    this.office.zoom = (this.office.zoom + 1).min(6);
                    cx.notify()
                },
            )))
    }
    pub(super) fn back_tool(
        &self,
        p: Palette,
        label: &str,
        leave: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let key = string(&self.screen.desk, "back").to_owned();
        control(key.clone(), label.to_string())
            .flex()
            .items_center()
            .gap_1()
            .text_size(px(14.))
            .flex_none()
            .text_color(rgb(p.muted))
            .min_h(px(32.))
            .rounded_md()
            .px_1()
            .hover(move |s| s.bg(rgb(p.tint)).text_color(rgb(p.accent)))
            .child(icon("return", 16.))
            .child(label.to_string())
            .on_click(cx.listener(move |this, _, w, cx| this.send_key(&key, leave, w, cx)))
    }
    fn editor_side(&self, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let mut tabs = line()
            .gap_1()
            .flex_wrap()
            .p_2()
            .border_b_1()
            .border_color(rgb(p.line));
        let tab = &self.inspector_tab;
        for (key, label) in [
            ("目录", "目录"),
            ("意见", "批注"),
            ("审稿", "审稿"),
            ("版本", "版本"),
            ("改动", "说明"),
            ("排版", "排版"),
            ("发文", "发文"),
            ("本次材料", "材料"),
        ] {
            if key != "目录"
                && !self
                    .screen
                    .blocks
                    .iter()
                    .any(|b| b.kind == "panel" && b.label == key)
            {
                continue;
            }
            tabs = tabs.child(
                chip(p, &format!("inspector-{key}"), label, tab == key).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.inspector_tab = key.into();
                        this.office.side = ScrollHandle::new();
                        cx.notify()
                    },
                )),
            );
        }
        let blocks = self
            .screen
            .blocks
            .iter()
            .skip_while(|b| b.kind != "panel" || b.label != *tab)
            .skip(1)
            .take_while(|b| b.kind != "panel")
            .collect::<Vec<_>>();
        let (glyph, name) = match tab.as_str() {
            "目录" => ("list", "文稿目录"),
            "版本" => ("history", "版本历史"),
            "改动" => ("pen", "修改说明"),
            "审稿" => ("filecheck", "审稿工具"),
            "排版" => ("types", "排版与导出"),
            "发文" => ("document", "发文信息"),
            "本次材料" => ("book", "参考材料"),
            _ => ("comment", "文稿批注"),
        };
        let mut pane = stack().p_4().child(
            line()
                .child(div().text_color(rgb(p.accent)).child(icon(glyph, 18.)))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                .when(tab == "意见", |b| {
                    b.child(badge(
                        p,
                        format!(
                            "{}",
                            blocks.iter().filter(|b| b.kind == "annotation").count()
                        ),
                    ))
                }),
        );
        if tab == "目录" {
            pane = pane.child(self.outline_view(p, cx));
        }
        if tab == "版本" {
            pane = pane.child(caption(p, "选择一个历史版本，与当前正文并排对照。"))
        }
        if tab == "审稿" {
            pane = pane.child(caption(
                p,
                "本地核查会标出待确认的原文。模型会审需先确认发送内容。",
            ))
        }
        if tab == "改动" {
            pane = pane.child(caption(p, "保存时，修改理由会一并记入新版本。"))
        }
        if tab == "排版" {
            pane = pane.child(self.format_options(p, cx));
        }
        if tab == "版本" {
            pane = pane.child(self.document_delete(
                string(&self.screen.desk, "delete"),
                &self.screen.title,
                cx,
            ));
        }
        if tab == "发文" {
            pane = pane.child(self.official_view(p, cx));
        }
        for b in blocks.iter().filter(|_| tab != "发文") {
            if b.kind == "annotation" {
                pane = pane.child(note(p, &b.detail, &b.label))
            } else if b.label == "记录意见" {
                pane = pane.child(
                    line()
                        .flex_wrap()
                        .child(self.block(b, cx))
                        .child(self.named("按意见修订", cx)),
                );
            } else if b.label != "按意见修订" {
                pane = pane.child(self.block(b, cx))
            }
        }
        if tab == "意见" && !blocks.iter().any(|b| b.kind == "annotation") {
            pane = pane.child(empty(
                p,
                "comment",
                "当前版本还没有批注",
                "批注会与所选原文一起保留在当前版本。",
            ))
        }
        stack()
            .h_full()
            .border_l_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.paper))
            .gap_0()
            .child(tabs)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("editor-inspector-scroll")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.office.side)
                            .child(pane),
                    )
                    .vertical_scrollbar(&self.office.side),
            )
    }
}
