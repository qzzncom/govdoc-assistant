use super::editor::{note, typeface};
use super::*;

fn date(value: &Value) -> String {
    string(value, "date")
        .split('.')
        .next()
        .unwrap_or_default()
        .replace('T', " ")
        .trim_end_matches('Z')
        .to_owned()
}

impl Desktop {
    fn revision_center_content(&self, p: Palette, cx: &Context<Self>) -> Div {
        let d = &self.screen.desk;
        let mut versions = stack().gap_0().child(heading("已保存版本").px_3().pb_2());
        for item in items(d, "versions") {
            let version = string(item, "version");
            let notice = if item["current"] == true {
                "当前稿"
            } else if item["ai"] == true {
                "模型生成"
            } else {
                ""
            };
            let mut row = line()
                .flex_wrap()
                .border_t_1()
                .border_color(rgb(p.line))
                .p_3()
                .child(heading(format!("V{version}")))
                .when(!notice.is_empty(), |row| row.child(caption(p, notice)))
                .child(caption(p, date(item)))
                .child(div().flex_1());
            if item["compare"].is_string() {
                row = row.child(self.command(string(item, "compare"), "对照并处理", false, cx));
            }
            if item["record"].is_string() {
                row = row.child(self.command(string(item, "record"), "查看锁定送审稿", false, cx));
            } else if item["lock"].is_string() && !(item["current"] == true && d["unsaved"] == true)
            {
                row = row.child(self.command(string(item, "lock"), "锁定送审", false, cx));
            }
            let reason = string(item, "reason");
            versions = versions.child(stack().gap_1().child(row).when(!reason.is_empty(), |r| {
                r.child(caption(p, reason.to_owned()).px_3().pb_2())
            }));
        }
        let mut content = stack().gap_4().p_4();
        if d["unsaved"] == true {
            content = content.child(caption(
                p,
                "当前稿还有临时修改，请保存后再锁定当前版本或保存修订结果。",
            ));
        }
        content = content.child(versions);
        if !items(d, "batches").is_empty() {
            let mut history = stack().gap_0().child(heading("修订痕迹").px_3().pb_2());
            for row in items(d, "batches") {
                let label = if string(row, "output").is_empty() {
                    "待处理".into()
                } else {
                    format!("结果 V{}", string(row, "output"))
                };
                history = history.child(
                    line()
                        .flex_wrap()
                        .border_t_1()
                        .border_color(rgb(p.line))
                        .p_3()
                        .child(caption(
                            p,
                            format!("V{} → V{}", string(row, "base"), string(row, "proposed")),
                        ))
                        .child(caption(p, label))
                        .child(div().flex_1())
                        .child(self.command(string(row, "action"), "查看修订痕迹", false, cx)),
                );
            }
            content = content.child(history);
        }
        content
    }

    fn review_record_content(&self, width: f32, p: Palette, cx: &Context<Self>) -> Div {
        let d = &self.screen.desk;
        let mut verdict = stack().gap_3().child(heading("审稿结果")).child(caption(
            p,
            "可记录通过、修改后复审或退回，结果随此送审稿保存。",
        ));
        if let Some(FormField::Multi(state)) = self.fields.get("reviewNote") {
            verdict = verdict.child(
                Textarea::new(state)
                    .aria_label("审稿意见")
                    .h(px(100.))
                    .disabled(!self.ready),
            );
        }
        verdict = verdict.child(
            line()
                .flex_wrap()
                .child(self.named("审稿通过", cx))
                .child(self.named("修改后复审", cx))
                .child(self.named("退回", cx)),
        );
        for entry in items(d, "outcomes") {
            verdict = verdict.child(
                stack()
                    .gap_1()
                    .py_2()
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(
                        line()
                            .flex_wrap()
                            .child(badge(p, string(entry, "label").to_owned()))
                            .child(caption(p, date(entry))),
                    )
                    .child(caption(p, string(entry, "note").to_owned())),
            );
        }
        let wide = width >= 950.;
        let per_page = if wide {
            width.min(1120.) - 365.
        } else {
            width - 36.
        };
        let mut copy = stack()
            .flex_1()
            .gap_3()
            .min_w_0()
            .child(heading("送审正文"));
        if let Some(preview) = &self.preview {
            copy = copy.child(preview.render(per_page.max(220.), cx));
        } else {
            copy = copy.child(
                div()
                    .rounded_lg()
                    .p_4()
                    .bg(rgb(p.canvas))
                    .text_size(px(17.))
                    .font_family(typeface())
                    .line_height(px(28.))
                    .whitespace_normal()
                    .child(string(d, "body").to_owned()),
            );
        }
        if !items(d, "notes").is_empty() {
            copy = copy.child(heading("锁定时的批注"));
            for n in items(d, "notes") {
                copy = copy.child(note(
                    p,
                    n[0].as_str().unwrap_or_default(),
                    n[1].as_str().unwrap_or_default(),
                ));
            }
        }
        if wide {
            div().flex().items_start().gap_4().p_4().child(copy).child(
                verdict
                    .flex_none()
                    .w(px(325.))
                    .pl_4()
                    .border_l_1()
                    .border_color(rgb(p.line)),
            )
        } else {
            stack().gap_4().p_4().child(verdict).child(copy)
        }
    }

    pub(in crate::shell) fn revisions_view(
        &self,
        width: f32,
        height: f32,
        cx: &Context<Self>,
    ) -> Div {
        let p = palette(cx);
        let d = &self.screen.desk;
        let record = d["kind"] == "review-record";
        let mut header = stack()
            .flex_none()
            .p_3()
            .gap_2()
            .border_b_1()
            .border_color(rgb(p.line))
            .child(
                line()
                    .flex_wrap()
                    .child(self.back_tool(
                        p,
                        if record {
                            "返回送审与修订"
                        } else {
                            "返回正文"
                        },
                        record,
                        cx,
                    ))
                    .child(divider(p))
                    .child(heading(self.screen.title.clone())),
            );
        if record {
            header = header.child(
                line()
                    .flex_wrap()
                    .child(badge(p, format!("锁定送审稿 V{}", string(d, "version"))))
                    .child(caption(p, date(d)))
                    .child(div().flex_1())
                    .child(self.named("导出送审稿 Word", cx))
                    .child(self.named("在 WPS 中打开送审稿", cx))
                    .child(self.named("另存为修订副本", cx)),
            );
            if d["estimatedLayout"] == true {
                header = header.child(caption(
                    p,
                    "这份旧版本缺少独立排版记录，已按锁定时保存的排版生成。",
                ));
            }
        } else {
            header = header.child(caption(p, "送审与修订"));
        }
        let content = if record {
            self.review_record_content(width, p, cx)
        } else {
            self.revision_center_content(p, cx)
        };
        surface(p)
            .w_full()
            .max_w(px(1120.))
            .mx_auto()
            .gap_0()
            .p_0()
            .overflow_hidden()
            .h(px(height.max(450.)))
            .child(header)
            .child(directory::scroller(
                &self.office.paper,
                "revisions-content",
                content,
            ))
    }
}
