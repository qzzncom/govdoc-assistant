use super::*;
use gpui_kit::component::{
    Disableable, Icon,
    button::Button,
    menu::{DropdownMenu, PopupMenuItem},
};

pub(super) fn sidebar_width(compact: bool) -> f32 {
    if compact { 80. } else { 224. }
}

pub(super) fn icon(key: &str, size: f32) -> Icon {
    Icon::default().path(format!("qzzn/{key}")).size(px(size))
}
fn muted(cx: &App, t: impl Into<SharedString>) -> gpui_kit::Div {
    div()
        .text_size(px(14.))
        .text_color(rgb(palette(cx).muted))
        .child(t.into())
}
struct Panel<'a> {
    spec: Option<&'a Block>,
    items: Vec<&'a Block>,
}
impl Panel<'_> {
    fn style(&self) -> &str {
        self.spec.map_or("", |s| s.presentation.as_str())
    }
    fn row(&self) -> &str {
        self.spec.map_or("", |s| s.row.as_str())
    }
    fn name(&self) -> &str {
        self.spec.map_or("", |s| s.label.as_str())
    }
}
impl Desktop {
    pub(super) fn picker(&self, b: &Block, cx: &Context<Self>) -> gpui_kit::AnyElement {
        let options = b.choices.clone();
        let current = self.choices.get(&b.key).cloned().unwrap_or_default();
        let name = options
            .iter()
            .find(|o| o.value == current)
            .map(|o| o.label.clone())
            .unwrap_or_else(|| {
                if options.is_empty() {
                    "暂无可选项".into()
                } else {
                    "请选择".into()
                }
            });
        let field = b.key.clone();
        let owner = cx.weak_entity();
        let trigger = Button::new(SharedString::from(format!("pick-{field}")))
            .accessibility_label(format!("{}，{}", b.label, name))
            .label(name)
            .dropdown_caret(true)
            .h(px(37.))
            .w_full()
            .disabled(!self.ready || options.is_empty());
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .child(b.label.clone()),
            )
            .child(trigger.dropdown_menu(move |mut menu, _, _| {
                menu = menu.scrollable(true);
                for opt in &options {
                    let value = opt.value.clone();
                    let key = field.clone();
                    let target = owner.clone();
                    menu = menu.item(
                        PopupMenuItem::new(opt.label.clone())
                            .checked(current == value)
                            .on_click(move |_, _, cx| {
                                let _ = target.update(cx, |this, cx| {
                                    if key == "auth" || key == "scope" {
                                        this.office.model_catalog.clear();
                                    }
                                    this.choices.insert(key.clone(), value.clone());
                                    cx.notify();
                                });
                            }),
                    );
                }
                menu
            }))
            .into_any_element()
    }
    pub(super) fn action_view(&self, b: &Block, cx: &Context<Self>) -> gpui_kit::AnyElement {
        let pal = palette(cx);
        let key = b.key.clone();
        let label = b.label.clone();
        let mode = b.presentation.clone();
        if matches!(
            mode.as_str(),
            "select-files" | "select-library-directory" | "select-skill-packages" | "export-folder"
        ) {
            return button(key.clone(), label, b.primary)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.choose_paths(&key, &mode, window, cx)
                }))
                .into_any_element();
        }
        if mode == "confirm" {
            return button(key.clone(), label.clone(), b.primary)
                .on_click(cx.listener(move |this, _, window, cx| {
                    if !this.ready {
                        return;
                    }
                    use gpui_kit::{PromptButton, PromptLevel};
                    let result = window.prompt(
                        PromptLevel::Warning,
                        &format!("确定{}？", label),
                        (label == "取消关联")
                            .then_some("只清除扫描目录设置，保留知识库索引和原文件。"),
                        &[
                            PromptButton::Cancel("取消".into()),
                            PromptButton::Other("确定".into()),
                        ],
                        cx,
                    );
                    let id = this.screen.id.clone();
                    let key = key.clone();
                    cx.spawn_in(window, async move |view, cx| {
                        if matches!(result.await, Ok(1)) {
                            let _ = view.update_in(cx, |this, window, cx| {
                                if this.ready && this.screen.id == id {
                                    let values = this.values(window, cx);
                                    this.request(
                                        json!({"screen":id,"action":key,"values":values}),
                                        cx,
                                    );
                                    cx.notify();
                                }
                            });
                        }
                    })
                    .detach();
                }))
                .into_any_element();
        }
        let leaves_page = b.presentation == "leave"
            || (matches!(
                self.screen.page.as_str(),
                "home" | "meetings" | "settings" | "learning" | "workspace"
            ) && b.presentation == "list")
            || (self.screen.page == "meetings" && b.label == "新建会议")
            || (self.screen.desk["kind"] == "editor" && b.label == "本地核查");
        let click = cx.listener(move |this: &mut Self, _, w, cx| {
            if this.ready && this.recording.is_none() {
                let values = this.values(w, cx);
                let request = json!({"screen":this.screen.id,"action":key,"values":values});
                if leaves_page {
                    this.leave(Some(request), w, cx);
                } else {
                    this.request(request, cx);
                }
                cx.notify();
            }
        });
        match b.presentation.as_str() {
            "feature" | "service" | "tile" | "list" => {
                let feature = b.presentation == "feature";
                let list = b.presentation == "list";
                control(b.key.clone(), b.label.clone())
                    .flex()
                    .items_center()
                    .gap_3()
                    .min_w_0()
                    .w_full()
                    .cursor_pointer()
                    .rounded_lg()
                    .bg(rgb(pal.paper))
                    .when(!list, |d| {
                        d.border_1()
                            .border_color(rgb(if b.primary { 0xb6cce7 } else { pal.line }))
                    })
                    .when(list, |d| d.border_b_1().border_color(rgb(pal.line)))
                    .px(if feature { px(22.) } else { px(12.) })
                    .py(if feature { px(24.) } else { px(12.) })
                    .when(b.primary && feature, |d| d.bg(rgb(pal.tint)))
                    .when(feature, |d| d.min_h(px(112.)))
                    .hover(move |d| d.bg(rgb(pal.tint)))
                    .child(
                        div()
                            .flex_none()
                            .size(px(if feature { 44. } else { 32. }))
                            .rounded_lg()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(rgb(pal.tint))
                            .text_color(rgb(pal.accent))
                            .child(icon(&b.icon, if feature { 23. } else { 17. })),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .child(
                                div()
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .text_size(px(if feature { 21. } else { 16. }))
                                    .child(label),
                            )
                            .when(!b.detail.is_empty(), |d| {
                                d.child(muted(cx, b.detail.clone()))
                            }),
                    )
                    .child(
                        div()
                            .text_color(rgb(pal.muted))
                            .child(icon(if list { "next" } else { "arrow" }, 16.)),
                    )
                    .on_click(click)
                    .into_any_element()
            }
            "header-link" | "link" => div()
                .flex()
                .gap_1()
                .items_center()
                .id(SharedString::from(b.key.clone()))
                .role(gpui_kit::Role::Button)
                .aria_label(label.clone())
                .focusable()
                .tab_stop(true)
                .min_h(px(28.))
                .cursor_pointer()
                .text_sm()
                .text_color(rgb(pal.accent))
                .hover(|s| s.underline())
                .child(label)
                .child(icon("arrow", 14.))
                .on_click(click)
                .into_any_element(),
            _ => button(b.key.clone(), label, b.primary)
                .on_click(click)
                .into_any_element(),
        }
    }
    fn panel_contents(
        &self,
        p: &Panel,
        wide: bool,
        paper_width: f32,
        cx: &Context<Self>,
    ) -> gpui_kit::Div {
        let pal = palette(cx);
        let launch = p.style() == "launch";
        let mut panel = if launch {
            div().min_w_0().flex().flex_col().gap_3()
        } else {
            surface(palette(cx))
        };
        if matches!(p.style(), "paper" | "inspector") {
            panel = panel.p(px(if p.style() == "inspector" { 16. } else { 22. }));
        }
        if p.style() == "empty" {
            panel = panel.items_center().justify_center().min_h(px(260.)).child(
                div()
                    .rounded_xl()
                    .p_3()
                    .bg(rgb(pal.tint))
                    .text_color(rgb(pal.accent))
                    .child(icon("folder", 32.)),
            );
        }
        let header = p.items.iter().find(|b| b.presentation == "header-link");
        if !p.name().is_empty() && !matches!(p.style(), "inspector" | "paper") {
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(p.style() != "empty", |d| {
                        let key = match p.name() {
                            "写作任务" => "task",
                            "本次写作素材" => "book",
                            "起草方式" => "controls",
                            "按标题检索" | "搜索资料" => "search",
                            "模型服务" => "layers",
                            "模型分工" => "controls",
                            "键盘快捷键" => "tips",
                            "脱敏预览" => "eye",
                            "本次调用" | "软件许可" => "lock",
                            "自定义写作规则" => "pen",
                            "内置写作技能" => "book",
                            "近期会议" => "calendar",
                            "会议记录" => "mic",
                            "文档读取与导出" => "document",
                            "本机转写 · Qwen3-ASR 1.7B" => "mic",
                            "数据与许可" => "lock",
                            "最近导入" | "文稿列表" => "folder",
                            "发送内容" => "document",
                            "最近调用记录" => "history",
                            _ => p
                                .spec
                                .filter(|b| !b.icon.is_empty())
                                .map_or(self.screen.page.as_str(), |b| b.icon.as_str()),
                        };
                        d.child(div().text_color(rgb(pal.accent)).child(icon(key, 19.)))
                    })
                    .child(
                        div()
                            .when(p.style() != "empty", |d| d.flex_1())
                            .child(heading(p.name().to_owned())),
                    )
                    .when_some(header, |d, b| d.child(self.block(b, cx))),
            );
        }
        if p.style() == "services" {
            panel = panel.child(muted(cx, "访问写作资源，或手动检查新版。"));
        }
        if p.row() == "home-work" && wide {
            panel = panel.min_h(px(214.));
        }
        let mut i = 0;
        while i < p.items.len() {
            let b = p.items[i];
            if b.kind == "paper" && self.screen.draft_id.is_some() {
                let mut toolbar = div().flex().flex_wrap().items_center().gap_2().child(
                    div()
                        .min_w(px(130.))
                        .flex_1()
                        .child(heading(p.name().to_owned())),
                );
                if let Some(preview) = &self.preview {
                    toolbar = toolbar.child(
                        button("edit-content".into(), "选段提意见或直接改稿".into(), false)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.preview = None;
                                this.inspector_tab = "意见".into();
                                cx.notify();
                            })),
                    );
                    let width = (paper_width - 60.).max(280.);
                    panel = panel.child(toolbar).child(
                        div()
                            .bg(rgb(0xe8edf2))
                            .p_2()
                            .rounded_md()
                            .child(preview.render(width, cx)),
                    );
                } else {
                    if let Some(field) = self.fields.get(&b.key) {
                        let undo = field.clone();
                        let redo = field.clone();
                        toolbar = toolbar
                            .child(button("undo".into(), "撤销".into(), false).on_click(
                                cx.listener(move |this, _, w, cx| {
                                    if !this.ready {
                                        return;
                                    }
                                    undo.focus(w, cx);
                                    w.dispatch_action(
                                        Box::new(gpui_kit::component::input::Undo),
                                        cx,
                                    );
                                }),
                            ))
                            .child(button("redo".into(), "重做".into(), false).on_click(
                                cx.listener(move |this, _, w, cx| {
                                    if !this.ready {
                                        return;
                                    }
                                    redo.focus(w, cx);
                                    w.dispatch_action(
                                        Box::new(gpui_kit::component::input::Redo),
                                        cx,
                                    );
                                }),
                            ));
                    }
                    if let Some(action) = self
                        .screen
                        .blocks
                        .iter()
                        .find(|b| b.kind == "action" && b.label == "预览排版")
                    {
                        toolbar = toolbar.child(self.block(action, cx));
                    }
                    panel = panel.child(toolbar);
                    if self
                        .fields
                        .get(&b.key)
                        .is_some_and(|f| f.value(cx).as_ref() != b.value)
                    {
                        panel = panel.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .child(muted(cx, "正文有改动，尚未保存为新版本。")),
                                )
                                .child(
                                    button("go-save".into(), "填写修改理由".into(), true).on_click(
                                        cx.listener(|this, _, w, cx| {
                                            this.inspector_tab = "改动".into();
                                            this.inspector_visible = Some(true);
                                            this.narrow_inspector = true;
                                            if let Some(reason) = this.fields.get("reason") {
                                                reason.focus(w, cx);
                                            }
                                            cx.notify();
                                        }),
                                    ),
                                ),
                        );
                    }
                    panel = panel.child(self.block(b, cx));
                }
                i += 1;
                continue;
            }
            if b.kind == "audit" || b.kind == "keystroke" || b.presentation == "list" {
                let mut records = div().min_w_0().flex().flex_col().gap_1();
                while let Some(entry) = p.items.get(i) {
                    if entry.kind != b.kind
                        || (entry.kind == "action" && entry.presentation != "list")
                    {
                        break;
                    }
                    records = records.child(self.block(entry, cx));
                    i += 1;
                }
                panel = panel.child(records);
                continue;
            }
            if b.key == "query" && p.items.get(i + 1).is_some_and(|n| n.kind == "action") {
                if let Some(FormField::Single(field)) = self.fields.get(&b.key) {
                    panel = panel.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon("search", 18.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(field).aria_label(b.label.clone())),
                            )
                            .child(self.block(p.items[i + 1], cx)),
                    );
                    i += 2;
                    continue;
                }
            }
            i += 1;
            if b.presentation == "header-link" {
                continue;
            }
            if b.kind == "action" || b.kind == "record" {
                let cards = ["feature", "service", "tile"].contains(&b.presentation.as_str());
                let mut count = 0;
                let mut row = div()
                    .flex()
                    .gap_2()
                    .when(p.name() == "起草方式", |d| d.flex_col())
                    .when(!cards, |d| d.flex_wrap())
                    .when(cards && !wide, |d| d.flex_col());
                let mut next = b;
                loop {
                    let e = self.block(next, cx);
                    row = if cards {
                        row.child(div().min_w_0().flex_1().child(e))
                    } else {
                        row.child(e)
                    };
                    count += 1;
                    if b.presentation == "tile" && count >= if wide { 2 } else { 1 } {
                        break;
                    }
                    if i >= p.items.len() {
                        break;
                    }
                    let n = p.items[i];
                    if !(n.kind == "action" || n.kind == "record")
                        || n.presentation != b.presentation
                    {
                        break;
                    }
                    i += 1;
                    next = n;
                }
                panel = panel.child(row);
            } else if wide
                && matches!(b.kind.as_str(), "field" | "choice" | "secret")
                && i < p.items.len()
                && matches!(p.items[i].kind.as_str(), "field" | "choice" | "secret")
            {
                panel = panel.child(
                    div()
                        .flex()
                        .gap_4()
                        .child(div().min_w_0().flex_1().child(self.block(b, cx)))
                        .child(div().min_w_0().flex_1().child(self.block(p.items[i], cx))),
                );
                i += 1;
            } else {
                panel = panel.child(self.block(b, cx));
            }
        }
        panel
    }
    fn inspector(&self, tabs: &[Panel], cx: &Context<Self>) -> gpui_kit::Div {
        let selected = tabs
            .iter()
            .find(|p| p.name() == self.inspector_tab)
            .unwrap_or(&tabs[0]);
        let pal = palette(cx);
        let mut bar = div().flex().gap_1().p_1().rounded_lg().bg(rgb(pal.tint));
        for tab in tabs {
            let name = tab.name().to_owned();
            bar = bar.child(
                control(format!("tab-{name}"), name.clone())
                    .aria_selected(tab.name() == selected.name())
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .justify_center()
                    .rounded_md()
                    .h(px(32.))
                    .text_size(px(14.))
                    .text_color(rgb(pal.muted))
                    .hover(move |s| s.text_color(rgb(pal.accent)))
                    .when(tab.name() == selected.name(), |d| {
                        d.bg(rgb(pal.paper))
                            .shadow_sm()
                            .text_color(rgb(pal.accent))
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    })
                    .child(name.clone())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.inspector_tab = name.clone();
                        cx.notify();
                    })),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icon("filecheck", 18.))
                    .child(heading("审阅面板")),
            )
            .child(bar)
            .child(self.panel_contents(selected, false, 0., cx))
    }
    pub(super) fn page_contents(&self, available: f32, cx: &Context<Self>) -> gpui_kit::Div {
        if matches!(self.screen.page.as_str(), "home" | "assignment")
            && self.fields.contains_key("message")
        {
            return self.dashboard(available, cx);
        }
        let mut panels = Vec::new();
        let mut current = Panel {
            spec: None,
            items: Vec::new(),
        };
        for block in &self.screen.blocks {
            if block.kind == "panel" {
                if current.spec.is_some() || !current.items.is_empty() {
                    panels.push(current);
                }
                current = Panel {
                    spec: Some(block),
                    items: Vec::new(),
                };
            } else {
                current.items.push(block);
            }
        }
        if current.spec.is_some() || !current.items.is_empty() {
            panels.push(current);
        }
        let mut body = div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .max_w(px(
                if self.screen.draft_id.is_some()
                    || matches!(self.screen.page.as_str(), "new" | "meetings" | "learning")
                {
                    1330.
                } else {
                    1110.
                },
            ))
            .mx_auto();
        if self.screen.page == "new"
            && panels.len() == 3
            && panels[0].name() == "写作任务"
            && available >= 920.
        {
            let width = available.min(1330.);
            let side = (width * 0.34).clamp(335., 440.);
            return body.child(
                div()
                    .flex()
                    .items_start()
                    .gap_5()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_5()
                            .child(self.panel_contents(&panels[0], true, width - side - 20., cx))
                            .child(self.panel_contents(&panels[1], false, width - side - 20., cx)),
                    )
                    .child(
                        div()
                            .w(px(side))
                            .flex_none()
                            .child(self.panel_contents(&panels[2], false, side, cx)),
                    ),
            );
        }
        let main_name = self
            .titles
            .get(&self.screen.page)
            .map(|t| t[0].as_str())
            .unwrap_or_default();
        if !self.screen.title.is_empty()
            && self.screen.title != main_name
            && self.screen.page != "home"
            && self.screen.title != "填写任务简报"
            && self.screen.draft_id.is_none()
        {
            body = body.child(heading(self.screen.title.clone()));
        }
        let mut i = 0;
        while i < panels.len() {
            let p = &panels[i];
            i += 1;
            if p.row().is_empty() {
                body = body.child(self.panel_contents(p, available > 660., available, cx));
                continue;
            }
            let start = i - 1;
            while i < panels.len() && panels[i].row() == p.row() {
                i += 1;
            }
            let horizontal = available
                >= match p.row() {
                    "editor" => 840.,
                    "library" | "models" | "guide" | "guide-next" | "privacy" | "tools"
                    | "prompt" => 790.,
                    _ => 900.,
                };
            let editor = p.row() == "editor";
            let inspector_visible = if horizontal {
                self.inspector_visible.unwrap_or(true)
            } else {
                self.narrow_inspector
            };
            if editor {
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(heading(self.screen.title.clone())),
                        )
                        .child(
                            button(
                                "toggle-inspector".into(),
                                (if inspector_visible {
                                    if horizontal {
                                        "收起审阅面板"
                                    } else {
                                        "返回正文"
                                    }
                                } else {
                                    "打开审阅面板"
                                })
                                .into(),
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if horizontal {
                                        this.inspector_visible = Some(!inspector_visible);
                                    } else {
                                        this.narrow_inspector = !inspector_visible;
                                    }
                                    cx.notify();
                                },
                            )),
                        ),
                );
            }
            let mut row = div()
                .flex()
                .gap_4()
                .items_start()
                .when(!horizontal, |d| d.flex_col());
            let mut j = start;
            while j < i {
                let part = &panels[j];
                let (panel, side) = if part.style() == "inspector" {
                    let pane = self.inspector(&panels[j..i], cx);
                    j = i;
                    (pane, true)
                } else {
                    j += 1;
                    (
                        self.panel_contents(
                            part,
                            (part.style() == "lead" || p.row() == "home-work")
                                && (available > 900. || (!horizontal && available > 650.)),
                            available.min(1330.)
                                - if horizontal && inspector_visible {
                                    (available * 0.32).clamp(300., 420.) + 16.
                                } else {
                                    0.
                                },
                            cx,
                        ),
                        part.style() == "aside" || (p.row() == "home-work" && j > start + 1),
                    )
                };
                if editor
                    && ((side && !inspector_visible) || (!side && inspector_visible && !horizontal))
                {
                    continue;
                }
                row = row.child(
                    div()
                        .min_w_0()
                        .when(horizontal && !side, |d| d.flex_1())
                        .when(horizontal && side, |d| {
                            d.flex_none()
                                .w(px((available.min(1330.) * 0.32).clamp(315., 420.)))
                        })
                        .when(!horizontal, |d| d.w_full())
                        .child(panel),
                );
            }
            body = body.child(row);
        }
        body
    }
}
