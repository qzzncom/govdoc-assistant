use super::briefs::{section, work_row};
use super::*;

const PRESETS: [(&str, &str, &str, &str); 4] = [
    ("deepseek", "DeepSeek 官方", "云端服务", "spark"),
    ("aliyun", "阿里云百炼", "北京地域", "layers"),
    ("local", "本地模型", "本机运行", "db"),
    ("custom", "自定义接入", "填写服务地址", "controls"),
];

fn account_note(p: Palette, symbol: &str, message: &str) -> Div {
    line()
        .items_start()
        .text_color(rgb(p.muted))
        .child(div().pt(px(2.)).child(icon(symbol, 16.)))
        .child(caption(p, message.to_owned()).flex_1().min_w_0())
}

fn account_icon(p: Palette, name: &str, symbol: &str) -> Div {
    let (ink, bg) = match (name, p.dark) {
        ("aliyun", false) => (0x984609, 0xfff0e2),
        ("aliyun", true) => (0xffc688, 0x49392f),
        ("local", false) => (0x146957, 0xe0f6ee),
        ("local", true) => (0x81dec9, 0x1c4148),
        ("custom", _) => (p.muted, p.canvas),
        _ => (p.accent, p.tint),
    };
    line()
        .size(px(35.))
        .flex_none()
        .justify_center()
        .rounded_lg()
        .bg(rgb(bg))
        .text_color(rgb(ink))
        .child(icon(symbol, 19.))
}

impl Desktop {
    fn settings_link(&self, name: &str, cx: &Context<Self>) -> gpui_kit::AnyElement {
        let Some(action) = self.action_named(name) else {
            return div().into_any_element();
        };
        let id = action.key.clone();
        button(id.clone(), name.to_owned(), false)
            .on_click(cx.listener(move |this, _, w, cx| this.send_key(&id, true, w, cx)))
            .into_any_element()
    }

    fn account_presets(&self, p: Palette, width: f32, cx: &Context<Self>) -> Div {
        let d = &self.screen.desk;
        let current = string(d, "preset");
        let scope = if d["external"] == true {
            "外部调用需确认"
        } else {
            "仅允许本机调用"
        };
        let mut header = line()
            .flex_wrap()
            .child(section(p, "layers", "接入模型"))
            .child(div().flex_1())
            .child(badge(p, scope))
            .child(self.settings_link("隐私保护", cx));
        if d["back"] == true {
            header = header.child(self.settings_link("返回", cx));
        }
        let mut area = surface(p).p_4().gap_3().child(header);
        let cols = if width >= 910. {
            4
        } else if width >= 465. {
            2
        } else {
            1
        };
        for group in PRESETS.chunks(cols) {
            let mut row = div().flex().min_w_0().gap_3();
            for &(code, name, detail, symbol) in group {
                let Some(action) = self.action_named(name) else {
                    continue;
                };
                let id = action.key.clone();
                let active = code == current && d["editing"] != true;
                row = row.child(
                    control(id.clone(), format!("{name}，{detail}"))
                        .aria_selected(active)
                        .min_w_0()
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap_2()
                        .p_3()
                        .rounded_lg()
                        .border_1()
                        .border_color(rgb(if active { p.accent } else { p.line }))
                        .when(active, |s| s.bg(rgb(p.tint)))
                        .hover(move |s| s.border_color(rgb(p.accent)))
                        .child(account_icon(p, code, symbol))
                        .child(
                            stack()
                                .gap_1()
                                .flex_1()
                                .child(
                                    div()
                                        .text_size(px(15.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .when(active, |s| s.text_color(rgb(p.accent)))
                                        .child(name),
                                )
                                .child(caption(p, detail)),
                        )
                        .child(
                            div()
                                .text_color(rgb(if active { p.accent } else { p.muted }))
                                .child(icon(if active { "check" } else { "plus" }, 16.)),
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            if !active {
                                this.send_key(&id, true, w, cx);
                            }
                        })),
                );
            }
            area = area.child(row);
        }
        area
    }

