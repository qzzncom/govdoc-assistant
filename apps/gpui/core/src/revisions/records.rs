use super::*;

struct Snapshot {
    task: String,
    version: String,
    number: String,
    title: String,
    body: String,
    format: Value,
    official: Value,
    rich: Value,
    metadata: Value,
    notes: Vec<[String; 2]>,
    date: String,
    estimated_layout: bool,
}

fn outcome_label(code: &str) -> Result<&str> {
    match code {
        "passed" => Ok("审稿通过"),
        "changes" => Ok("修改后复审"),
        "returned" => Ok("退回"),
        _ => bail!("审稿结果无效"),
    }
}

impl Service {
    fn snapshot(&self, id: &str) -> Result<Snapshot> {
        let [task, version, number, title, body, format, official, rich, metadata, notes, date, estimated] =
            self.rows::<12>(
                "SELECT r.task,r.version,cast(d.version_no AS TEXT),r.title,r.body,r.format,r.official,r.rich,
                        r.metadata,r.notes,r.locked_at,cast(r.estimated_layout AS TEXT)
                 FROM native_review_records r JOIN draft_versions d ON d.id=r.version
                 JOIN tasks t ON t.id=r.task WHERE t.deleted_at IS NULL AND r.id=?",
                [id],
            )?.pop().context("送审稿不存在，或原文稿已移入回收站")?;
        Ok(Snapshot {
            task,
            version,
            number,
            title,
            body,
            date,
            format: serde_json::from_str(&format)?,
            official: serde_json::from_str(&official)?,
            rich: serde_json::from_str(&rich)?,
            metadata: serde_json::from_str(&metadata)?,
            notes: serde_json::from_str(&notes)?,
            estimated_layout: estimated == "1",
        })
    }

