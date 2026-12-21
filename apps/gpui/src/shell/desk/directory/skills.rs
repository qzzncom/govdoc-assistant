use super::*;

fn instructions(p: Palette, detail: &Value) -> Div {
    let mut page = stack().p_5().gap_2().line_height(px(25.));
    let description = string(detail, "description").trim();
    if !description.is_empty() {
        page = page.child(
            div()
                .text_size(px(16.))
                .line_height(px(27.))
                .child(description.to_owned()),
        );
    }
    for (key, title) in [("types", "适用文种"), ("scenes", "使用场景")] {
        let value = string(detail, key);
        if !value.is_empty() {
            page = page.child(
                line()
                    .items_start()
                    .gap_3()
                    .child(caption(p, title).flex_none())
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .text_size(px(14.))
                            .line_height(px(21.))
                            .child(value.to_owned()),
                    ),
            );
        }
    }
    // The bundled guides use headings, bullet points and ordered steps.
    let mut intro = true;
    for text in string(detail, "body").lines().map(str::trim) {
        if text.is_empty() || text.starts_with("# ") || (intro && text == description) {
            continue;
        }
        if let Some(title) = text.strip_prefix("## ") {
            intro = false;
            let symbol = match title {
                "必需输入" => "attach",
                "执行方法" => "list",
                "质量边界" => "verified",
                _ => "book",
            };
            page = page.child(
                line()
                    .mt_2()
                    .pt_4()
                    .pb_1()
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(div().text_color(rgb(p.accent)).child(icon(symbol, 18.)))
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title.to_owned()),
                    ),
            );
        } else if let Some(item) = text.strip_prefix("- ") {
            page = page.child(
                line()
                    .items_start()
                    .gap_3()
                    .child(
                        div()
                            .mt(px(10.))
                            .ml_1()
                            .size(px(5.))
                            .flex_none()
                            .rounded_full()
                            .bg(rgb(p.muted)),
                    )
                    .child(div().flex_1().min_w_0().child(item.replace("**", ""))),
            );
        } else if let Some((index, step)) = text
            .split_once(". ")
            .filter(|(n, _)| n.parse::<u32>().is_ok())
        {
            page = page.child(
                line()
                    .items_start()
                    .gap_3()
                    .child(badge(p, index.to_owned()).py_0().line_height(px(24.)))
                    .child(div().flex_1().min_w_0().child(step.to_owned())),
            );
        } else {
            page = page.child(div().child(text.to_owned()));
        }
    }
    page
}

fn writing_example(p: Palette, notes: bool) -> Div {
    let mut page = stack()
        .p_5()
        .gap_4()
        .child(section(p, "tips", "从改稿经验提炼规则"));
    if notes {
        page = page.child(hint(
            p,
            "history",
            "选中一条改稿理由，点击“整理为规则”，再补充适用场景。",
        ));
    }
    page.child(
        stack().gap_2().rounded_lg().bg(rgb(p.canvas)).p_4()
            .child(caption(p, "改稿理由示例"))
            .child("这份通知缺少反馈截止时间，承办单位难以安排工作。")
            .child(caption(p, "可复用的写作规则").pt_2())
            .child("起草督办通知时，逐项写明责任单位、反馈方式和截止时间。材料中缺少的内容标为待确认。"),
    ).child(hint(p, "lock", "保存前请去掉只与原稿有关的姓名、文号和业务数据。"))
}

impl Desktop {
    fn rule_editor(&self, p: Palette, h: f32, detail: &Value, cx: &Context<Self>) -> Div {
        let fresh = detail["new"] == true;
        let dirty = self.dirty(cx);
        let mut header = detail_bar(p)
            .child(section(
                p,
                "pen",
                if fresh {
                    "新建规则"
                } else {
                    "编辑规则"
                },
            ))
            .child(div().flex_1());
        if dirty {
            header = header.child(caption(p, "尚未保存"));
        } else if !fresh {
            header = header
                .child(self.named("导出技能包", cx))
                .child(self.command(string(detail, "use"), "用于起草", false, cx));
        }
        header = header.child(self.named("保存规则", cx));
        let count = self.text_value("rule", cx).chars().count();
        let mut fields = stack().gap_4().p_5();
        if detail["fromNote"] == true {
            fields = fields.child(
                hint(
                    p,
                    "history",
                    "已带入原稿的修改理由。请写成可复用的要求，去掉具体人名、文号和业务数据。",
                )
                .p_3()
                .rounded_lg()
                .bg(rgb(p.canvas)),
            );
        }
        fields = fields
            .child(self.form_field("label", cx))
            .child(
                stack()
                    .gap_2()
                    .child(
                        line()
                            .child(label("写作规则"))
                            .child(div().flex_1())
                            .child(caption(p, format!("{count} 字"))),
                    )
                    .child(self.multiline(
                        "rule",
                        "写作规则",
                        (h - 330.).clamp(175., 520.),
                        16.,
                        true,
                    )),
            )
            .child(hint(
                p,
                "tips",
                if fresh || dirty {
                    "保存后即可用于起草。新建公文也可以在起草设置中选择这条规则。"
                } else {
                    "选择“用于起草”会打开任务简报，并选中这条规则。"
                },
            ));
        if !fresh && !dirty {
            fields =
                fields.child(line().pt_4().border_t_1().border_color(rgb(p.line)).child(
                    self.delete_entry(p, string(detail, "trash"), string(detail, "title"), cx),
                ));
        }
        stack()
            .gap_0()
            .child(header)
            .child(scroller(&self.office.paper, "skill-rule", fields))
    }

    pub(super) fn skill_view(&self, p: Palette, h: f32, cx: &Context<Self>) -> Div {
        let desk = &self.screen.desk;
        let detail = &desk["detail"];
        let title = string(detail, "title");
        if !detail["title"].is_string() {
            return stack().child(scroller(
                &self.office.paper,
                "skill-intro",
                writing_example(p, desk["scope"] == "notes"),
            ));
        }
        if desk["scope"] == "custom" {
            return self.rule_editor(p, h, detail, cx);
        }
        let mut header = detail_bar(p);
        let content = if desk["scope"] == "notes" {
            header = header
                .child(section(p, "history", "改稿理由"))
                .child(div().flex_1())
                .child(self.command(string(detail, "convert"), "整理为规则", false, cx));
            stack()
                .p_5()
                .gap_4()
                .child(caption(p, "来源文稿"))
                .child(heading(title.to_owned()))
                .child(
                    div()
                        .border_l_2()
                        .border_color(rgb(p.accent))
                        .bg(rgb(p.canvas))
                        .p_4()
                        .line_height(px(27.))
                        .text_size(px(16.))
                        .child(string(detail, "body").to_owned()),
                )
                .child(hint(
                    p,
                    "pen",
                    "整理时会将这段理由复制到新规则，原文稿和修改记录保持不变。",
                ))
        } else {
            let version = string(detail, "version");
            header = header
                .child(glyph(p, "book", "builtins", 35.))
                .child(heading(title.to_owned()).min_w(px(140.)).flex_1())
                .when(!version.is_empty(), |s| {
                    s.child(caption(p, format!("v{version}")))
                })
                .child(self.named("导出技能包", cx))
                .child(
                    self.command(string(detail, "use"), "用于起草", false, cx)
                        .aria_label(format!("使用{title}起草公文"))
                        .text_color(rgb(p.accent))
                        .child(icon("upRight", 16.)),
                );
            instructions(p, detail)
        };
        stack()
            .gap_0()
            .child(header)
            .child(scroller(&self.office.paper, "skill-guide", content))
    }
}
