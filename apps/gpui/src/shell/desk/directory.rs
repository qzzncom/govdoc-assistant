use super::briefs::section;
use super::*;
use gpui_kit::base::A11yDisabledExt as _;

mod library;
mod packages;
mod profiles;
mod skills;
mod trash;

fn glyph(p: Palette, key: &str, kind: &str, size: f32) -> Div {
    let (ink, bg) = match (kind, p.dark) {
        ("library", true) => (0x6edfd0, 0x1c4148),
        ("library", false) => (0x13685d, 0xe0f6f1),
        ("builtins", true) => (0xffcd83, 0x463b32),
        ("builtins", false) => (0x92500d, 0xfff2dc),
        ("notes", true) => (0xcab8ff, 0x3b3559),
        ("notes", false) => (0x623c95, 0xf3edff),
        _ => (p.accent, p.tint),
    };
    line()
        .justify_center()
        .size(px(size))
        .flex_none()
        .rounded_lg()
        .bg(rgb(bg))
        .text_color(rgb(ink))
        .child(icon(key, size * 0.54))
}

pub(super) fn scroller(handle: &ScrollHandle, name: &'static str, view: Div) -> Div {
    div()
        .relative()
        .min_h_0()
        .flex_1()
        .child(
            div()
                .id(name)
                .size_full()
                .overflow_y_scroll()
                .track_scroll(handle)
                .child(view),
        )
        .vertical_scrollbar(handle)
}

fn detail_bar(p: Palette) -> Div {
    line()
        .flex_none()
        .flex_wrap()
        .min_h(px(61.))
        .py_3()
        .px_5()
        .border_b_1()
        .border_color(rgb(p.line))
}
fn label(text: &str) -> Div {
    div()
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .child(text.to_owned())
}
fn hint(p: Palette, icon_name: &str, text: &str) -> Div {
    line()
        .items_start()
        .text_color(rgb(p.muted))
        .child(div().pt(px(2.)).child(icon(icon_name, 16.)))
        .child(caption(p, text.to_owned()).min_w_0().flex_1())
}

