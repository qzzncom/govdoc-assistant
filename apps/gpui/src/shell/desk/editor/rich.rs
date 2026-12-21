use super::*;
use govdoc_core::rich::{BOLD, ITALIC, MARK, UNDERLINE};
use gpui_kit::{Focusable, FontStyle, UnderlineStyle, base::input::TextDecoration};

impl Desktop {
    pub(super) fn official_changed(&self, cx: &App) -> bool {
        self.screen.desk["official"].as_object().is_some_and(|o| {
            o.iter().any(|(k, v)| {
                self.fields
                    .get(k)
                    .is_some_and(|field| field.value(cx).trim() != v.as_str().unwrap_or_default())
            })
        })
    }
    pub(in crate::shell) fn paint_styles(&self, cx: &mut Context<Self>) {
        let Some(FormField::Multi(body)) = self.fields.get("content") else {
            return;
        };
        let doc = &self.manuscript;
        let p = palette(cx);
        let mut marks = Vec::new();
        for table in &doc.rich.tables {
            marks.push(TextDecoration::new(
                table.clone(),
                HighlightStyle {
                    background_color: Some(rgb(p.tint).into()),
                    ..Default::default()
                },
            ));
        }
        for &at in &doc.rich.breaks {
            if let Some(ch) = doc.mirror.get(at..).and_then(|s| s.chars().next()) {
                marks.push(TextDecoration::new(
                    at..at + ch.len_utf8(),
                    HighlightStyle {
                        color: Some(rgb(p.accent).into()),
                        ..Default::default()
                    },
                ));
            }
        }
        for (r, style) in &doc.rich.spans {
            marks.push(TextDecoration::new(
                r.clone(),
                HighlightStyle {
                    font_weight: (style & BOLD != 0).then_some(FontWeight::BOLD),
                    font_style: (style & ITALIC != 0).then_some(FontStyle::Italic),
                    underline: (style & UNDERLINE != 0).then_some(UnderlineStyle {
                        thickness: px(1.),
                        color: None,
                        wavy: false,
                    }),
                    background_color: (style & MARK != 0).then(|| rgb(0xffe58b).into()),
                    color: (style & MARK != 0).then(|| rgb(0x27200e).into()),
                    ..Default::default()
                },
            ));
        }
        body.update(cx, |s, cx| s.set_decorations(marks, cx));
    }

    pub(in crate::shell) fn sync_rich(&mut self, cx: &mut Context<Self>) {
        let Some(body) = self.fields.get("content") else {
            return;
        };
        let new = body.value(cx);
        let doc = &mut self.manuscript;
        if doc.mirror == new {
            return;
        }
        // Native text undo/redo can restore the exact pre/post metadata of
        // a structural edit, including an entire removed table or page break.
        let transition = doc.edits.iter().rev().find_map(|(a, b)| {
            if a.0 == doc.mirror && a.1 == doc.rich && b.0 == new {
                Some(b.1.clone())
            } else if b.0 == doc.mirror && b.1 == doc.rich && a.0 == new {
                Some(a.1.clone())
            } else {
                None
            }
        });
        if let Some(restored) = transition {
            doc.rich = restored
        } else {
            doc.rich.edit(&doc.mirror, &new);
        }
        doc.mirror = new;
        self.paint_styles(cx);
    }

    pub(in crate::shell) fn checkpoint_styles(&self, cx: &mut Context<Self>) {
        self.backend.send(json!({"screen":self.screen.id,"checkpoint":self.manuscript.mirror.as_ref(),"rich":self.manuscript.rich.value()}));
        cx.notify();
    }

