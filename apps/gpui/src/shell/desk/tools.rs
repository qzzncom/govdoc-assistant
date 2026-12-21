use super::briefs::{section, work_row};
use super::*;
use gpui_kit::{PromptButton, PromptLevel};

fn tool_icon(p: Palette, key: &str) -> Div {
    let (ink, bg) = match (key, p.dark) {
        ("knowledge", true) => (0x6edfd0, 0x1c4148),
        ("knowledge", false) => (0x126454, 0xe0f6f1),
        ("meetings", true) => (0xcab8ff, 0x3b3559),
        ("meetings", false) => (0x623c95, 0xf3edff),
        ("download", true) => (0xffcd83, 0x463b32),
        ("download", false) => (0x92500d, 0xfff2dc),
        _ => (p.accent, p.tint),
    };
    line()
        .size(px(38.))
        .justify_center()
        .flex_none()
        .text_color(rgb(ink))
        .bg(rgb(bg))
        .rounded_lg()
        .child(icon(key, 20.))
}

impl Desktop {
    fn file_shortcuts(&self, p: Palette, width: f32, cx: &Context<Self>) -> Div {
        let mut rows = stack().gap_3();
        let entries = [
            ("import", "filein", "导入文稿", "打开单份文稿进行核查"),
            ("workspace", "download", "导出文稿", "从工作区选稿并导出"),
            ("knowledge", "knowledge", "资料入库", "批量导入或扫描文件夹"),
            ("meetings", "meetings", "会议转写", "录音或导入音视频"),
        ];
        for group in entries.chunks(if width >= 960. {
            4
        } else if width >= 490. {
            2
        } else {
            1
        }) {
            let mut row = line().gap_3().items_stretch();
            for &(target, icon_name, title, description) in group {
                let id = string(&self.screen.desk, target).to_owned();
                row = row.child(
                    control(id.clone(), format!("{title}，{description}"))
                        .min_w_0()
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap_3()
                        .p_4()
                        .bg(rgb(p.paper))
                        .rounded_xl()
                        .border_1()
                        .border_color(rgb(p.line))
                        .hover(move |s| s.bg(rgb(p.tint)).border_color(rgb(p.accent)))
                        .child(tool_icon(p, icon_name))
                        .child(
                            stack()
                                .flex_1()
                                .gap_1()
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_size(px(16.))
                                        .child(title),
                                )
                                .child(caption(p, description)),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_color(rgb(p.muted))
                                .child(icon("upRight", 15.)),
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            if target == "import" {
                                this.choose_paths(&id, "select-draft", w, cx)
                            } else {
                                this.send_key(&id, true, w, cx)
                            }
                        })),
                );
            }
            rows = rows.child(row)
        }
        rows
    }

    fn download_speech_button(&self, model: &Value, cx: &Context<Self>) -> Stateful<Div> {
        let key = string(model, "download").to_owned();
        let name = string(model, "name").to_owned();
        let size = string(model, "size").to_owned();
        let found = model["detected"] == true;
        let label = if found {
            "补齐文件"
        } else {
            "下载模型"
        };
        button(key.clone(),label.to_owned(),false)
            .aria_label(format!("{label} {name}，约 {size}")).child(icon("download",16.))
            .on_click(cx.listener(move|this,_,window,cx|{
                if !this.ready{return;}
                let detail=format!("完整模型约 {size}。仅从魔搭社区下载缺失或校验失败的文件。完成后保留原来的转写设置，需要使用时再手动选用。");
                let result=window.prompt(PromptLevel::Info,&format!("下载 {name}？"),Some(&detail),&[
                    PromptButton::Cancel("取消".into()),PromptButton::Other("下载模型".into())
                ],cx);
                let screen=this.screen.id.clone();
                let key=key.clone();
                cx.spawn_in(window,async move|view,cx|{
                    if matches!(result.await,Ok(1)){
                        let _=view.update_in(cx,|this,w,cx|{
                            if this.screen.id==screen{this.send_key(&key,false,w,cx)}
                        });
                    }
                }).detach();
            }))
    }
    fn speech_row(&self, p: Palette, model: &Value, cx: &Context<Self>) -> Div {
        let name = string(model, "name");
        let selected = model["selected"] == true;
        let small = model["id"] == "small";
        let found = model["detected"] == true;
        let engine = self.screen.desk["engine"] == true;
        let summary = if small {
            "轻量版，适合口述交办和日常录音。"
        } else {
            "完整版，适合较复杂的会议发言。"
        };
        let title = line()
            .flex_wrap()
            .child(
                div()
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name.to_owned()),
            )
            .when(selected && engine, |s| {
                s.child(badge(
                    p,
                    if found {
                        "本机首选"
                    } else {
                        "首选 · 文件缺失"
                    },
                ))
            })
            .child(div().flex_1())
            .child(caption(p, string(model, "size").to_owned()));
        let mut row = stack()
            .gap_2()
            .p_4()
            .border_1()
            .rounded_lg()
            .border_color(rgb(if selected && engine { p.accent } else { p.line }))
            .child(title)
            .child(caption(p, summary).text_size(px(14.)))
            .when(selected, |s| {
                s.child(
                    line()
                        .child(caption(p, "取消选用会保留本机文件。"))
                        .child(div().flex_1())
                        .child(
                            self.command(string(model, "clear"), "取消选用", false, cx)
                                .aria_label(format!("取消选用，{name}")),
                        ),
                )
            });
        if engine {
            let check = string(model, "check");
            let check_label = if selected {
                "校验文件"
            } else {
                "校验并选用"
            };
            let actions = line()
                .flex_wrap()
                .pt_1()
                .child(
                    line()
                        .text_color(rgb(p.muted))
                        .child(icon(if found { "folder" } else { "download" }, 16.))
                        .child(caption(
                            p,
                            if found {
                                "检测到本机文件"
                            } else {
                                "未找到完整文件"
                            },
                        )),
                )
                .child(div().flex_1())
                .when(found, |row| {
                    row.child(
                        self.command(check, check_label, !selected, cx)
                            .aria_label(format!("{check_label}，{name}")),
                    )
                })
                .child(self.download_speech_button(model, cx));
            row = row.child(actions)
        }
        row
    }

    fn speech_models(&self, p: Palette, cx: &Context<Self>) -> Div {
        let d = &self.screen.desk;
        let engine = d["engine"] == true;
        let mut group = surface(p).p_5().gap_3().child(
            line()
                .flex_wrap()
                .child(section(p, "audio", "本机语音模型"))
                .child(div().flex_1())
                .child(badge(
                    p,
                    if engine {
                        "已包含转写引擎"
                    } else {
                        "未附带转写引擎"
                    },
                )),
        );
        if engine {
            group = group.child(caption(
                p,
                "只在确认下载后获取模型文件。下载和选用分开操作，本机转写时录音留在设备上。",
            ));
        } else {
            group = group.child(caption(
                p,
                "当前应用包无法使用本机转写。可在模型设置中配置云端转写账号。",
            ));
        }
        for model in items(d, "models") {
            group = group.child(self.speech_row(p, model, cx));
        }
        if engine {
            group = group.child(
                line()
                    .items_start()
                    .text_color(rgb(p.muted))
                    .child(div().pt(px(2.)).child(icon("verified", 16.)))
                    .child(
                        caption(
                            p,
                            "下载源为魔搭社区。支持断点续传，下载后按固定版本进行 SHA-256 校验。",
                        )
                        .flex_1(),
                    ),
            );
        }
        group.child(
            line()
                .flex_wrap()
                .pt_3()
                .border_t_1()
                .border_color(rgb(p.line))
                .child(
                    caption(p, "云端转写账号在模型设置中管理。")
                        .min_w(px(180.))
                        .flex_1(),
                )
                .child(
                    self.command(string(d, "settings"), "模型设置", false, cx)
                        .child(icon("settings", 16.)),
                ),
        )
    }

    fn supported_files(&self, p: Palette) -> Div {
        let mut panel = surface(p)
            .p_5()
            .gap_3()
            .child(section(p, "types", "文件格式"));
        for (key, title, formats) in [
            ("filein", "文稿导入", "DOCX、TXT、Markdown、PDF"),
            (
                "knowledge",
                "知识库及随附材料",
                "除文稿格式外，还支持 PPTX、CSV、XLS、XLSX、ODS。",
            ),
            ("download", "文稿导出", "Word 文档（DOCX）、纯文本（TXT）"),
            (
                "audio",
                "会议录音与音视频",
                "本机转写可读取系统能解码的音视频。",
            ),
        ] {
            panel = panel.child(
                stack()
                    .pt_3()
                    .gap_1()
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(
                        line()
                            .child(div().text_color(rgb(p.accent)).child(icon(key, 17.)))
                            .child(div().font_weight(FontWeight::MEDIUM).child(title)),
                    )
                    .child(caption(p, formats).pl(px(25.))),
            );
        }
        panel.child(
            stack()
                .gap_1()
                .p_3()
                .rounded_lg()
                .bg(rgb(p.canvas))
                .child(caption(
                    p,
                    "单份文档上限为 64 MiB。PDF 需要可提取的文本，扫描件请先识别文字。",
                )),
        )
    }

    pub(in crate::shell) fn tools_view(&self, width: f32, _height: f32, cx: &Context<Self>) -> Div {
        let p = palette(cx);
        let width = width.min(1400.);
        stack()
            .gap_4()
            .w_full()
            .max_w(px(width))
            .mx_auto()
            .child(self.file_shortcuts(p, width, cx))
            .child(work_row(
                width,
                self.speech_models(p, cx),
                self.supported_files(p),
            ))
    }
}
