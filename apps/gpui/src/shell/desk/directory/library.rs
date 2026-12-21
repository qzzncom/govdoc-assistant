use super::*;

pub(super) fn file_tile(p: Palette, name: &str) -> Div {
    let ext = std::path::Path::new(name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let (tag, ink, bg) = match (ext.as_str(), p.dark) {
        ("pdf", true) => ("PDF", 0xffb9ae, 0x50343e),
        ("pdf", false) => ("PDF", 0x9a352c, 0xffebe8),
        ("xls" | "xlsx" | "csv" | "ods", true) => ("表格", 0x84e1c8, 0x1c4148),
        ("xls" | "xlsx" | "csv" | "ods", false) => ("表格", 0x12604f, 0xe0f6f1),
        ("ppt" | "pptx", true) => ("PPT", 0xffcd83, 0x463b32),
        ("ppt" | "pptx", false) => ("PPT", 0x92500d, 0xfff2dc),
        ("doc" | "docx", _) => ("DOC", p.accent, p.tint),
        ("txt" | "md" | "markdown", _) => ("文本", p.muted, p.canvas),
        _ => return glyph(p, "document", "library", 36.),
    };
    line()
        .flex_none()
        .size(px(36.))
        .justify_center()
        .rounded_lg()
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(ink))
        .bg(rgb(bg))
        .child(tag)
}

fn folder_art(p: Palette) -> Div {
    let (back, front) = if p.dark {
        (0x276869, 0x318584)
    } else {
        (0x328a89, 0x55aaa5)
    };
    let mut art = div()
        .relative()
        .flex_none()
        .w(px(128.))
        .h(px(99.))
        .child(
            div()
                .absolute()
                .top(px(18.))
                .left(px(5.))
                .w(px(49.))
                .h(px(28.))
                .rounded_lg()
                .bg(rgb(back)),
        )
        .child(
            div()
                .absolute()
                .top(px(26.))
                .left(px(5.))
                .w(px(118.))
                .h(px(69.))
                .rounded_lg()
                .bg(rgb(back)),
        );
    for (left, top, color) in [(16., 12., 0xb95347), (52., 0., 0x245dc1)] {
        let mut paper = stack()
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(59.))
            .h(px(73.))
            .rounded_md()
            .bg(rgb(0xffffff))
            .border_1()
            .border_color(rgb(0xd0dce8))
            .shadow_sm()
            .p_2()
            .gap_1()
            .child(div().w(px(25.)).h(px(4.)).bg(rgb(color)).rounded_md());
        for width in [40., 32., 40., 21.] {
            paper = paper.child(div().w(px(width)).h(px(2.)).bg(rgb(0xc0d0df)).rounded_md());
        }
        art = art.child(paper);
    }
    art.child(
        div()
            .absolute()
            .top(px(43.))
            .left_0()
            .w_full()
            .h(px(54.))
            .rounded_lg()
            .shadow_sm()
            .bg(rgb(front))
            .flex()
            .justify_center()
            .items_center()
            .child(div().w(px(38.)).h(px(8.)).rounded_md().bg(rgb(0xe2f6f5))),
    )
}

fn marked(p: Palette, text: &str, query: &str) -> StyledText {
    let (fg, bg) = if p.dark {
        (0xffe4ab, 0x634719)
    } else {
        (0x68400d, 0xffedbd)
    };
    // ASCII folding leaves UTF-8 offsets unchanged for StyledText.
    let ranges = text
        .to_ascii_lowercase()
        .match_indices(&query.to_ascii_lowercase())
        .map(|(at, s)| {
            (
                at..at + s.len(),
                HighlightStyle {
                    background_color: Some(rgb(bg).into()),
                    color: Some(rgb(fg).into()),
                    ..Default::default()
                },
            )
        })
        .collect::<Vec<_>>();
    StyledText::new(text.to_owned()).with_highlights(ranges)
}