    pub(in crate::shell) fn remember_structural_edit(&mut self) {
        let doc = &mut self.manuscript;
        if doc.undo.last().is_some_and(|(m, _)| *m != doc.mirror) {
            let before = doc.undo.pop().unwrap();
            if doc.edits.len() >= 24 {
                doc.edits.remove(0);
            }
            doc.edits
                .push((before, (doc.mirror.clone(), doc.rich.clone())));
        }
    }
    pub(in crate::shell) fn before_style(&mut self) {
        let doc = &mut self.manuscript;
        if doc.undo.len() >= 64 {
            doc.undo.remove(0);
        }
        doc.undo.push((doc.mirror.clone(), doc.rich.clone()));
        doc.redo.clear();
    }
    pub(in crate::shell) fn undo_in_body(
        &mut self,
        redo: bool,
        w: &Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(FormField::Multi(body)) = self.fields.get("content")
            && body.read(cx).focus_handle(cx).is_focused(w)
            && self.style_undo(redo, cx)
        {
            cx.stop_propagation();
        }
    }
    pub(super) fn style_undo(&mut self, redo: bool, cx: &mut Context<Self>) -> bool {
        let d = &mut self.manuscript;
        let (take, give) = if redo {
            (&mut d.redo, &mut d.undo)
        } else {
            (&mut d.undo, &mut d.redo)
        };
        if take.last().is_none_or(|(m, _)| m != &d.mirror) {
            return false;
        }
        let (_, previous) = take.pop().unwrap();
        give.push((d.mirror.clone(), std::mem::replace(&mut d.rich, previous)));
        self.paint_styles(cx);
        self.checkpoint_styles(cx);
        true
    }
    pub(super) fn style_status(&mut self, note: &str, cx: &mut Context<Self>) {
        self.error = false;
        self.status = note.into();
        cx.notify();
    }
    pub(in crate::shell) fn apply_font(
        &mut self,
        key: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.ready || self.preview.is_some() || self.manuscript.grid.is_some() {
            return;
        }
        let Some(FormField::Multi(body)) = self.fields.get("content").cloned() else {
            return;
        };
        self.sync_rich(cx);
        let r = body.read(cx).selected_range();
        if key == "brush" && self.manuscript.brush.is_none() {
            self.manuscript.brush = Some(self.manuscript.rich.style(r.start));
            self.style_status(
                "已复制字符格式。选中目标文字后点「应用格式」，再次点击空选区可取消。",
                cx,
            );
            return;
        }
        if r.is_empty() {
            if self.manuscript.brush.take().is_some() {
                self.style_status("已取消格式刷", cx)
            } else {
                self.style_status("请先选中要设置格式的文字", cx)
            }
            body.update(cx, |s, cx| s.focus(w, cx));
            return;
        }
        let (bit, toggle) = match key {
            "bold" => (BOLD, true),
            "italic" => (ITALIC, true),
            "underline" => (UNDERLINE, true),
            "mark" => (MARK, true),
            "brush" => (self.manuscript.brush.take().unwrap_or_default(), false),
            _ => (0, false),
        };
        self.before_style();
        self.manuscript.rich.apply(r.clone(), bit, toggle);
        body.update(cx, |s, cx| {
            s.focus(w, cx);
            s.set_selected_range(r, cx)
        });
        self.paint_styles(cx);
        self.checkpoint_styles(cx);
        self.style_status(
            if key == "brush" {
                "已应用字符格式"
            } else {
                "已更新选区格式"
            },
            cx,
        );
    }

