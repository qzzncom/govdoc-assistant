use super::*;

fn legacy_label(key: &str) -> &str {
    match key {
        "responsibilities" => "主要职责",
        "superiors" => "上下级单位",
        "departments" => "内设机构",
        "leaders" => "领导信息",
        "titles" => "称谓与落款",
        "preferredTerms" => "偏好表达",
        "bannedTerms" => "避免使用的表达",
        "style" => "写作风格",
        "internalContacts" => "内部联系方式",
        "confidentialProjects" => "保密项目",
        _ => key,
    }
}

fn legacy_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.trim().to_owned(),
        Value::Bool(b) => if *b { "是" } else { "否" }.to_owned(),
        Value::Number(n) => n.to_string(),
        Value::Array(a) => a
            .iter()
            .map(legacy_text)
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Object(m) => m
            .iter()
            .filter_map(|(k, v)| {
                let text = legacy_text(v);
                (!text.is_empty()).then(|| format!("{}  ·  {text}", legacy_label(k)))
            })
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn legacy_profile(p: Palette, data: &Value) -> Div {
    let mut pane = stack().gap_4().p_5().child(hint(
        p,
        "lock",
        "旧版资料仅供本机查阅。保存当前档案会保留这些字段，起草时不会自动引用。",
    ));
    let mut count = 0;
    for (key, value) in data.as_object().into_iter().flatten() {
        let text = legacy_text(value);
        if text.is_empty() {
            continue;
        }
        count += 1;
        pane = pane.child(
            stack()
                .gap_2()
                .pt_4()
                .border_t_1()
                .border_color(rgb(p.line))
                .child(label(legacy_label(key)).text_color(rgb(p.muted)))
                .child(div().line_height(px(25.)).child(text)),
        );
    }
    if count == 0 {
        pane = pane.child(empty(
            p,
            "history",
            "旧版资料为空",
            "原有资料中没有填写具体内容。",
        ));
    }
    pane
}