impl Desktop {
    pub(super) fn library_bar(&self, p: Palette, width: f32, cx: &Context<Self>) -> Div {
        let folder = string(&self.screen.desk, "folder");
        let mut controls = line().flex_wrap().child(
            self.directory_search(p, "搜索文件名、正文或文号", cx)
                .min_w(px(155.))
                .flex_1(),
        );
        if let Some(search) = self.action_named("搜索") {
            controls = controls.child(self.command(&search.key, "搜索", false, cx));
        }
        controls = controls
            .when(width >= 630., |s| s.child(divider(p)))
            .child(self.file_tool(p, "扫描文件夹", "folder", cx));
        if let Some(action) = self.action_named("导入文件") {
            let key = action.key.clone();
            let mode = action.presentation.clone();
            controls = controls.child(
                button(key.clone(), "导入文件".into(), true)
                    .child(icon("filein", 16.))
                    .when(!self.ready, |s| s.opacity(0.55))
                    .on_click(
                        cx.listener(move |this, _, w, cx| this.choose_paths(&key, &mode, w, cx)),
                    ),
            );
        }
        surface(p)
            .px_4()
            .py_3()
            .gap_2()
            .child(controls)
            .when(!folder.is_empty(), |s| {
                s.child(
                    line()
                        .text_color(rgb(p.muted))
                        .child(icon("folder", 16.))
                        .child(caption(p, "扫描目录"))
                        .child(caption(p, folder.to_owned()).flex_1().min_w_0().truncate())
                        .child(self.named("检查更新", cx))
                        .child(self.named("取消关联", cx)),
                )
            })
    }

    pub(super) fn blank_library(
        &self,
        p: Palette,
        width: f32,
        height: f32,
        cx: &Context<Self>,
    ) -> Div {
        let d = &self.screen.desk;
        let query = string(d, "query");
        let occupied = if string(d, "folder").is_empty() {
            75.
        } else {
            119.
        };
        let body = surface(p)
            .min_h(px((height - occupied).max(330.)))
            .items_center()
            .justify_center();
        if !query.is_empty() {
            return body
                .child(empty(
                    p,
                    "search",
                    "未找到相关片段",
                    "试试更短的关键词，或检查资料所在的文件夹是否已扫描。",
                ))
                .child(self.named("清除搜索", cx));
        }
        let mut formats = line().flex_wrap().justify_center().gap_4();
        for (name, description) in [
            ("a.docx", "Word 文档"),
            ("a.pdf", "PDF 文件"),
            ("a.xlsx", "电子表格"),
            ("a.pptx", "演示文稿"),
            ("a.txt", "文本与 Markdown"),
        ] {
            formats = formats.child(
                line()
                    .child(file_tile(p, name))
                    .child(caption(p, description)),
            );
        }
        body.child(folder_art(p))
            .child(
                stack()
                    .items_center()
                    .gap_2()
                    .child(heading("建立本地资料库").text_size(px(21.)))
                    .child(
                        caption(p, "从上方导入文件或扫描文件夹，起草时就能查找并引用资料。")
                            .text_size(px(14.))
                            .text_center(),
                    ),
            )
            .child(
                formats
                    .mt_2()
                    .max_w(px(if width < 720. { 420. } else { 750. })),
            )
            .child(
                line()
                    .flex_wrap()
                    .justify_center()
                    .pt_2()
                    .text_color(rgb(p.muted))
                    .child(icon("lock", 15.))
                    .child(caption(p, "索引保存在本机。扫描件请先识别文字。")),
            )
    }

    pub(super) fn library_list_heading(&self, p: Palette, cx: &Context<Self>) -> Div {
        let d = &self.screen.desk;
        let searching = !string(d, "query").is_empty();
        let head = detail_bar(p)
            .px_4()
            .child(if searching {
                section(p, "search", "相关片段")
            } else {
                section(p, "knowledge", "资料目录")
            })
            .child(badge(p, num(d, "total").to_string()))
            .child(div().flex_1());
        if searching {
            return head.child(
                caption(p, string(d, "query").to_owned())
                    .truncate()
                    .max_w(px(116.)),
            );
        }
        let key = string(d, "sort").to_owned();
        let (current, next) = if d["alphabetical"] == true {
            ("按名称", "最近导入")
        } else {
            ("最近导入", "按名称")
        };
        head.child(
            chip(p, &key, current, false)
                .aria_label(format!("当前{current}，切换至{next}排序"))
                .child(icon("sort", 16.))
                .on_click(cx.listener(move |this, _, w, cx| this.send_key(&key, false, w, cx))),
        )
    }