    fn manual_break(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(FormField::Multi(body)) = self.fields.get("content").cloned() else {
            return;
        };
        self.sync_rich(cx);
        let mut at = body.read(cx).selected_range().start;
        let text = self.manuscript.mirror.clone();
        if at == 0 || at >= text.len() {
            self.style_status("请把光标放在下一页首字之前", cx);
            return;
        }
        if self
            .manuscript
            .rich
            .tables
            .iter()
            .any(|r| r.start < at && at <= r.end)
        {
            self.style_status("请在表格前或表格后的正文中分页", cx);
            return;
        }
        self.before_style();
        if !text[..at].ends_with('\n') {
            body.update(cx, |s, cx| {
                s.focus(w, cx);
                s.set_selected_range(at..at, cx);
                s.replace("\n", w, cx);
            });
            at += 1;
            self.sync_rich(cx);
        }
        let message = match self.manuscript.rich.breaks.binary_search(&at) {
            Ok(i) => {
                self.manuscript.rich.breaks.remove(i);
                "已取消此处的分页"
            }
            Err(i) => {
                self.manuscript.rich.breaks.insert(i, at);
                "已分页，可在版式预览中查看新页"
            }
        };
        body.update(cx, |s, cx| {
            s.focus(w, cx);
            s.set_selected_range(at..at, cx)
        });
        self.remember_structural_edit();
        self.paint_styles(cx);
        self.checkpoint_styles(cx);
        self.style_status(message, cx);
    }
    pub(super) fn rich_bar(
        &self,
        width: f32,
        narrow: bool,
        side: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let m = &self.manuscript;
        let style = m.rich.style(m.selection.start);
        let mut bar = line()
            .flex_none()
            .min_h(px(40.))
            .flex_wrap()
            .px_3()
            .gap_1()
            .border_b_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.paper));
        for (key, label, name, bit) in [
            ("bold", "B", "加粗", BOLD),
            ("italic", "I", "斜体", ITALIC),
            ("underline", "U", "下划线", UNDERLINE),
            ("mark", "高亮", "高亮", MARK),
            ("clear", "清除", "清除字符格式", 0),
            (
                "brush",
                if m.brush.is_some() {
                    "应用格式"
                } else {
                    "格式刷"
                },
                "格式刷",
                0,
            ),
        ] {
            let active = bit & style != 0 || key == "brush" && m.brush.is_some();
            let b = chip(p, &format!("rich-{key}"), label, active)
                .aria_label(if key == "brush" { label } else { name })
                .min_w(px(32.))
                .when(key == "bold", |b| b.font_weight(FontWeight::BOLD))
                .when(key == "italic", |b| b.italic())
                .when(key == "underline", |b| b.underline())
                .on_click(cx.listener(move |this, _, w, cx| this.apply_font(key, w, cx)));
            bar = bar.child(b);
        }
        let table = m
            .rich
            .tables
            .iter()
            .any(|r| r.start <= m.selection.start && m.selection.start <= r.end);
        let page = m.rich.breaks.contains(&m.selection.start);
        bar = bar
            .child(divider(p))
            .child(
                chip(
                    p,
                    "insert-table",
                    if table { "编辑表格" } else { "表格" },
                    table,
                )
                .on_click(cx.listener(|this, _, w, cx| this.open_table(w, cx))),
            )
            .child(
                chip(
                    p,
                    "page-break",
                    if page { "取消分页" } else { "分页" },
                    page,
                )
                .on_click(cx.listener(|this, _, w, cx| this.manual_break(w, cx))),
            );
        if width > 815. && (!m.rich.tables.is_empty() || !m.rich.breaks.is_empty()) {
            bar = bar.child(caption(
                p,
                format!(
                    "{} 张表 · {} 处分页",
                    m.rich.tables.len(),
                    m.rich.breaks.len()
                ),
            ));
        }
        let key = string(&self.screen.desk, "reviewCenter").to_owned();
        bar.child(div().flex_1())
            .child(
                chip(p, "official", "发文", side && self.inspector_tab == "发文").on_click(
                    cx.listener(move |this, _, _, cx| {
                        let show = !side || this.inspector_tab != "发文";
                        this.inspector_tab = "发文".into();
                        this.office.side = ScrollHandle::new();
                        if narrow {
                            this.narrow_inspector = show
                        } else {
                            this.inspector_visible = Some(show)
                        }
                        cx.notify()
                    }),
                ),
            )
            .child(
                chip(
                    p,
                    "revision-center",
                    if width < 660. {
                        "修订"
                    } else {
                        "送审与修订"
                    },
                    false,
                )
                .on_click(cx.listener(move |this, _, w, cx| this.send_key(&key, true, w, cx))),
            )
    }
}
