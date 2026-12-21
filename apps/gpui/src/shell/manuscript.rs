//! Per-document editing state. Auxiliary inputs never become draft content.
use super::*;
use govdoc_core::rich::Rich;
use gpui_kit::{ScrollHandle, component::input::InputEvent};
use std::ops::Range;

pub(super) type StyledBody = (SharedString, Rich);

pub(super) struct Grid {
    pub target: Range<usize>,
    pub existing: bool,
    pub cells: Vec<Vec<Entity<InputState>>>,
    pub scroll: ScrollHandle,
}

pub(super) const FORMAT: [(&str, &str); 4] = [
    ("bodyFont", "仿宋"),
    ("bodySize", "16"),
    ("linePt", "28"),
    ("indentChars", "2"),
];

#[derive(Default)]
pub(super) struct State {
    pub find: Option<Entity<InputState>>,
    pub replacement: Option<Entity<InputState>>,
    pub title: Option<Entity<InputState>>,
    pub find_open: bool,
    pub renaming: bool,
    pub preview_scroll: ScrollHandle,
    pub master_preview: bool,
    pub paper: ScrollHandle,
    pub selection: Range<usize>,
    pub notice: String,
    pub rich: Rich,
    pub baseline: Rich,
    pub mirror: SharedString,
    pub brush: Option<u8>,
    pub grid: Option<Grid>,
    pub undo: Vec<StyledBody>,
    pub redo: Vec<StyledBody>,
    pub edits: Vec<(StyledBody, StyledBody)>,
}

fn locate(text: &str, needle: &str, sel: Range<usize>, backwards: bool) -> Option<Range<usize>> {
    if needle.is_empty() {
        return None;
    }
    let i = if backwards {
        text.get(..sel.start)?
            .rfind(needle)
            .or_else(|| text.rfind(needle))
    } else {
        text.get(sel.end..)?
            .find(needle)
            .map(|i| i + sel.end)
            .or_else(|| text.find(needle))
    }?;
    Some(i..i + needle.len())
}

