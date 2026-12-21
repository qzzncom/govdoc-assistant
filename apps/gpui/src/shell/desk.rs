use super::layout::icon;
use super::*;
use gpui_kit::{Div, FontWeight, HighlightStyle, ScrollHandle, Stateful, StyledText};
use std::collections::HashSet;

mod accounts;
mod briefs;
mod compare;
mod conference;
mod directory;
mod editor;
mod help;
mod outgoing;
mod privacy;
mod proof;
mod revisions;
mod tools;
mod trash;

#[derive(Default)]
pub(super) struct Office {
    pub(super) model_catalog: Vec<String>,
    preview_input: Option<(SharedString, SharedString)>,
    paper: ScrollHandle,
    pub(super) side: ScrollHandle,
    checked: HashSet<usize>,
    trash_page: usize,
    expanded_source: Option<String>,
    pub(super) mark: Option<usize>,
    pub(super) tab: usize,
    pub(super) method: usize,
    zoom: i32,
    proof_list: bool,
    only_changes: bool,
    detail_open: bool,
}
impl Office {
    pub(super) fn reset(&mut self, previous: &Screen, screen: &Screen) {
        let d = &screen.desk;
        if d["identity"].is_string() && previous.desk["identity"] == d["identity"] {
            if previous.desk["kind"] == "confirm-review" && !string(d, "advice").is_empty() {
                self.tab = 2;
                self.proof_list = true;
                self.side = ScrollHandle::new();
            }
            return;
        }
        let zoom = self.zoom;
        let keep_trash = d["kind"] == "trash" && previous.desk["kind"] == "trash";
        let catalog = matches!(
            d["kind"].as_str(),
            Some("library" | "skills" | "organizations")
        );
        let side = if catalog
            && d["kind"] == previous.desk["kind"]
            && d["scope"] == previous.desk["scope"]
            && d["focus"] == true
        {
            self.side.clone()
        } else {
            ScrollHandle::new()
        };
        *self = Self {
            zoom,
            side,
            detail_open: d["focus"] == true
                || (d["kind"] == "organizations" && d["detail"]["new"] == true),
            method: num(d, "method").min(2),
            trash_page: if keep_trash { self.trash_page } else { 0 },
            tab: if keep_trash {
                self.tab
            } else if d["kind"] == "conference" {
                2
            } else if d["kind"] == "brief" {
                num(d, "tab").min(3)
            } else if !string(d, "advice").is_empty() {
                2
            } else {
                0
            },
            proof_list: true,
            ..Self::default()
        };
    }
}
fn string<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn items<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v[k].as_array().map_or(&[], Vec::as_slice)
}
fn num(v: &Value, k: &str) -> usize {
    v[k].as_u64().unwrap_or_default() as usize
}
fn line() -> Div {
    div().flex().items_center().min_w_0().gap_2()
}
fn stack() -> Div {
    div().flex().flex_col().min_w_0().gap_3()
}
fn caption(p: Palette, t: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(rgb(p.muted))
        .child(t.into())
}
fn badge(p: Palette, t: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .rounded_md()
        .px_2()
        .py_1()
        .bg(rgb(p.tint))
        .text_color(rgb(p.accent))
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .child(t.into())
}
fn tool(p: Palette, id: &str, label: &str, glyph: &str) -> Stateful<Div> {
    control(id.to_string(), label.to_string())
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(32.))
        .rounded_md()
        .text_color(rgb(p.muted))
        .hover(move |s| s.bg(rgb(p.tint)).text_color(rgb(p.accent)))
        .child(icon(glyph, 17.))
}
fn chip(p: Palette, id: &str, label: &str, active: bool) -> Stateful<Div> {
    control(id.to_string(), label.to_string())
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .min_h(px(32.))
        .rounded_md()
        .px_2()
        .text_size(px(14.))
        .text_color(rgb(if active { p.accent } else { p.muted }))
        .when(active, |b| {
            b.bg(rgb(p.tint)).font_weight(FontWeight::SEMIBOLD)
        })
        .hover(move |s| s.bg(rgb(p.tint)))
        .child(label.to_string())
}
fn empty(p: Palette, glyph: &str, title: &str, detail: &str) -> Div {
    stack()
        .items_center()
        .justify_center()
        .gap_2()
        .py_6()
        .px_3()
        .child(
            line()
                .size(px(44.))
                .justify_center()
                .rounded_xl()
                .bg(rgb(p.tint))
                .text_color(rgb(p.accent))
                .child(icon(glyph, 23.)),
        )
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .child(title.to_string()),
        )
        .child(caption(p, detail.to_string()).text_center())
}
fn divider(p: Palette) -> Div {
    div()
        .flex_none()
        .w(px(1.))
        .h(px(20.))
        .mx_1()
        .bg(rgb(p.line))
}
impl Desktop {
    fn send_key(&mut self, key: &str, leave: bool, w: &mut Window, cx: &mut Context<Self>) {
        if !self.ready || self.recording.is_some() || key.is_empty() {
            return;
        }
        let values = self.values(w, cx);
        let request = json!({"screen":self.screen.id,"action":key,"values":values});
        if leave {
            self.leave(Some(request), w, cx);
        } else {
            self.request(request, cx);
        }
        cx.notify();
    }
    fn command(&self, key: &str, label: &str, primary: bool, cx: &Context<Self>) -> Stateful<Div> {
        let key = key.to_owned();
        button(key.clone(), label.to_owned(), primary)
            .on_click(cx.listener(move |this, _, w, cx| this.send_key(&key, false, w, cx)))
    }
    fn action_named(&self, label: &str) -> Option<&Block> {
        self.screen
            .blocks
            .iter()
            .find(|b| b.kind == "action" && b.label == label)
    }
    fn named(&self, label: &str, cx: &Context<Self>) -> gpui_kit::AnyElement {
        self.action_named(label)
            .map(|b| self.action_view(b, cx))
            .unwrap_or_else(|| div().into_any_element())
    }
    fn document_delete(&self, key: &str, title: &str, cx: &Context<Self>) -> Stateful<Div> {
        use gpui_kit::{PromptButton, PromptLevel};
        let p = palette(cx);
        let red = if p.dark { 0xffaba5 } else { 0xb12d27 };
        let hover = if p.dark { 0x492f38 } else { 0xffefed };
        let key = key.to_owned();
        let question = format!("将“{title}”移入回收站？");
        control(key.clone(), format!("移入回收站 {title}"))
            .flex().flex_none().items_center().justify_center().gap_1()
            .h(px(32.)).px_2().rounded_md().text_size(px(14.))
            .text_color(rgb(p.muted))
            .hover(move |b| b.text_color(rgb(red)).bg(rgb(hover)))
            .child(icon("trash", 15.))
            .child("删除")
            .on_click(cx.listener(move |this, _, window, cx| {
                if !this.ready || this.confirming || this.recording.is_some() || key.is_empty() {
                    return;
                }
                let detail = if this.screen.draft_id.is_some() && this.dirty(cx) {
                    "当前正文将保留为临时稿，可从左侧「回收站」还原。未提交的意见、修改理由和排版设置将丢失。"
                } else {
                    "文稿、历史版本、临时稿和批注都可以从左侧「回收站」还原。原始文件和导出的文稿会保留。"
                };
                this.confirming = true;
                let answer = window.prompt(PromptLevel::Warning, &question, Some(detail), &[
                    PromptButton::Cancel("取消".into()),
                    PromptButton::Other("移入回收站".into()),
                ], cx);
                let screen = this.screen.id.clone();
                let key = key.clone();
                cx.spawn_in(window, async move |view, cx| {
                    let confirmed = matches!(answer.await, Ok(1));
                    let _ = view.update_in(cx, |this, window, cx| {
                        this.confirming = false;
                        if confirmed && this.screen.id == screen {
                            this.send_key(&key, false, window, cx);
                        }
                        cx.notify();
                    });
                }).detach();
            }))
    }
    fn load_file(&self, p: Palette, label: &str, cx: &Context<Self>) -> Stateful<Div> {
        let key = string(&self.screen.desk, "import").to_owned();
        control(key.clone(), label.to_owned())
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .h(px(36.))
            .rounded_lg()
            .border_1()
            .border_color(rgb(p.line))
            .text_color(rgb(p.accent))
            .text_size(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .hover(move |s| s.bg(rgb(p.tint)))
            .child(icon("filein", 17.))
            .child(label.to_string())
            .on_click(
                cx.listener(move |this, _, w, cx| this.choose_paths(&key, "select-draft", w, cx)),
            )
    }
    fn workspace_start(&self, p: Palette, cx: &Context<Self>) -> Div {
        let mut create = line().flex_wrap().items_end().gap_3();
        if let Some(FormField::Single(title)) = self.fields.get("blankTitle") {
            create = create.child(
                stack()
                    .flex_1()
                    .min_w(px(160.))
                    .max_w(px(460.))
                    .gap_1()
                    .child(caption(p, "文稿标题（可选）"))
                    .child(
                        Input::new(title)
                            .aria_label("文稿标题（可选）")
                            .h(px(36.))
                            .disabled(!self.ready),
                    ),
            );
        }
        create = create.child(self.named("新建空白文稿", cx));

        let mut kinds = line()
            .flex_wrap()
            .gap_1()
            .pt_3()
            .border_t_1()
            .border_color(rgb(p.line))
            .child(caption(p, "按文种新建").mr_2());
        for entry in self
            .screen
            .blocks
            .iter()
            .filter(|b| b.presentation == "doc-kind")
        {
            let key = entry.key.clone();
            kinds = kinds.child(
                chip(p, &key, &entry.label, false)
                    .aria_label(format!("新建{}", entry.label))
                    .on_click(cx.listener(move |this, _, w, cx| this.send_key(&key, true, w, cx))),
            );
        }
        let all = string(&self.screen.desk, "allKinds").to_owned();
        kinds = kinds.child(
            chip(p, &all, "全部文种", false)
                .text_color(rgb(p.accent))
                .child(icon("next", 14.))
                .on_click(cx.listener(move |this, _, w, cx| this.send_key(&all, true, w, cx))),
        );
        surface(p)
            .p_4()
            .gap_3()
            .child(
                line()
                    .flex_wrap()
                    .child(briefs::section(p, "document", "新建文稿"))
                    .child(div().flex_1())
                    .child(self.load_file(p, "导入文稿", cx)),
            )
            .child(create)
            .child(kinds)
    }

    pub(super) fn shelf_view(&self, width: f32, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let d = &self.screen.desk;
        let review = self.screen.page == "review";
        let mut body = stack().gap_4().w_full().max_w(px(1440.)).mx_auto();
        if review {
            if let Some(FormField::Multi(state)) = self.fields.get("quick") {
                body = body.child(
                    surface(p)
                        .gap_3()
                        .child(
                            line()
                                .flex_wrap()
                                .child(
                                    div()
                                        .text_color(rgb(p.accent))
                                        .child(icon("filecheck", 21.)),
                                )
                                .child(heading("快速审稿"))
                                .child(div().flex_1())
                                .child(badge(p, "本机核查")),
                        )
                        .child(
                            Textarea::new(state)
                                .aria_label("待审正文")
                                .h(px(108.))
                                .text_size(px(16.))
                                .disabled(!self.ready),
                        )
                        .child(
                            line()
                                .flex_wrap()
                                .child(
                                    caption(p, "标出数字、日期、文件名称和职务，逐项核对。")
                                        .flex_1()
                                        .min_w(px(155.)),
                                )
                                .child(self.load_file(p, "打开文件", cx))
                                .child(self.command(string(d, "start"), "开始核查", true, cx)),
                        ),
                );
            }
        } else {
            body = body.child(self.workspace_start(p, cx));
        }
        let total = num(d, "total");
        let mut title = line()
            .flex_wrap()
            .child(div().text_color(rgb(p.accent)).child(icon("folder", 20.)))
            .child(heading(if review {
                "选择已保存的文稿"
            } else {
                "我的文稿"
            }))
            .child(caption(p, format!("{total} 份")))
            .child(div().flex_1());
        if let Some(FormField::Single(state)) = self.fields.get("query") {
            title = title.child(
                line()
                    .child(
                        div().w(px(if width < 720. { 158. } else { 218. })).child(
                            Input::new(state)
                                .aria_label("搜索标题或文种")
                                .h(px(36.))
                                .disabled(!self.ready),
                        ),
                    )
                    .child(self.named("搜索", cx)),
            );
        }
        let mut filters = line().flex_wrap().gap_1();
        for tab in items(d, "tabs") {
            let key = string(tab, "key").to_owned();
            filters = filters.child(
                chip(p, &key, string(tab, "label"), tab["code"] == d["tab"])
                    .child(
                        div()
                            .text_size(px(12.))
                            .child(num(tab, "count").to_string()),
                    )
                    .on_click(cx.listener(move |this, _, w, cx| this.send_key(&key, false, w, cx))),
            );
        }
        let sort = string(d, "order").to_owned();
        filters = filters.child(div().flex_1()).child(
            control(sort.clone(), "切换时间或标题排序")
                .flex()
                .items_center()
                .gap_1()
                .px_2()
                .h(px(32.))
                .rounded_md()
                .text_color(rgb(p.muted))
                .text_size(px(13.))
                .hover(move |s| s.bg(rgb(p.tint)))
                .child(icon("sort", 16.))
                .child(if d["sort"] == "title" {
                    "按标题"
                } else {
                    "最近更新"
                })
                .on_click(cx.listener(move |this, _, w, cx| this.send_key(&sort, false, w, cx))),
        );
        let mut table = surface(p)
            .p_0()
            .gap_0()
            .overflow_hidden()
            .child(stack().p_4().gap_3().child(title).child(filters));
        let actions_width = if review { 64. } else { 132. };
        let columns = width - actions_width + 64.;
        let show_date = columns >= 670.;
        let show_type = columns >= 775.;
        let show_notes = columns >= 565.;
        let show_version = columns >= 495.;
        let cell = |w: f32| {
            div()
                .w(px(w))
                .flex_none()
                .text_size(px(13.))
                .text_color(rgb(p.muted))
        };
        let header = line()
            .bg(rgb(p.canvas))
            .px_4()
            .h(px(38.))
            .text_size(px(13.))
            .text_color(rgb(p.muted))
            .child(cell(32.))
            .child(div().flex_1().child("文稿名称"))
            .when(show_type, |b| b.child(cell(86.).child("文种")))
            .when(show_version, |b| b.child(cell(54.).child("版本")))
            .when(show_notes, |b| b.child(cell(60.).child("批注")))
            .when(show_date, |b| b.child(cell(145.).child("更新时间")))
            .child(cell(actions_width).text_center().child("操作"));
        table = table.child(header);
        for row in items(d, "rows") {
            let title = string(row, "title").to_string();
            let star = row["star"] == true;
            let toggle = string(row, "toggle").to_owned();
            let open = string(row, "open").to_owned();
            let check = string(row, "proof").to_owned();
            let (main, aux) = if review { (check, open) } else { (open, check) };
            let main_label = if review { "核查" } else { "打开" };
            let aux_label = if review { "编辑" } else { "审稿" };
            let detail = if row["recovery"] == true {
                if review {
                    "含临时稿，仅核查已存版本".into()
                } else {
                    "有未保存的临时稿".into()
                }
            } else {
                format!("{} 字符", string(row, "length"))
            };
            let text = stack()
                .flex_1()
                .gap_0()
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .child(title.clone()),
                )
                .child(
                    caption(p, detail)
                        .truncate()
                        .when(row["recovery"] == true, |b| b.text_color(rgb(p.accent))),
                );
            let record = line().py_3().px_4().border_b_1().border_color(rgb(p.line));
            let label = if star { "取消星标" } else { "添加星标" };
            let record = record.child(
                tool(
                    p,
                    &toggle,
                    &format!("{label} {title}"),
                    if star { "starred" } else { "star" },
                )
                .when(star, |b| {
                    b.text_color(rgb(if p.dark { 0xffca62 } else { 0xa56300 }))
                })
                .on_click(cx.listener(move |this, _, w, cx| this.send_key(&toggle, false, w, cx))),
            );
            let name = line()
                .flex_1()
                .gap_3()
                .child(
                    line()
                        .flex_none()
                        .w(px(32.))
                        .h(px(38.))
                        .rounded_md()
                        .justify_center()
                        .bg(rgb(p.tint))
                        .text_color(rgb(p.accent))
                        .child(icon("document", 19.)),
                )
                .child(text);
            let record = record.child(
                control(main.clone(), format!("{main_label} {title}"))
                    .min_w_0()
                    .flex_1()
                    .hover(move |b| b.text_color(rgb(p.accent)))
                    .child(name)
                    .on_click(cx.listener(move |this, _, w, cx| this.send_key(&main, true, w, cx))),
            );
            let mut actions = line()
                .flex_none()
                .w(px(actions_width))
                .gap_1()
                .justify_center()
                .child(
                    chip(p, &aux, aux_label, false)
                        .aria_label(format!("{aux_label} {title}"))
                        .text_color(rgb(p.accent))
                        .on_click(
                            cx.listener(move |this, _, w, cx| this.send_key(&aux, true, w, cx)),
                        ),
                );
            if !review {
                actions = actions.child(self.document_delete(string(row, "delete"), &title, cx));
            }
            table = table.child(
                record
                    .when(show_type, |r| {
                        r.child(
                            cell(86.)
                                .truncate()
                                .child(string(row, "docType").to_owned()),
                        )
                    })
                    .when(show_version, |r| {
                        r.child(cell(54.).child(format!("V{}", string(row, "version"))))
                    })
                    .when(show_notes, |r| {
                        r.child(
                            cell(60.)
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(icon("comment", 14.))
                                .child(string(row, "notes").to_owned()),
                        )
                    })
                    .when(show_date, |r| {
                        r.child(cell(145.).child(string(row, "date").to_owned()))
                    })
                    .child(actions),
            );
        }
        if total == 0 {
            let (glyph, label, detail) = if self
                .screen
                .blocks
                .iter()
                .any(|b| b.key == "query" && !b.value.is_empty())
            {
                (
                    "search",
                    "未找到匹配的文稿",
                    "换个关键词，或清空搜索框再按回车。",
                )
            } else {
                match string(d, "tab") {
                    "star" => (
                        "star",
                        "还没有星标文稿",
                        "点击文稿左侧的星形图标，方便下次查找。",
                    ),
                    "temp" => (
                        "history",
                        "没有待恢复的临时稿",
                        "编辑中的临时稿会显示在这里。",
                    ),
                    "notes" => (
                        "comment",
                        "当前版本暂无批注",
                        "在编辑器中选中文字，即可记录意见。",
                    ),
                    _ if review => (
                        "filecheck",
                        "暂无已保存的文稿",
                        "可以在上方粘贴正文，直接开始核查。",
                    ),
                    _ => (
                        "document",
                        "开始第一份文稿",
                        "可直接新建空白文稿，也可按文种新建或导入文件。",
                    ),
                }
            };
            table = table.child(empty(p, glyph, label, detail));
        } else {
            let first = num(d, "offset");
            let last = (first + num(d, "pageSize")).min(total);
            table = table.child(
                line()
                    .px_4()
                    .py_2()
                    .child(caption(
                        p,
                        format!("第 {}–{} 份，共 {total} 份", first + 1, last),
                    ))
                    .child(div().flex_1())
                    .when(first > 0, |b| {
                        b.child(self.command(string(d, "prev"), "上一页", false, cx))
                    })
                    .when(last < total, |b| {
                        b.child(self.command(string(d, "next"), "下一页", false, cx))
                    }),
            );
        }
        body.child(table)
    }
}