impl Desktop {
    fn org_editor(&self, p: Palette, h: f32, cx: &Context<Self>) -> Div {
        let mut pane = stack().gap_4().p_5();
        if let Some(FormField::Single(name)) = self.fields.get("name") {
            pane = pane.child(
                stack()
                    .gap_2()
                    .child(
                        line()
                            .child(label("单位全称"))
                            .child(caption(p, "必填").text_color(rgb(p.accent))),
                    )
                    .child(
                        Input::new(name)
                            .aria_label("单位全称，必填")
                            .h(px(39.))
                            .disabled(!self.ready),
                    ),
            );
        }
        let mut local = line().flex_wrap().gap_3();
        for key in ["short", "region", "level"] {
            local = local.child(
                div()
                    .flex_1()
                    .min_w(px(122.))
                    .child(self.form_field(key, cx)),
            );
        }
        let count = self.text_value("context", cx).chars().count();
        let mut inserts = line().gap_1().flex_wrap().child(caption(p, "追加小标题"));
        for (id, name) in [
            ("duties", "主要职责"),
            ("titles", "常用称谓"),
            ("style", "行文习惯"),
        ] {
            inserts = inserts.child(
                chip(p, id, name, false)
                    .aria_label(format!("在行文要求末尾添加{name}"))
                    .text_color(rgb(p.accent))
                    .child(icon("plus", 13.))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.append_text("context", &format!("【{name}】"), w, cx);
                    })),
            );
        }
        pane.child(local)
            .child(
                stack()
                    .gap_2()
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(
                        line()
                            .child(section(p, "pen", "职责、称谓与行文习惯"))
                            .child(div().flex_1())
                            .child(caption(p, format!("{count} 字"))),
                    )
                    .child(self.multiline(
                        "context",
                        "职责、称谓与行文习惯",
                        (h - 468.).clamp(166., 440.),
                        16.,
                        true,
                    ))
                    .child(inserts),
            )
            .child(hint(
                p,
                "lock",
                "起草时只引用单位全称和上述行文要求。简称、地区和层级仅供本机管理。",
            ))
    }

    fn org_preview(&self, p: Palette, cx: &Context<Self>) -> Div {
        let name = self.text_value("name", cx);
        let context = self.text_value("context", cx);
        let mut preview = stack().p_5().gap_4().child(hint(
            p,
            "eye",
            "下方预览当前填写的单位全称和行文要求。简称、地区、层级及旧版资料仅保留在本机。",
        ));
        if name.trim().is_empty() && context.trim().is_empty() {
            return preview.child(empty(
                p,
                "organization",
                "尚未填写起草信息",
                "在单位资料中填写全称和行文要求，即可在这里核对。",
            ));
        }
        let mut paper = stack()
            .gap_4()
            .p_5()
            .rounded_lg()
            .bg(rgb(p.canvas))
            .child(
                line()
                    .child(glyph(p, "organization", "organizations", 40.))
                    .child(
                        stack()
                            .gap_1()
                            .flex_1()
                            .child(caption(p, "起草单位"))
                            .child(heading(
                                if name.trim().is_empty() {
                                    "请补充单位全称"
                                } else {
                                    name.trim()
                                }
                                .to_owned(),
                            )),
                    ),
            )
            .child(
                label("职责与行文要求")
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(p.line)),
            );
        paper = if context.trim().is_empty() {
            paper.child(caption(p, "未填写行文要求，本次仅引用单位全称。"))
        } else {
            paper.child(div().text_size(px(16.)).line_height(px(28.)).child(context))
        };
        preview = preview.child(paper);
        preview.child(hint(
            p,
            "lock",
            "这里只预览单位资料。调用模型前，可在发送预览中核对完整内容。",
        ))
    }

    pub(super) fn org_view(&self, p: Palette, h: f32, cx: &Context<Self>) -> Div {
        let detail = &self.screen.desk["detail"];
        let fresh = detail["new"] == true;
        let dirty = self.dirty(cx);
        let saved = !dirty && !fresh;
        let updated = string(detail, "updated");
        let title = if fresh {
            "新增单位"
        } else {
            string(detail, "title")
        };
        let mut bar = detail_bar(p)
            .child(
                div()
                    .text_color(rgb(p.accent))
                    .child(icon("organization", 20.)),
            )
            .child(heading(title.to_owned()).min_w_0().flex_1().truncate());
        if saved {
            if let Some(save) = self.action_named("保存单位") {
                bar = bar.child(self.command(&save.key, "保存单位", false, cx));
            }
            bar = bar.child(
                self.guarded(string(detail, "use"), "用于起草", true, cx)
                    .child(icon("upRight", 15.)),
            );
        } else {
            bar = bar
                .child(caption(p, "保存后可用于起草"))
                .child(self.named("保存单位", cx));
        }
        let mut tabs = line()
            .flex_wrap()
            .flex_none()
            .px_4()
            .py_2()
            .gap_1()
            .border_b_1()
            .border_color(rgb(p.line));
        for (tab, name, image) in [
            (0, "单位资料", "brief"),
            (1, "写作预览", "eye"),
            (2, "旧版资料", "history"),
        ] {
            if tab == 2 && !detail["legacy"].is_object() {
                continue;
            }
            let active = tab == self.office.tab;
            tabs = tabs.child(
                chip(p, &format!("org-{tab}"), name, active)
                    .aria_label(format!("{}{name}", if active { "已选，" } else { "" }))
                    .child(icon(image, 15.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.office.tab != tab {
                            this.office.tab = tab;
                            this.office.paper = ScrollHandle::new();
                            cx.notify();
                        }
                    })),
            );
        }
        let status = if dirty {
            "有未保存的修改".to_owned()
        } else if fresh {
            "尚未保存".to_owned()
        } else if updated.is_empty() {
            "已保存".to_owned()
        } else {
            format!("已保存  ·  {updated}")
        };
        tabs = tabs
            .child(div().flex_1())
            .child(caption(p, status).when(dirty, |s| s.text_color(rgb(p.accent))));
        let mut pane = match self.office.tab {
            1 => self.org_preview(p, cx),
            2 => legacy_profile(p, &detail["legacy"]),
            _ => self.org_editor(p, h, cx),
        };
        if saved && self.office.tab == 0 {
            pane = pane.child(
                line()
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(self.delete_entry(p, string(detail, "trash"), title, cx)),
            );
        }
        stack().gap_0().child(bar).child(tabs).child(scroller(
            &self.office.paper,
            "organization-page",
            pane,
        ))
    }
}