    fn remove_account_button(
        &self,
        p: Palette,
        item: &Value,
        cli: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        use gpui_kit::{PromptButton, PromptLevel};
        let key = string(item, "remove").to_owned();
        let name = string(item, "name").to_owned();
        let verb = if cli { "停用" } else { "删除" };
        let mut detail = if cli {
            "将移除公文助手中的客户端配置，保留历史稿件、客户端登录和外部账号。".to_owned()
        } else {
            "将删除本机服务配置及不再使用的本机密钥。历史稿件和外部账号均会保留。".to_owned()
        };
        let host = string(item, "host");
        if !host.is_empty() {
            detail = format!("{host} · {}\n{detail}", string(item, "model"));
        }
        if item["writer"] == true || item["reviewer"] == true {
            detail.push_str("涉及的写作或会审分工需要重新指定。");
        }
        if item["voice"] == true {
            detail.push_str("语音转写将改为本机处理。");
        }
        button(key.clone(), verb.to_owned(), false)
            .aria_label(format!("{verb}{name}"))
            .text_color(rgb(if p.dark { 0xffb3b3 } else { 0xad2727 }))
            .on_click(cx.listener(move |this, _, window, cx| {
                if !this.ready || this.confirming || this.recording.is_some() || key.is_empty() {
                    return;
                }
                let mut explanation = detail.clone();
                if this.dirty(cx) {
                    explanation.push_str("本页未保存的修改将丢失。");
                }
                let result = window.prompt(
                    PromptLevel::Warning,
                    &format!("确定{verb}“{name}”？"),
                    Some(&explanation),
                    &[
                        PromptButton::Cancel("取消".into()),
                        PromptButton::Other(verb.into()),
                    ],
                    cx,
                );
                let screen = this.screen.id.clone();
                let action = key.clone();
                this.confirming = true;
                cx.spawn_in(window, async move |view, cx| {
                    let confirmed = matches!(result.await, Ok(1));
                    let _ = view.update_in(cx, |this, _, cx| {
                        this.confirming = false;
                        if confirmed && this.ready && this.screen.id == screen {
                            this.request(json!({"screen":screen,"action":action,"values":{"_confirmedService":action}}), cx);
                        }
                        cx.notify();
                    });
                })
                .detach();
            }))
    }

