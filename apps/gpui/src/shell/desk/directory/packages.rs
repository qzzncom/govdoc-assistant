use super::*;
use gpui_kit::component::{Disableable, checkbox::Checkbox};

impl Desktop {
    fn selected_skill_packages(&self) -> Vec<usize> {
        items(&self.screen.desk, "rows")
            .iter()
            .enumerate()
            .filter(|(i, row)| row["ready"] == true && !self.office.checked.contains(i))
            .map(|(i, _)| i)
            .collect()
    }

    fn skill_package_row(&self, index: usize, item: &Value, p: Palette, cx: &Context<Self>) -> Div {
        let title = string(item, "title");
        let file = string(item, "file");
        let body = string(item, "body");
        let may_import = item["ready"] == true;
        let expanded = self.office.mark == Some(index);
        let check = Checkbox::new(("include-skill-package", index))
            .checked(may_import && !self.office.checked.contains(&index))
            .disabled(!may_import || !self.ready)
            .accessibility_label(format!("导入{title}"))
            .on_change(cx.listener(move |this, checked: &bool, _, cx| {
                if this.ready {
                    // The preview opens with all importable packages selected.
                    if *checked {
                        this.office.checked.remove(&index);
                    } else {
                        this.office.checked.insert(index);
                    }
                    cx.notify();
                }
            }));
        let title_row = line()
            .flex_wrap()
            .gap_2()
            .child(label(title))
            .when(item["official"] == true, |row| {
                row.child(badge(p, "官方技能"))
            });
        let mut selection = line().gap_3().child(check.flex_none()).child(
            stack()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(title_row)
                .when(!file.is_empty() && file != title, |details| {
                    details.child(caption(p, file.to_owned()).whitespace_normal())
                })
                .child(caption(p, string(item, "note").to_owned()).whitespace_normal()),
        );
        if !body.trim().is_empty() {
            let text = if expanded {
                "收起正文"
            } else {
                "查看正文"
            };
            selection = selection.child(
                chip(p, &format!("preview-skill-package-{index}"), text, expanded)
                    .flex_none()
                    .aria_label(format!("{text}，{title}"))
                    .aria_expanded(expanded)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.ready {
                            this.office.mark = (this.office.mark != Some(index)).then_some(index);
                            cx.notify();
                        }
                    })),
            );
        }
        stack()
            .gap_3()
            .p_3()
            .rounded_lg()
            .border_1()
            .border_color(rgb(p.line))
            .child(selection)
            .when(expanded && !body.trim().is_empty(), |row| {
                row.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .rounded_md()
                        .bg(rgb(p.canvas))
                        .p_3()
                        .line_height(px(23.))
                        .text_size(px(14.))
                        .whitespace_normal()
                        .child(body.to_owned()),
                )
            })
    }

    pub(super) fn skill_import_view(&self, p: Palette, height: f32, cx: &Context<Self>) -> Div {
        let d = &self.screen.desk;
        let back = string(d, "back");
        let commit = string(d, "commit").to_owned();
        let selected = self.selected_skill_packages().len();
        let enabled = self.ready && selected > 0 && !commit.is_empty();
        let heading = detail_bar(p).child(section(p, "filein", "导入技能包"));
        let mut packages = stack().gap_3().p_4();
        let rows = items(d, "rows");
        if rows.is_empty() {
            packages = packages.child(empty(
                p,
                "filein",
                "未找到技能包",
                "请返回并选择 .qzznskill 文件或包含技能包的 ZIP 文件。",
            ));
        } else {
            for (index, item) in rows.iter().enumerate() {
                packages = packages.child(self.skill_package_row(index, item, p, cx));
            }
        }
        let screen = self.screen.id.clone();
        let footer = line()
            .flex_wrap()
            .flex_none()
            .gap_3()
            .px_4()
            .py_3()
            .border_t_1()
            .border_color(rgb(p.line))
            .child(self.command(back, "返回技能中心", false, cx))
            .child(div().flex_1())
            .child(caption(p, format!("已选 {selected} 项")))
            .child(
                button(
                    "confirm-skill-packages".into(),
                    "确认导入".into(),
                    enabled,
                )
                .when(!enabled, |action| action.opacity(0.48).cursor_default().tab_stop(false))
                .when(enabled, |action| {
                    action.on_click(cx.listener(move |this, _, _, cx| {
                        if this.ready && this.screen.id == screen {
                            let selected = this.selected_skill_packages();
                            if !selected.is_empty() {
                                this.request(
                                    json!({"screen":screen,"action":commit,"values":{"selected":selected}}),
                                    cx,
                                );
                                cx.notify();
                            }
                        }
                    }))
                })
                .a11y_disabled(!enabled),
            );
        surface(p)
            .w_full()
            .max_w(px(1020.))
            .mx_auto()
            .h(px(height.max(410.)))
            .gap_0()
            .p_0()
            .overflow_hidden()
            .child(heading)
            .child(
                caption(p, "确认后仅将写作要求保存为自定义规则，起草时可手动选用。")
                    .flex_none()
                    .px_4()
                    .pt_3(),
            )
            .child(scroller(&self.office.side, "skill-packages", packages))
            .child(footer)
    }
}
