use super::*;

const DETAILS: [(&str, &str, &str); 5] = [
    ("when", "会议时间", "field"),
    ("place", "会议地点", "field"),
    ("host", "主持人", "field"),
    ("people", "参会人员", "long"),
    ("followup", "议定事项与责任分工", "long"),
];

impl Service {
    pub(super) fn meeting(&mut self, id: &str) -> Result<Value> {
        self.meeting_view(id, "", false)
    }

    fn meeting_view(&mut self, id: &str, query: &str, keep_panel: bool) -> Result<Value> {
        let (name, body, details) = if let Some(old) = id.strip_prefix("old/") {
            let raw:String=self.db.query_row("SELECT payload FROM meetings WHERE id=? AND json_extract(payload,'$.deletedAt') IS NULL",[old],|r|r.get(0))?;
            let data: Value = serde_json::from_str(&raw)?;
            let mut text = String::new();
            for clip in data["clips"].as_array().into_iter().flatten() {
                for u in clip["utterances"].as_array().into_iter().flatten() {
                    let id = get(u, "speaker");
                    let name = get(&data["speakers"], id).trim();
                    let speaker = if name.is_empty() { id } else { name };
                    text.push_str(&format!("{speaker}：{}\n", get(u, "text")));
                }
            }
            (get(&data, "title").to_owned(), text, json!({}))
        } else if id.is_empty() {
            (String::new(), String::new(), json!({}))
        } else {
            let [title, body, raw] = self
                .rows(
                    "SELECT m.title,m.body,coalesce(d.info,'{}') FROM native_meetings m
                 LEFT JOIN native_meeting_details d ON d.meeting=m.id
                 WHERE m.id=? AND m.id NOT IN (SELECT meeting FROM native_meeting_trash)",
                    [id],
                )?
                .pop()
                .context("会议不存在或已移入回收站")?;
            (title, body, serde_json::from_str(&raw)?)
        };
        let mut s = Screen::new(
            "meetings",
            if name.is_empty() {
                "会议整理"
            } else {
                &name
            },
        );
        s.field("title", "会议名称", &name, "field");
        s.field("message", "会议实录", &body, "paper");
        for (key, label, kind) in DETAILS {
            s.field(key, label, get(&details, key), kind)
        }
        s.field("findMeeting", "搜索会议名称", query, "field");
        s.button("导入音视频", "audio-files", "select-files", "", "");
        s.button("导入文档", "import-minutes", "select-files", "", "");
        s.action("保存记录", &format!("save-meeting:{id}"));
        s.primary("保存并整理纪要", &format!("minutes:{id}"));
        let mut recent = vec![];
        for [key, title, updated, chars] in self.rows(
            "SELECT id,title,strftime('%Y-%m-%d %H:%M',stamp,'localtime'),chars FROM (
                SELECT id,title,updated AS stamp,cast(length(body) AS text) AS chars
                FROM native_meetings WHERE id NOT IN (SELECT meeting FROM native_meeting_trash)
                UNION ALL
                SELECT 'old/'||id,json_extract(payload,'$.title'),updated_at,NULL FROM meetings
                WHERE json_extract(payload,'$.deletedAt') IS NULL
            ) ORDER BY stamp DESC, id",
            [],
        )? {
            let legacy = key.starts_with("old/");
            let mut row = json!({
                "title":title, "updated":updated, "chars":chars,
                "key":s.bind(&format!("meeting:{key}")), "current":key == id, "legacy":legacy
            });
            if !legacy {
                row["trash"] = json!(s.bind(&format!("trash-meeting:{key}")));
            }
            recent.push(row);
        }
        // Rebuilding the action keys must not reset the selected tab or its scroll position.
        let identity = if keep_panel {
            self.active.desk["identity"].clone()
        } else {
            json!(s.id)
        };
        s.state = json!({"meeting":id});
        s.desk = json!({"kind":"conference","identity":identity,"recent":recent,
            "legacy":id.starts_with("old/"),"saved":!id.is_empty()});
        Ok(self.show(s))
    }

    fn trash_meeting(&mut self, id: &str, v: &Value) -> Result<Value> {
        let command = format!("trash-meeting:{id}");
        ensure!(
            !id.is_empty()
                && !id.starts_with("old/")
                && self.active.actions.get(get(v, "_confirmedMeeting")) == Some(&command),
            "请在会议列表中确认本次操作"
        );
        ensure!(
            self.active.blocks.iter().all(|b| {
                let key = get(b, "key");
                key == "findMeeting"
                    || !matches!(get(b, "kind"), "field" | "paper" | "long")
                    || get(v, key) == get(b, "value")
            }),
            "当前会议有未保存的修改，请先保存记录"
        );
        self.check()?;
        let changed = self.db.execute(
            "INSERT INTO native_meeting_trash(meeting,deleted_at)
             SELECT id,? FROM native_meetings WHERE id=?
             ON CONFLICT(meeting) DO NOTHING",
            params![now(), id],
        )?;
        ensure!(changed == 1, "会议状态已更新，请重新打开会议列表");
        let current = get(&self.active.state, "meeting").to_owned();
        let open = if current == id { "" } else { &current };
        let mut result = self.meeting_view(open, get(v, "findMeeting"), true)?;
        result["message"] = json!("会议记录已移入回收站。可在左侧「回收站」中恢复或彻底删除。");
        Ok(result)
    }

    pub(super) fn meeting_action(
        &mut self,
        act: &str,
        id: &str,
        v: &Value,
        files: &[PathBuf],
    ) -> Result<Value> {
        match act {
            "meeting" => self.meeting_view(id, get(v, "findMeeting"), false),
            "trash-meeting" => self.trash_meeting(id, v),
            "audio-files" => self.route_audio(files, v),
            "import-minutes" => {
                ensure!(!files.is_empty(), "请选择要导入的会议文档");
                let mut body = get(v, "message").to_owned();
                for file in files {
                    self.check()?;
                    let text = documents::extract(file)?;
                    ensure!(
                        !text.trim().is_empty(),
                        "文档没有可读取的文字，请先识别扫描件"
                    );
                    if !body.trim().is_empty() {
                        body.push_str("\n\n")
                    }
                    body.push_str(text.trim());
                    ensure!(
                        body.len() <= 2 * 1024 * 1024,
                        "会议记录超过 2 MiB，请分段导入"
                    );
                }
                Ok(
                    json!({"fields":{"message":body},"message":"已将文档文字附在实录末尾，请核对后保存。"}),
                )
            }
            "save-meeting" | "minutes" => {
                let title = required(v, "title", "会议名称")?;
                required(v, "message", "会议实录")?;
                let body = get(v, "message");
                let create = id.is_empty() || id.starts_with("old/");
                let mid = if create { uid() } else { id.to_owned() };
                let mut details = json!({});
                let mut materials = String::new();
                for (key, label, _) in DETAILS {
                    let value = get(v, key).trim();
                    if !value.is_empty() {
                        details[key] = json!(value);
                        materials.push_str(&format!("【{label}】\n{value}\n\n"));
                    }
                }
                let tx = self.db.transaction()?;
                if create {
                    tx.execute(
                        "INSERT INTO native_meetings(id,title,body,updated) VALUES(?,?,?,?)",
                        params![mid, title, body, now()],
                    )?;
                } else {
                    ensure!(
                        tx.execute(
                            "UPDATE native_meetings SET title=?,body=?,updated=? WHERE id=?
                             AND id NOT IN (SELECT meeting FROM native_meeting_trash)",
                            params![title, body, now(), mid],
                        )? == 1,
                        "会议不存在或已移入回收站，请到左侧「回收站」查看"
                    );
                }
                tx.execute("INSERT INTO native_meeting_details(meeting,info) VALUES(?,?) ON CONFLICT(meeting) DO UPDATE SET info=excluded.info",params![mid,details.to_string()])?;
                tx.commit()?;
                if act == "minutes" {
                    let name = if title.ends_with("纪要") {
                        title.to_owned()
                    } else {
                        format!("{title}纪要")
                    };
                    materials.push_str("【会议实录】\n");
                    materials.push_str(body);
                    self.form(json!({"title":name,"docType":"纪要","topic":"梳理会议共识、议定事项、责任分工与期限。待定事项单列，不得将讨论意见写成决定。","materials":materials}))
                } else {
                    self.meeting_view(&mid, get(v, "findMeeting"), true)
                }
            }
            _ => bail!("不支持的会议操作"),
        }
    }
}