impl Desktop {
    pub(super) fn format_changed(&self) -> bool {
        FORMAT.iter().any(|(key, _)| {
            self.choices.get(*key).is_some_and(|s| {
                self.screen.desk["format"][*key]
                    .as_str()
                    .is_some_and(|v| v != s)
            })
        })
    }
    pub(super) fn remember_format(&mut self) {
        for (key, _) in FORMAT {
            if let Some(v) = self.choices.get(key) {
                self.screen.desk["format"][key] = json!(v);
            }
        }
    }
    pub(super) fn prepare_editor(
        &mut self,
        old: BTreeMap<String, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let same = !old.is_empty();
        if !same {
            self.manuscript = State::default();
        }
        for (key, default) in FORMAT {
            let value = old.get(key).cloned().unwrap_or_else(|| {
                self.screen.desk["format"][key]
                    .as_str()
                    .unwrap_or(default)
                    .to_owned()
            });
            self.choices.insert(key.to_owned(), value);
        }
        let Some(FormField::Multi(body)) = self.fields.get("content").cloned() else {
            return;
        };
        self.manuscript.selection = body.read(cx).selected_range();
        self.manuscript.rich =
            serde_json::from_value(self.screen.desk["rich"].clone()).unwrap_or_default();
        self.manuscript.baseline = self.manuscript.rich.clone();
        self.manuscript.mirror = body.read(cx).value();
        self.manuscript.grid = None;
        self.paint_styles(cx);
        if !self.manuscript.rich.tables.is_empty() || !self.manuscript.rich.breaks.is_empty() {
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
        self.subscriptions
            .push(cx.observe_in(&body, window, |this, body, w, cx| {
                let selection = body.read(cx).selected_range();
                if this.manuscript.selection != selection {
                    this.manuscript.selection = selection;
                    cx.notify();
                    this.reveal_caret(w, cx);
                }
            }));
        let title = self.screen.title.clone();
        let edit = cx.new(|cx| InputState::new(window, cx).default_value(title));
        self.subscriptions
            .push(cx.subscribe_in(&edit, window, |this, _, event, _, cx| {
                if this.manuscript.renaming && matches!(event, InputEvent::PressEnter { .. }) {
                    this.rename_current(cx)
                }
            }));
        self.manuscript.title = Some(edit);
        self.manuscript.renaming = false;
        if self.manuscript.find.is_none() {
            self.manuscript.find =
                Some(cx.new(|cx| InputState::new(window, cx).placeholder("查找正文")));
            self.manuscript.replacement =
                Some(cx.new(|cx| InputState::new(window, cx).placeholder("替换为")));
        }
        for (field, replace) in [
            (&self.manuscript.find, false),
            (&self.manuscript.replacement, true),
        ] {
            if let Some(input) = field {
                self.subscriptions.push(cx.subscribe_in(
                    input,
                    window,
                    move |this, _, event, w, cx| {
                        if this.manuscript.find_open {
                            match event {
                                InputEvent::Change => {
                                    this.manuscript.notice.clear();
                                    cx.notify();
                                }
                                InputEvent::PressEnter { shift, .. } => {
                                    this.find_text(*shift, replace, false, w, cx)
                                }
                                _ => {}
                            }
                        }
                    },
                ));
            }
        }
        if body.read(cx).value().is_empty() || same {
            body.update(cx, |s, cx| s.focus(window, cx));
        }
    }

    // Wait for the new selection and any changed line wrapping to be laid out.
    pub(super) fn reveal_caret(&self, w: &mut Window, cx: &mut Context<Self>) {
        cx.on_next_frame(w, |this, w, cx| {
            this.follow_caret(cx);
            cx.on_next_frame(w, |this, _, cx| this.follow_caret(cx));
        });
    }
    fn follow_caret(&self, cx: &mut Context<Self>) {
        if self.preview.is_some() {
            return;
        }
        let Some(FormField::Multi(field)) = self.fields.get("content") else {
            return;
        };
        let state = field.read(cx);
        let pos = state.cursor();
        let Some((caret, line)) = state
            .range_to_bounds(&(pos..pos))
            .map(|bounds| (bounds, bounds.size.height))
            .or_else(|| state.cursor_layout())
        else {
            return;
        };
        let scroll = &self.manuscript.paper;
        let viewport = scroll.bounds();
        if viewport.size.height <= line * 2. {
            return;
        }
        let mut offset = scroll.offset();
        let delta = (viewport.top() + line * 0.5 - caret.top()).max(px(0.))
            + (viewport.bottom() - line * 0.5 - caret.bottom()).min(px(0.));
        if delta != px(0.) {
            offset.y = (offset.y + delta).clamp(-scroll.max_offset().y, px(0.));
            scroll.set_offset(offset);
            cx.notify();
        }
    }

    pub(super) fn rename_current(&mut self, cx: &mut Context<Self>) {
        if !self.ready {
            return;
        }
        let Some(input) = &self.manuscript.title else {
            return;
        };
        let value = input.read(cx).value();
        let Some(action) = self.screen.desk["rename"].as_str() else {
            return;
        };
        if value.trim() == self.screen.title {
            self.manuscript.renaming = false;
        } else {
            self.request(
                json!({"screen":self.screen.id,"action":action,"values":{"title":value.as_ref()}}),
                cx,
            );
        }
        cx.notify();
    }
    pub(super) fn edit_title(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.ready || self.preview.is_some() {
            return;
        }
        if let Some(field) = &self.manuscript.title {
            self.manuscript.renaming = true;
            field.update(cx, |f, cx| {
                f.set_value(self.screen.title.clone(), w, cx);
                f.focus(w, cx);
                f.select_all(w, cx);
            });
            cx.notify()
        }
    }

    pub(super) fn open_find(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.ready {
            return;
        }
        self.preview = None;
        self.narrow_inspector = false;
        self.manuscript.find_open = true;
        self.manuscript.notice.clear();
        if let (Some(find), Some(FormField::Multi(body))) =
            (&self.manuscript.find, self.fields.get("content"))
        {
            let selected = body.read(cx).selected_value();
            find.update(cx, |f, cx| {
                if !selected.is_empty() && selected.len() <= 512 && !selected.contains('\n') {
                    f.set_value(selected, w, cx);
                }
                f.focus(w, cx);
                f.select_all(w, cx);
            });
        }
        cx.notify();
    }
    pub(super) fn find_text(
        &mut self,
        back: bool,
        replace: bool,
        all: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.ready || self.preview.is_some() {
            return;
        }
        let (Some(needle), Some(repl), Some(FormField::Multi(body))) = (
            &self.manuscript.find,
            &self.manuscript.replacement,
            self.fields.get("content").cloned(),
        ) else {
            return;
        };
        let needle = needle.read(cx).value();
        let replacement = repl.read(cx).value();
        if needle.is_empty() {
            self.manuscript.notice = "请输入查找内容".into();
            cx.notify();
            return;
        }
        let state = body.read(cx);
        let text = state.value();
        let sel = state.selected_range();
        let n = text.matches(needle.as_ref()).count();
        self.manuscript.notice.clear();
        if n == 0 {
            self.manuscript.notice = "无匹配".into();
        } else if all {
            let new_len = text.len() - n * needle.len() + n.saturating_mul(replacement.len());
            if new_len > 8 * 1024 * 1024 {
                self.manuscript.notice = "替换后文本过大".into();
            } else {
                let updated = text.replace(needle.as_ref(), replacement.as_ref());
                self.before_style();
                self.manuscript
                    .rich
                    .replace_all(&text, &updated, &needle, &replacement);
                self.manuscript.mirror = updated.clone().into();
                body.update(cx, |s, cx| {
                    s.focus(w, cx);
                    s.select_all(w, cx);
                    s.replace(updated, w, cx);
                    s.set_selected_range(0..0, cx);
                });
                self.remember_structural_edit();
                self.paint_styles(cx);
                self.manuscript.notice = format!("已替换 {n} 处");
            }
        } else if replace && text.get(sel.clone()) == Some(needle.as_ref()) {
            body.update(cx, |s, cx| {
                s.focus(w, cx);
                s.replace(replacement, w, cx);
            });
            self.manuscript.notice = "已替换 1 处".into();
        } else if let Some(range) = locate(&text, &needle, sel, back) {
            body.update(cx, |s, cx| {
                s.focus(w, cx);
                s.set_selected_range(range, cx);
            });
            self.reveal_caret(w, cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_wraps_in_repeated_unicode_text() {
        let body = "甲🙂水 乙水";
        let first = locate(body, "水", 0..0, false).unwrap();
        let last = locate(body, "水", first.clone(), false).unwrap();
        assert_ne!(first, last);
        assert_eq!(locate(body, "水", last.clone(), false), Some(first.clone()));
        assert_eq!(locate(body, "水", first.clone(), true), Some(last));
        assert_eq!(&body[first], "水");
        assert!(locate(body, "", 0..0, false).is_none());
        assert!(locate(body, "丙", 0..0, true).is_none());
    }
}