    pub(super) fn library_pages(&self, p: Palette, preview: bool, cx: &Context<Self>) -> Div {
        let d = &self.screen.desk;
        let (previous, next, status, scope) = if preview {
            (
                "earlier",
                "later",
                format!("预览第 {} 页", num(&d["detail"], "part") + 1),
                "正文",
            )
        } else {
            let start = num(d, "start");
            (
                "prev",
                "next",
                format!(
                    "{}–{} / {}",
                    start + 1,
                    start + items(d, "rows").len(),
                    num(d, "total")
                ),
                "资料目录",
            )
        };
        let mut bar = line()
            .flex_none()
            .px_4()
            .py_2()
            .border_t_1()
            .border_color(rgb(p.line));
        for (key, title, arrow) in [(previous, "上一页", "prev"), (next, "下一页", "next")] {
            let id = string(d, key).to_owned();
            let mut slot = line().w(px(36.)).flex_none().justify_center();
            if !id.is_empty() {
                slot =
                    slot.child(tool(p, &id, &format!("{scope}{title}"), arrow).on_click(
                        cx.listener(move |this, _, w, cx| this.send_key(&id, false, w, cx)),
                    ));
            }
            bar = bar.child(slot);
            if key == previous {
                bar = bar.child(caption(p, status.clone()).flex_1().text_center());
            }
        }
        bar
    }

    pub(super) fn source_view(&self, p: Palette, cx: &Context<Self>) -> Div {
        let d = &self.screen.desk;
        let info = &d["detail"];
        let query = string(d, "query");
        let title = string(info, "title");
        let path = string(info, "path");
        let quote = string(d, "quote");
        let old = info["old"] == true;
        let size = 17. * (1. + self.office.zoom as f32 / 10.);
        let head = detail_bar(p)
            .child(section(p, "eye", "资料预览"))
            .child(badge(p, if old { "旧版快照" } else { "本机索引" }))
            .child(div().flex_1())
            .child(self.zoom_bar(p, cx));
        let mut paper = stack().p_5().gap_4().child(
            stack()
                .gap_2()
                .child(
                    heading(title.to_owned())
                        .text_size(px(20.))
                        .line_height(px(29.)),
                )
                .when(!path.is_empty(), |s| s.child(hint(p, "folder", path))),
        );
        if !quote.is_empty() {
            let location = format!("命中片段  ·  第 {} 段", string(info, "pos"));
            paper = paper.child(
                stack()
                    .rounded_lg()
                    .bg(rgb(p.tint))
                    .p_4()
                    .gap_2()
                    .child(
                        line()
                            .flex_wrap()
                            .child(
                                line()
                                    .text_color(rgb(p.accent))
                                    .child(icon("pinpoint", 17.))
                                    .child(label(&location)),
                            )
                            .child(div().flex_1())
                            .child(self.command(quote, "引用并新建公文", true, cx)),
                    )
                    .child(
                        div()
                            .text_size(px(size))
                            .line_height(px(size * 1.65))
                            .child(marked(p, string(info, "excerpt"), query)),
                    ),
            );
        }
        let mut body = stack()
            .pt_4()
            .border_t_1()
            .border_color(rgb(p.line))
            .gap_3();
        let parts = items(info, "parts");
        if parts.is_empty() {
            body = body.child(empty(
                p,
                "document",
                "暂无可预览文字",
                "如为扫描件，请识别文字后重新导入。",
            ))
        }
        for part in parts {
            let pos = string(part, "pos");
            let text = string(part, "body");
            let paragraph = div()
                .min_w_0()
                .flex_1()
                .font_family(super::super::editor::typeface())
                .text_size(px(size))
                .line_height(px(size * 1.75));
            body = body.child(
                line()
                    .items_start()
                    .gap_3()
                    .when(!pos.is_empty(), |s| {
                        s.child(
                            caption(p, pos.to_owned())
                                .w(px(33.))
                                .flex_none()
                                .line_height(px(size * 1.75)),
                        )
                    })
                    .child(if query.is_empty() {
                        paragraph.child(text.to_owned())
                    } else {
                        paragraph.child(marked(p, text, query))
                    }),
            );
        }
        paper = paper.child(body);
        let paged = d["earlier"].is_string() || d["later"].is_string();
        stack()
            .gap_0()
            .child(head)
            .child(scroller(&self.office.paper, "source-paper", paper))
            .when(paged, |s| s.child(self.library_pages(p, true, cx)))
            .when(!old, |s| {
                s.child(
                    line()
                        .flex_none()
                        .flex_wrap()
                        .px_5()
                        .py_2()
                        .border_t_1()
                        .border_color(rgb(p.line))
                        .child(div().text_color(rgb(p.muted)).child(icon("lock", 15.)))
                        .child(caption(p, "索引仅保存在本机"))
                        .child(div().flex_1())
                        .child(self.delete_entry(p, string(d, "trash"), title, cx)),
                )
            })
    }
}