    fn service_list(&self, p: Palette, cx: &Context<Self>) -> Div {
        let services = items(&self.screen.desk, "services");
        let mut panel = surface(p).p_5().gap_2().child(
            line()
                .pb_2()
                .child(section(p, "db", "已保存的服务"))
                .child(badge(p, services.len().to_string())),
        );
        if services.is_empty() {
            return panel.child(empty(
                p,
                "layers",
                "还没有添加模型服务",
                "从上方选择一种接入方式。未配置模型时，仍可手动撰写、检索资料和导出公文。",
            ));
        }
        for service in services {
            let name = string(service, "name");
            let model = string(service, "model");
            let host = string(service, "host");
            let site = string(service, "site");
            let asr = string(service, "asr");
            let key = string(service, "key").to_owned();
            let state = if service["active"] == true {
                "已配置"
            } else {
                "待配置"
            };
            let mut info = stack()
                .flex_1()
                .min_w(px(164.))
                .gap_1()
                .child(
                    line()
                        .flex_wrap()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(name.to_owned()),
                        )
                        .child(badge(p, site.to_owned()))
                        .when(service["writer"] == true, |s| s.child(badge(p, "默认写作")))
                        .when(service["reviewer"] == true, |s| {
                            s.child(badge(p, "独立会审"))
                        })
                        .when(service["voice"] == true, |s| s.child(badge(p, "转写"))),
                )
                .child(caption(
                    p,
                    if host.is_empty() {
                        model.to_owned()
                    } else {
                        format!("{model} · {host}")
                    },
                ));
            if !asr.is_empty() {
                info = info.child(account_note(p, "mic", &format!("语音识别  ·  {asr}")));
            }
            panel = panel.child(
                line()
                    .flex_wrap()
                    .gap_3()
                    .py_3()
                    .px_2()
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(info)
                    .child(caption(p, state))
                    .child(
                        line()
                            .child(
                                button(key.clone(), "编辑".into(), false)
                                    .aria_label(format!("编辑{name}，{site}，{model}，{state}"))
                                    .on_click(cx.listener(move |this, _, w, cx| {
                                        this.send_key(&key, true, w, cx)
                                    })),
                            )
                            .child(self.remove_account_button(p, service, false, cx)),
                    ),
            );
        }
        panel
    }

    fn client_list(&self, p: Palette, cx: &Context<Self>) -> Div {
        let clients = items(&self.screen.desk, "clients");
        let mut panel = surface(p).p_5().gap_3()
            .child(section(p, "panel", "本机命令行客户端"))
            .child(caption(p, "复用客户端登录，支持拟提纲、直接起草、DSH 深度起草与复核、审稿和修订。客户端可能联网，发送前请核对账号和接收范围。"));
        if clients.is_empty() {
            return panel.child(account_note(p, "tips", "未检测到可用的命令行客户端。"));
        }
        for client in clients {
            let name = string(client, "name");
            let key = string(client, "key").to_owned();
            let supported = client["supported"] == true;
            let installed = client["installed"] == true;
            let enabled = client["enabled"] == true;
            let state = if !installed {
                "未检测到"
            } else if !supported {
                "当前平台暂不支持"
            } else if enabled {
                "已启用"
            } else {
                "已安装"
            };
            let mut row = line()
                .flex_wrap()
                .pt_3()
                .border_t_1()
                .border_color(rgb(p.line))
                .child(div().font_weight(FontWeight::MEDIUM).child(name.to_owned()))
                .child(caption(p, state))
                .when(client["writer"] == true, |s| s.child(badge(p, "默认写作")))
                .when(client["reviewer"] == true, |s| {
                    s.child(badge(p, "独立会审"))
                })
                .child(div().flex_1());
            if installed && supported && !key.is_empty() && (!enabled || client["writer"] != true) {
                let title = if enabled {
                    "设为默认"
                } else {
                    "启用并设为默认"
                };
                row = row.child(
                    button(key.clone(), title.to_owned(), false)
                        .aria_label(format!("{name}，{title}"))
                        .on_click(
                            cx.listener(move |this, _, w, cx| this.send_key(&key, true, w, cx)),
                        ),
                );
            }
            if enabled {
                row = row.child(self.remove_account_button(p, client, true, cx));
            }
            panel = panel.child(row);
        }
        panel
    }

    fn account_roles(&self, p: Palette, cx: &Context<Self>) -> Div {
        let mut pane = surface(p).p_5().child(section(p, "controls", "模型分工"));
        if self.choices.contains_key("writer") {
            if ["writer", "reviewer"]
                .iter()
                .any(|key| self.choices.get(*key).is_some_and(|id| id == "pending"))
            {
                pane = pane.child(account_note(
                    p,
                    "tips",
                    "原模型已移除或不可用。请重新选择并保存分工。",
                ));
            }
            for key in ["writer", "reviewer", "speech"] {
                if self.choices.contains_key(key) {
                    pane = pane.child(self.form_field(key, cx));
                }
            }
            pane = pane.child(
                line()
                    .flex_wrap()
                    .when(self.dirty(cx), |s| s.child(caption(p, "分工尚未保存")))
                    .child(div().flex_1())
                    .child(self.named("保存分工", cx)),
            );
        } else {
            for (glyph, name, detail) in [
                ("pen", "写作", "首个服务默认用于提纲与正文。"),
                ("review", "会审", "默认跟随写作模型，可另选模型。"),
                ("mic", "语音转写", "可跟随支持转写的官方服务。"),
            ] {
                pane = pane.child(
                    stack()
                        .gap_1()
                        .child(
                            line()
                                .child(div().text_color(rgb(p.accent)).child(icon(glyph, 16.)))
                                .child(div().font_weight(FontWeight::MEDIUM).child(name)),
                        )
                        .child(caption(p, detail)),
                );
            }
        }
        pane.child(
            account_note(
                p,
                "lock",
                "语音转写取决于账号权限。每次向外部服务发送录音前都需要确认。",
            )
            .pt_4()
            .border_t_1()
            .border_color(rgb(p.line)),
        )
    }

    fn catalog_picker(&self, cx: &Context<Self>) -> gpui_kit::AnyElement {
        use gpui_kit::component::{
            Disableable,
            button::Button,
            menu::{DropdownMenu, PopupMenuItem},
        };
        let options = self.office.model_catalog.clone();
        let current = self.text_value("model", cx);
        let owner = cx.weak_entity();
        Button::new("service-model-picker")
            .label(format!("从目录中选择模型（{}）", options.len()))
            .dropdown_caret(true)
            .h(px(37.))
            .w_full()
            .disabled(!self.ready)
            .dropdown_menu(move |mut menu, _, _| {
                menu = menu.scrollable(true);
                for name in &options {
                    let target = owner.clone();
                    let id = name.clone();
                    menu = menu.item(
                        PopupMenuItem::new(name.clone())
                            .checked(current.as_ref() == name.as_str())
                            .on_click(move |_, window, cx| {
                                let _ = target.update(cx, |this, cx| {
                                    if let Some(field) = this.fields.get("model") {
                                        field.set_value(id.clone(), window, cx);
                                        cx.notify()
                                    }
                                });
                            }),
                    );
                }
                menu
            })
            .into_any_element()
    }

    fn account_editor(&self, p: Palette, cx: &Context<Self>) -> Div {
        let preset = string(&self.screen.desk, "preset");
        let editing = self.screen.desk["editing"] == true;
        let address = self.text_value("endpoint", cx);
        let changed = editing
            && self
                .screen
                .blocks
                .iter()
                .any(|b| b.key == "endpoint" && b.value != address.as_ref());
        let official = matches!(preset, "deepseek" | "aliyun") && !changed;
        let recommended = &self.screen.desk["recommended"];
        let model_id = string(recommended, "id").to_owned();
        let model_name = string(recommended, "name");
        let title = if editing {
            "编辑服务"
        } else {
            PRESETS
                .iter()
                .find(|entry| entry.0 == preset)
                .map_or("添加服务", |entry| entry.1)
        };
        let mut editor = surface(p).p_5().child(
            line()
                .flex_wrap()
                .child(section(p, "pen", title))
                .child(div().flex_1())
                .when(self.dirty(cx), |s| s.child(caption(p, "有未保存的修改"))),
        );
        if official && !editing {
            editor = editor.child(
                stack()
                    .gap_1()
                    .rounded_lg()
                    .p_3()
                    .bg(rgb(p.canvas))
                    .child(account_note(p, "lock", "官方服务地址"))
                    .child(
                        div()
                            .text_size(px(14.))
                            .child(self.text_value("endpoint", cx)),
                    ),
            );
        } else {
            editor = editor
                .child(self.form_field("name", cx))
                .child(self.form_field("endpoint", cx))
                .when(editing, |d| {
                    d.child(account_note(p, "lock", if changed {
                        "地址已修改。请核对新地址及服务位置。使用密钥认证时，请重新填写对应密钥。"
                    } else {
                        "修改服务地址后将不再沿用原密钥。"
                    }))
                })
                .child(
                    line()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(160.))
                                .child(self.form_field("scope", cx)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(160.))
                                .child(self.form_field("auth", cx)),
                        ),
                );
        }
        editor
            .when(
                self.choices.get("auth").is_some_and(|a| a == "bearer"),
                |s| s.child(self.form_field("key", cx)),
            )
            .child(self.form_field("model", cx))
            .when(official && !model_id.is_empty(), |d| {
                let current = self.text_value("model", cx);
                if current.as_ref() == model_id {
                    return d.child(badge(p, format!("{model_name} · 默认正式写作模型")));
                }
                d.child(
                    line()
                        .flex_wrap()
                        .child(caption(p, format!("默认型号为 {model_name}")))
                        .child(div().flex_1())
                        .child(
                            button("restore-writer".into(), "使用默认型号".into(), false).on_click(
                                cx.listener(move |this, _, window, cx| {
                                    if this.ready
                                        && let Some(field) = this.fields.get("model")
                                    {
                                        field.set_value(model_id.clone(), window, cx);
                                        cx.notify();
                                    }
                                }),
                            ),
                        ),
                )
            })
            .when(!self.office.model_catalog.is_empty(), |d| {
                d.child(self.catalog_picker(cx))
            })
            .child(account_note(
                p,
                "search",
                "查询模型列表会连接所选服务，请先核对服务地址和认证方式。",
            ))
            .child(
                line()
                    .flex_wrap()
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(self.named("查询模型列表", cx))
                    .child(div().flex_1())
                    .child(self.named("保存服务", cx)),
            )
    }

    fn account_guide(&self, p: Palette) -> Div {
        let d = &self.screen.desk;
        let preset = if d["editing"] == true {
            "edit"
        } else {
            string(d, "preset")
        };
        let (kind, guide) = match preset {
            "edit" => (
                "更新现有服务",
                "保存后，引用此服务的分工会使用新配置。原密钥不会显示。地址不变时可留空沿用本机保存的密钥，旧版凭据需重新录入。",
            ),
            "deepseek" => (
                "DeepSeek 官方",
                "提纲、正式起草和修订默认使用同一型号。会审可以单独设置，录音转写共用这把密钥。",
            ),
            "aliyun" => (
                "阿里云百炼",
                "使用北京地域密钥，默认配置通义千问和 Qwen3-ASR-Flash。专属业务空间可通过自定义接入填写北京地域地址。",
            ),
            "local" => (
                "本地模型",
                "先启动本机模型服务，核对回环地址、端口和模型 ID。按服务要求选择认证方式。",
            ),
            _ => (
                "服务配置",
                "按服务提供方给出的根地址、模型 ID 和认证方式填写。非本机地址需使用 HTTPS。",
            ),
        };
        let scope = if d["external"] == true {
            "调用内网或云端模型前，请核对接收服务和将要发送的内容。"
        } else {
            "当前仅允许本机模型处理文稿。使用内网或云端服务前，需在隐私保护中明确授权。"
        };
        let mut guide_panel = surface(p)
            .p_5()
            .child(section(p, "tips", "接入说明"))
            .child(
                stack()
                    .gap_2()
                    .child(div().font_weight(FontWeight::MEDIUM).child(kind))
                    .child(caption(p, guide)),
            )
            .child(
                account_note(p, "lock", scope)
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(p.line)),
            );
        if matches!(preset, "deepseek" | "aliyun") {
            guide_panel = guide_panel.child(account_note(
                p,
                "mic",
                "语音服务以账号权限为准。录音包含原始声音，上传前需另行确认。",
            ));
        }
        guide_panel
    }

    pub(in crate::shell) fn accounts_view(
        &self,
        width: f32,
        _height: f32,
        cx: &Context<Self>,
    ) -> Div {
        let width = width.min(1360.);
        let p = palette(cx);
        let (main, side) = if string(&self.screen.desk, "preset").is_empty() {
            (
                stack()
                    .gap_4()
                    .child(self.service_list(p, cx))
                    .child(self.client_list(p, cx)),
                self.account_roles(p, cx),
            )
        } else {
            (
                self.account_editor(p, cx),
                stack()
                    .gap_4()
                    .child(self.account_guide(p))
                    .child(self.client_list(p, cx)),
            )
        };
        let footer = line()
            .flex_wrap()
            .child(section(p, "folder", "数据与许可"))
            .child(div().flex_1())
            .child(self.named("导出数据库快照", cx))
            .child(self.settings_link("关于与许可", cx));
        stack()
            .w_full()
            .max_w(px(width))
            .mx_auto()
            .gap_4()
            .child(
                surface(p).p_4().px_5().gap_2().child(
                    line()
                        .flex_wrap()
                        .child(section(p, "system", "界面外观"))
                        .child(div().flex_1())
                        .child(self.appearance_picker(true, cx)),
                ),
            )
            .child(self.account_presets(p, width, cx))
            .child(work_row(width, main, side))
            .child(surface(p).p_4().px_5().child(footer))
    }
}