    pub(super) fn lock_review(&mut self, version: &str) -> Result<Value> {
        let task = get(&self.active.state, "task").to_owned();
        let [title, latest_body, current, _] = self.latest(&task)?;
        let body: String = self
            .db
            .query_row(
                "SELECT content FROM draft_versions WHERE id=? AND task_id=?",
                [version, &task],
                |r| r.get(0),
            )
            .optional()?
            .context("所选版本不存在")?;
        ensure!(
            !body.trim().is_empty(),
            "请先保存有正文的版本，再锁定送审稿"
        );
        if let Some(id) = self
            .db
            .query_row(
                "SELECT id FROM native_review_records WHERE version=?",
                [version],
                |r| r.get::<_, String>(0),
            )
            .optional()?
        {
            return self.review_record_view(&id);
        }

        if version == current {
            no_unsaved_body(&self.db, &task, &current, &latest_body)?;
        }
        let saved = if version == current {
            None
        } else {
            self.rows::<4>(
                "SELECT title,metadata,format,official FROM native_version_context WHERE version=?",
                [version],
            )?
            .pop()
        };
        let estimated = version != current && saved.is_none();
        let [title, metadata, format, official] = if let Some(saved) = saved {
            saved
        } else {
            [
                title,
                self.task(&task)?.to_string(),
                self.draft_format(&task)?.values().to_string(),
                self.official_for(&task, &Value::Null)?.to_string(),
            ]
        };
        let rich = self.rich_at(version)?;
        let notes = self.rows::<2>(
            "SELECT excerpt,comment FROM native_comments WHERE version=? ORDER BY rowid",
            [version],
        )?;
        let id = uid();
        self.db.execute(
            "INSERT INTO native_review_records(id,task,version,title,body,format,metadata,
               official,rich,notes,locked_at,estimated_layout) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)",
            params![
                id,
                task,
                version,
                title,
                body,
                format,
                metadata,
                official,
                rich.to_string(),
                serde_json::to_string(&notes)?,
                now(),
                estimated
            ],
        )?;
        self.review_record_view(&id)
    }

    pub(super) fn review_record_view(&mut self, id: &str) -> Result<Value> {
        let snapshot = self.snapshot(id)?;
        let mut screen = Screen::new("workspace", &snapshot.title);
        let mut outcomes = Vec::new();
        for [status,note,date] in self.rows::<3>(
            "SELECT outcome,note,created FROM native_review_outcomes WHERE review=? ORDER BY id DESC",
            [id],
        )? {
            outcomes.push(json!({"label":outcome_label(&status)?,"note":note,"date":date}));
        }
        screen.state = json!({"record":id,"task":snapshot.task});
        screen.desk = json!({"kind":"review-record","identity":id,"date":snapshot.date,
            "version":snapshot.number,"body":snapshot.body,"notes":snapshot.notes,
            "outcomes":outcomes,"estimatedLayout":snapshot.estimated_layout,
            "back":screen.bind(&format!("revision-center:{}",snapshot.task))});
        let preview = documents::xml_with_details(
            &snapshot.title,
            &snapshot.body,
            documents::Format::default().with_values(&snapshot.format)?,
            &snapshot.official,
            &snapshot.rich,
        );
        screen.field("reviewNote", "审稿意见", "", "long");
        screen.button(
            "导出送审稿 Word",
            &format!("review-export:{id}"),
            "export-folder",
            "",
            "",
        );
        screen.button(
            "在 WPS 中打开送审稿",
            &format!("review-open-wps:{id}"),
            "export-folder",
            "",
            "",
        );
        screen.button(
            "另存为修订副本",
            &format!("review-fork:{id}"),
            "confirm",
            "",
            "",
        );
        for code in ["passed", "changes", "returned"] {
            screen.action(outcome_label(code)?, &format!("review-outcome:{id}/{code}"));
        }
        let mut response = self.show(screen);
        response["screen"]["scrollKey"] = json!(id);
        response["screen"]["previewDocument"] = json!(preview);
        Ok(response)
    }

    pub(super) fn save_review_outcome(&mut self, target: &str, values: &Value) -> Result<Value> {
        let (id, status) = target.split_once('/').context("审稿结果无效")?;
        ensure!(get(&self.active.state, "record") == id, "请重新打开送审稿");
        let label = outcome_label(status)?;
        let note = get(values, "reviewNote").trim();
        ensure!(note.chars().count() <= 4000, "审稿意见最多可填写 4000 字");
        ensure!(
            status == "passed" || !note.is_empty(),
            "请填写修改或退回的意见"
        );
        self.snapshot(id)?;
        self.db.execute(
            "INSERT INTO native_review_outcomes(review,outcome,note,created) VALUES(?,?,?,?)",
            params![id, status, note, now()],
        )?;
        let mut reply = self.review_record_view(id)?;
        reply["message"] = json!(format!("已记录审稿结果：{label}。"));
        Ok(reply)
    }

    pub(super) fn export_review(&self, id: &str, files: &[PathBuf], open: bool) -> Result<Value> {
        let [dir] = files else {
            bail!("请选择一个保存目录")
        };
        let s = self.snapshot(id)?;
        let file =
            documents::export_snapshot(dir, &s.title, &s.body, &s.format, &s.official, &s.rich)?;
        if open {
            return wps::open_export(&file);
        }
        Ok(
            json!({"message":format!("已导出锁定送审稿至 {}",file.display()),"fields":{"exportedPath":file}}),
        )
    }

    pub(super) fn fork_review(&mut self, id: &str) -> Result<Value> {
        let mut s = self.snapshot(id)?;
        let task = uid();
        let version = uid();
        let title = format!("{}（修订副本）", cut(&s.title, 150));
        s.metadata
            .as_object_mut()
            .context("文稿简报格式有误")?
            .insert("title".into(), json!(title));
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let date = now();
        ensure!(tx.execute(
            "INSERT INTO tasks(id,organization_id,title,doc_type,topic,requirements,source_document_ids_json,created_at,task_brief_json,generation_plan_json)
             SELECT ?1,organization_id,?2,doc_type,topic,requirements,source_document_ids_json,?3,?4,generation_plan_json
             FROM tasks WHERE id=?5 AND deleted_at IS NULL",
            params![task,title,date,s.metadata.to_string(),s.task],
        )? == 1, "原文稿已移入回收站");
        ensure!(tx.execute(
            "INSERT INTO draft_versions(id,task_id,version_no,origin,outline_json,content,evidence_pack_json,model_ref,created_at)
             SELECT ?1,?2,1,'user',outline_json,?3,evidence_pack_json,'',?4 FROM draft_versions WHERE id=?5",
            params![version,task,s.body,date,s.version],
        )? == 1,"送审版本已变更");
        for (prefix, data) in [("format", &s.format), ("official", &s.official)] {
            tx.execute(
                "INSERT INTO native_settings VALUES(?,?)",
                params![format!("{prefix}/{task}"), data.to_string()],
            )?;
        }
        rich::save(&tx, &version, &s.rich)?;
        for [excerpt, note] in s.notes {
            tx.execute(
                "INSERT INTO native_comments VALUES(?,?,?,?)",
                params![uid(), version, excerpt, note],
            )?;
        }
        tx.execute(
            "INSERT INTO native_changes VALUES(?,?)",
            params![version, format!("另存自锁定送审稿 V{}", s.number)],
        )?;
        tx.commit()?;
        self.edit(&task)
    }
}