impl Desktop {
    pub(in crate::shell) fn focus_directory(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.ready {
            return;
        }
        if self.screen.desk["kind"] != "library" {
            self.office.detail_open = false;
        }
        if let Some(field) = self.fields.get("query") {
            field.focus(w, cx);
        }
        cx.notify();
    }
    pub(in crate::shell) fn save_entry(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let name = if self.screen.page == "organization" {
            "保存单位"
        } else {
            "保存规则"
        };
        if let Some(b) = self.action_named(name) {
            self.send_key(&b.key.clone(), false, w, cx)
        }
    }
    fn guarded(&self, key: &str, name: &str, primary: bool, cx: &Context<Self>) -> Stateful<Div> {
        let id = key.to_owned();
        button(id.clone(), name.to_owned(), primary)
            .on_click(cx.listener(move |this, _, w, cx| this.send_key(&id, true, w, cx)))
    }
    pub(super) fn directory_search(
        &self,
        p: Palette,
        field_label: &str,
        cx: &Context<Self>,
    ) -> Div {
        let mut row = line()
            .gap_1()
            .h(px(37.))
            .px_2()
            .border_1()
            .border_color(rgb(p.line))
            .rounded_lg()
            .bg(rgb(p.canvas))
            .text_color(rgb(p.muted))
            .child(icon("search", 16.));
        if let Some(FormField::Single(input)) = self.fields.get("query") {
            row = row.child(
                Input::new(input)
                    .aria_label(field_label.to_owned())
                    .appearance(false)
                    .flex_1()
                    .min_w_0()
                    .text_size(px(14.))
                    .text_color(rgb(p.ink))
                    .disabled(!self.ready),
            );
            if !self.text_value("query", cx).is_empty() {
                row = row.child(
                    tool(p, "clear-filter", "清除搜索", "cross")
                        .size(px(26.))
                        .on_click(cx.listener(|this, _, w, cx| {
                            if !this.ready {
                                return;
                            }
                            if this.screen.desk["kind"] == "library"
                                && !string(&this.screen.desk, "query").is_empty()
                            {
                                this.navigate("knowledge", w, cx);
                            } else if let Some(field) = this.fields.get("query") {
                                field.set_value(String::new(), w, cx);
                                field.focus(w, cx);
                                cx.notify();
                            }
                        })),
                )
            }
        }
        row
    }
    fn skill_tabs(&self, p: Palette, cx: &Context<Self>) -> Div {
        let d = &self.screen.desk;
        let mut tabs = line().flex_wrap().gap_2();
        for (tab, key) in items(d, "tabs").iter().zip(["learning", "pen", "history"]) {
            let title = string(tab, "label");
            let count = num(tab, "count");
            let active = tab["active"] == true;
            let id = string(tab, "key").to_owned();
            tabs = tabs.child(
                chip(p, &id, title, active)
                    .aria_label(format!(
                        "{}{title}，{count} 条",
                        if active { "已选，" } else { "" }
                    ))
                    .child(icon(key, 16.))
                    .child(div().text_size(px(12.)).child(count.to_string()))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        if !active {
                            this.send_key(&id, true, w, cx);
                        }
                    })),
            )
        }
        tabs = tabs.child(div().flex_1());
        if d["detail"]["new"] == true || self.dirty(cx) {
            tabs = tabs.child(caption(p, "请先保存规则")).child(
                button(
                    "import-skill-packages-disabled".into(),
                    "导入技能包".into(),
                    false,
                )
                .aria_label("导入技能包，请先保存规则")
                .opacity(0.48)
                .cursor_default()
                .tab_stop(false)
                .a11y_disabled(true),
            );
        } else {
            tabs = tabs.child(self.named("导入技能包", cx));
        }
        if d["detail"]["new"] == true {
            tabs = tabs.child(self.guarded(string(d, "tabsBack"), "取消新建", false, cx))
        } else {
            tabs = tabs.child(
                self.guarded(string(d, "add"), "新建规则", true, cx)
                    .child(icon("plus", 16.)),
            )
        }
        surface(p).p_3().px_4().child(tabs)
    }

    fn entry_row(&self, p: Palette, item: &Value, cx: &Context<Self>) -> Stateful<Div> {
        let d = &self.screen.desk;
        let active = item["active"] == true;
        let name = string(item, "title");
        let id = string(item, "key").to_owned();
        let mut sub = string(item, "subtitle").replace(['\r', '\n'], " ");
        let marker = match string(d, "kind") {
            "library" => {
                if !string(item, "pos").is_empty() {
                    sub = format!(
                        "第 {} 段  ·  {}",
                        string(item, "pos"),
                        string(item, "excerpt")
                    );
                } else if item["old"] == true {
                    sub = "旧版资料快照".into();
                } else {
                    let path = std::path::Path::new(string(item, "path"));
                    sub = path
                        .parent()
                        .and_then(|p| p.file_name())
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                }
                library::file_tile(p, name)
            }
            "skills" => {
                let scope = string(d, "scope");
                glyph(
                    p,
                    match scope {
                        "custom" => "pen",
                        "notes" => "history",
                        _ => "book",
                    },
                    scope,
                    34.,
                )
            }
            _ => glyph(p, "organization", "organizations", 34.),
        };
        control(
            id.clone(),
            format!("{}{}，{sub}", if active { "已选，" } else { "查看" }, name),
        )
        .flex()
        .min_w_0()
        .flex_none()
        .items_center()
        .gap_3()
        .px_3()
        .py_3()
        .rounded_lg()
        .border_1()
        .border_color(rgb(if active { p.accent } else { p.paper }))
        .when(active, |s| s.bg(rgb(p.tint)))
        .when(!active, |s| s.hover(move |s| s.bg(rgb(p.canvas))))
        .child(marker)
        .child(
            stack()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .line_height(px(22.))
                        .line_clamp(2)
                        .font_weight(FontWeight::MEDIUM)
                        .when(active, |s| s.text_color(rgb(p.accent)))
                        .child(name.to_owned()),
                )
                .child(caption(p, sub).truncate()),
        )
        .when(active, |s| {
            s.child(div().text_color(rgb(p.accent)).child(icon("next", 15.)))
        })
        .on_click(cx.listener(move |this, _, w, cx| {
            if active {
                this.office.detail_open = true;
                cx.notify();
            } else {
                this.send_key(&id, true, w, cx);
            }
        }))
    }

    fn directory_list(&self, p: Palette, wide: bool, cx: &Context<Self>) -> Div {
        let d = &self.screen.desk;
        let org = d["kind"] == "organizations";
        let library = d["kind"] == "library";
        let rows = items(d, "rows");
        let query = if library {
            String::new()
        } else {
            self.text_value("query", cx).trim().to_lowercase()
        };
        let matches = rows
            .iter()
            .filter(|row| {
                query.is_empty()
                    || ["title", "subtitle", "filter"]
                        .iter()
                        .any(|k| string(row, k).to_lowercase().contains(&query))
            })
            .collect::<Vec<_>>();
        let mut panel = stack().h_full().gap_0();
        if library {
            panel = panel.child(self.library_list_heading(p, cx))
        } else {
            if org {
                let mut head = detail_bar(p)
                    .px_4()
                    .child(section(p, "organization", "单位名录"))
                    .child(badge(p, rows.len().to_string()))
                    .child(div().flex_1());
                if d["detail"]["new"] != true {
                    head = head.child(
                        self.guarded(string(d, "add"), "新增单位", false, cx)
                            .child(icon("plus", 15.)),
                    )
                } else if !rows.is_empty() {
                    head = head.child(self.guarded(string(d, "tabsBack"), "取消新增", false, cx));
                }
                panel = panel.child(head)
            }
            let title = if org {
                "搜索单位全称、简称或地区"
            } else {
                "筛选当前分类"
            };
            panel = panel.child(
                div()
                    .p_3()
                    .pb_1()
                    .flex_none()
                    .child(self.directory_search(p, title, cx)),
            );
        }
        let mut list = stack().p_2().gap_1();
        if !query.is_empty() && !matches.is_empty() {
            list = list.child(
                caption(p, format!("找到 {} 条", matches.len()))
                    .px_2()
                    .py_1(),
            )
        }
        if !wide && !self.office.detail_open && (d["detail"]["new"] == true || self.dirty(cx)) {
            list = list.child(
                chip(p, "resume-entry", "继续编辑", false)
                    .child(icon("pen", 16.))
                    .text_color(rgb(p.accent))
                    .bg(rgb(p.tint))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.office.detail_open = true;
                        cx.notify()
                    })),
            )
        }
        if matches.is_empty() {
            list = list.child(if !query.is_empty() {
                empty(
                    p,
                    "search",
                    "没有匹配的条目",
                    "试试更短的关键词，或清除筛选。",
                )
            } else if org {
                empty(
                    p,
                    "organization",
                    "还没有保存单位",
                    "填写单位全称并保存，之后可在新建公文时直接选用。",
                )
            } else if d["scope"] == "notes" {
                empty(
                    p,
                    "history",
                    "暂无改稿理由",
                    "在文稿工作区保存版本时填写修改理由，这里会列出最近 15 条。",
                )
            } else {
                empty(
                    p,
                    "pen",
                    "还没有自定义规则",
                    "把常用的行文要求整理成规则，供起草时选择。",
                )
            })
        } else {
            for item in matches {
                list = list.child(self.entry_row(p, item, cx))
            }
        }
        panel = panel.child(scroller(&self.office.side, "directory-list", list));
        if library && (!string(d, "prev").is_empty() || !string(d, "next").is_empty()) {
            panel = panel.child(self.library_pages(p, false, cx))
        }
        panel
    }
    pub(in crate::shell) fn directory_view(
        &self,
        width: f32,
        height: f32,
        cx: &Context<Self>,
    ) -> Div {
        let d = &self.screen.desk;
        let p = palette(cx);
        if d["kind"] == "skills" && d["scope"] == "import" {
            return self.skill_import_view(p, height, cx);
        }
        let wide = width >= 820.;
        let library = d["kind"] == "library";
        let org = d["kind"] == "organizations";
        let shelf = items(d, "rows");
        let mut page = stack().w_full().max_w(px(1480.)).mx_auto().gap_3();
        if library {
            page = page.child(self.library_bar(p, width, cx));
            if shelf.is_empty() {
                return page.child(self.blank_library(p, width, height, cx));
            }
        } else if !org {
            page = page.child(self.skill_tabs(p, cx));
        }
        let folder_line = library && !string(d, "folder").is_empty();
        let h = (height
            - if org {
                0.
            } else if folder_line {
                119.
            } else {
                75.
            })
        .max(410.);
        let show_detail = wide || self.office.detail_open;
        let mut content = surface(p)
            .p_0()
            .gap_0()
            .h(px(h))
            .overflow_hidden()
            .flex_row();
        if wide || !show_detail {
            content = content.child(
                self.directory_list(p, wide, cx)
                    .when(wide, |s| {
                        s.flex_none()
                            .w(px((width * 0.35).clamp(304., 450.)))
                            .border_r_1()
                            .border_color(rgb(p.line))
                    })
                    .when(!wide, |s| s.flex_1()),
            )
        }
        if show_detail {
            let mut detail = stack().gap_0().flex_1().h_full().min_h_0();
            if !wide {
                detail = detail.child(
                    line()
                        .p_2()
                        .flex_none()
                        .border_b_1()
                        .border_color(rgb(p.line))
                        .child(
                            chip(p, "back-to-entries", "返回列表", false)
                                .child(icon("prev", 15.))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.office.detail_open = false;
                                    cx.notify()
                                })),
                        )
                        .when(self.dirty(cx), |b| b.child(caption(p, "修改尚未保存"))),
                );
            }
            let area = if library {
                self.source_view(p, cx)
            } else if org {
                self.org_view(p, h, cx)
            } else {
                self.skill_view(p, h, cx)
            };
            content = content.child(detail.child(area.min_h_0().flex_1()))
        }
        page.child(content)
    }
}
