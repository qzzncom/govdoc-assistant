use super::*;
const DOCUMENT_TYPES: &str = "决议 决定 命令（令） 公报 公告 通告 意见 通知 通报 报告 请示 批复 议案 函 纪要 工作总结 工作计划 讲话稿 汇报材料 调研报告 信息简报 制度 其他";

impl Service {
    pub(super) fn assignment(&mut self) -> Result<Value> {
        let mut s = Screen::new("assignment", "智能交办");
        s.desk = json!({"kind":"dispatch"});
        s.field("message", "交办要求", "", "long");
        let mut types = vec![["auto".into(), "根据交办内容判断".into()]];
        types.extend(
            DOCUMENT_TYPES
                .split_whitespace()
                .map(|w| [w.into(), w.into()]),
        );
        s.choice("docType", "文种", types, "auto");
        s.field("recipients", "行文对象", "", "field");
        s.field("constraints", "时限与其他要求", "", "long");
        s.field("query", "知识库检索词", "", "field");
        s.field("materials", "随附材料", "", "long");
        s.button("导入材料", "attach", "select-files", "", "filein");
        s.primary("整理简报", "brief");
        Ok(self.show(s))
    }
    pub(super) fn composer(&self, s: &mut Screen) {
        s.field("message", "交办要求", "", "long");
        s.primary("整理简报", "brief");
        for kind in ["通知", "请示", "报告", "函", "纪要", "工作总结"] {
            s.button(
                kind,
                &format!("start-kind:{kind}"),
                "doc-kind",
                "",
                "document",
            );
        }
    }
    pub(super) fn tasks(&mut self, page: &str, filter: &str) -> Result<Value> {
        if page != "home" {
            return self.shelf(page, "all", filter, "recent", 0, "");
        }
        let mut s = Screen::new("home", "工作台");
        self.composer(&mut s);
        let count = |sql: &str| self.db.query_row(sql, [], |row| row.get::<_, i64>(0));
        let drafts = count("SELECT count(*) FROM tasks WHERE deleted_at IS NULL")?;
        let sources = count(
            "SELECT count(*) FROM native_sources WHERE id NOT IN (SELECT entry FROM native_directory_trash WHERE kind='source')",
        )? + count(
            "SELECT count(*) FROM documents d WHERE d.security_level IN ('public','internal') AND json_extract(d.metadata_json,'$.taskMaterialSessionId') IS NULL AND NOT EXISTS(SELECT 1 FROM task_material_items m WHERE m.document_id=d.id) AND NOT EXISTS(SELECT 1 FROM native_sources n WHERE n.path=d.source_path)",
        )?;
        let meetings = count(
            "SELECT count(*) FROM native_meetings WHERE id NOT IN (SELECT meeting FROM native_meeting_trash)",
        )? + count(
            "SELECT count(*) FROM meetings WHERE json_extract(payload,'$.deletedAt') IS NULL",
        )?;
        let skills = SKILLS.len() as i64
            + count("SELECT count(*) FROM native_rules WHERE NOT EXISTS
                (SELECT 1 FROM native_directory_trash d WHERE d.kind='rule' AND d.entry=native_rules.id)")?;
        for (route, label, detail) in [
            (
                "workspace",
                "文稿工作区",
                if drafts > 0 {
                    format!("{drafts} 份文稿")
                } else {
                    "新建与管理文稿".into()
                },
            ),
            (
                "knowledge",
                "知识库",
                if sources > 0 {
                    format!("{sources} 份本地资料")
                } else {
                    "导入与检索资料".into()
                },
            ),
            (
                "meetings",
                "会议整理",
                if meetings > 0 {
                    format!("{meetings} 份会议记录")
                } else {
                    "录音转写与纪要".into()
                },
            ),
            ("learning", "技能中心", format!("{skills} 项写作技能")),
        ] {
            s.button(label, &format!("go:{route}"), "shortcut", &detail, route);
        }
        s.button("查看全部", "go:workspace", "header-link", "", "");
        let rows=self.rows::<5>("SELECT id,title,doc_type,substr(coalesce((SELECT max(created_at) FROM draft_versions WHERE task_id=t.id),created_at),1,10),cast(coalesce((SELECT max(version_no) FROM draft_versions WHERE task_id=t.id),0) AS text) FROM tasks t WHERE deleted_at IS NULL AND instr(title,?)>0 ORDER BY coalesce((SELECT max(created_at) FROM draft_versions WHERE task_id=t.id),created_at) DESC LIMIT ?",params![filter,5])?;
        for [id, title, kind, date, version] in rows {
            s.item(
                &title,
                &format!("edit:{id}"),
                &format!("{kind}   ·   V{version}   ·   {date}"),
            );
        }
        Ok(self.show(s))
    }
    pub(super) fn form(&mut self, mut v: Value) -> Result<Value> {
        let mut s = Screen::new("new", "填写任务简报");
        let private = v.as_object_mut().context("表单无效")?;
        let view = private
            .remove("_view")
            .and_then(|v| v.as_str()?.parse::<usize>().ok())
            .unwrap_or_default();
        let method = private
            .remove("_method")
            .and_then(|v| v.as_str()?.parse::<usize>().ok())
            .unwrap_or_default();
        let tab = private.remove("_tab").unwrap_or(json!(view));
        s.desk = json!({"kind":"brief","tab":tab,"method":method,"searched":v["hits"].is_array()});
        s.panel("写作任务");
        s.field("title", "公文标题", get(&v, "title"), "field");
        let types = DOCUMENT_TYPES;
        s.choice(
            "docType",
            "文种",
            types
                .split_whitespace()
                .map(|w| [w.into(), w.into()])
                .collect(),
            if get(&v, "docType").is_empty() {
                "通知"
            } else {
                get(&v, "docType")
            },
        );
        let mut orgs = vec![[String::new(), "暂不指定".into()]];
        orgs.extend(self.rows::<2>(
            "SELECT id,full_name FROM organizations WHERE id!='rust-personal' AND NOT EXISTS
                (SELECT 1 FROM native_directory_trash d WHERE d.kind='org' AND d.entry=organizations.id)
             ORDER BY updated_at DESC", [])?);
        s.choice("org", "起草单位", orgs, get(&v, "org"));
        s.field("recipients", "行文对象", get(&v, "recipients"), "field");
        s.field("topic", "背景与写作目标", get(&v, "topic"), "long");
        s.field(
            "constraints",
            "篇幅、时限与其他要求",
            get(&v, "constraints"),
            "long",
        );
        s.panel("本次写作素材");
        s.field("materials", "参考材料", get(&v, "materials"), "long");
        s.button("选择本次素材", "attach", "select-files", "", "");
        s.field("query", "知识库检索词", get(&v, "query"), "field");
        s.action("搜索", "rag");
        if let Some(hits) = v.get("hits").and_then(Value::as_array) {
            for (i, h) in hits.iter().enumerate() {
                s.item(
                    &format!("加入 · {}", get(h, "source")),
                    &format!("include:{i}"),
                    get(h, "body"),
                );
            }
        }
        s.panel("起草方式");
        let mut skills = vec![[String::new(), "不使用专项规则".into()]];
        for (i, (manifest, _)) in SKILLS.iter().enumerate() {
            let m: Value = serde_json::from_str(manifest)?;
            skills.push([format!("builtin/{i}"), get(&m, "name").into()]);
        }
        skills.extend(self.rows::<2>(
            "SELECT id,label FROM native_rules WHERE NOT EXISTS
                (SELECT 1 FROM native_directory_trash d WHERE d.kind='rule' AND d.entry=native_rules.id)
             ORDER BY rowid DESC", [])?);
        s.choice("skill", "写作技能", skills, get(&v, "skill"));
        let models = self.providers()?;
        let writer = self.setting("writer")?;
        let configured = !models.is_empty();
        if configured {
            s.choice(
                "model",
                "写作模型",
                models,
                if get(&v, "model").is_empty() {
                    writer.as_str()
                } else {
                    get(&v, "model")
                },
            );
        } else {
            s.text("还没有可用的写作模型。可连接本机、内网或云端模型，也可以直接手写。");
            s.action("配置写作模型", "configure-writer");
        }
        s.field("outline", "提纲（可编辑）", get(&v, "outline"), "long");
        if configured {
            s.action("拟定提纲", "outline");
            s.primary("生成正文", "generate");
            s.action("DSH 深度起草与复核", "deep");
            s.action("手动撰写", "manual");
            s.text("发送前可预览材料。可选支持工具调用的模型服务，也可复用已登录的 DSH 或 Codex 客户端。初稿会单独保存，方便与会审后的修订稿对照。");
        } else {
            s.primary("手动撰写", "manual");
        }
        v.as_object_mut().context("表单无效")?.remove("apiKey");
        s.state = v;
        Ok(self.show(s))
    }
    pub(super) fn create_task(&mut self, v: &Value, body: &str, model: &str) -> Result<Value> {
        let title = required(v, "title", "标题")?;
        let id = uid();
        let t = now();
        let tx = self.db.transaction()?;
        let mut org = get(v, "org");
        if org.is_empty() {
            org = "rust-personal";
            tx.execute("INSERT OR IGNORE INTO organizations(id,full_name,profile_json,local_only_json,created_at,updated_at) VALUES('rust-personal','个人写作','{}','[]',?1,?1)",[&t])?;
        }
        let mut meta = v.clone();
        for k in ["hits", "query", "apiKey", "_view", "_method", "_tab"] {
            meta.as_object_mut().context("表单错误")?.remove(k);
        }
        let evidence = trace::pack(&meta);
        if trace::contains_internal(&meta) && !trace::internal(&meta) {
            meta["securityLevel"] = json!("internal");
        }
        meta["evidenceSources"] = evidence["sources"].clone();
        tx.execute("INSERT INTO tasks(id,organization_id,title,doc_type,topic,requirements,source_document_ids_json,created_at,task_brief_json) VALUES(?,?,?,?,?,?,?,?,?)",params![id,org,title,get(v,"docType"),get(v,"topic"),get(v,"constraints"),trace::source_ids(&evidence).to_string(),t,meta.to_string()])?;
        tx.execute("INSERT INTO draft_versions(id,task_id,version_no,origin,outline_json,content,evidence_pack_json,model_ref,created_at) VALUES(?,?,1,?,?,?,?,?,?)",params![uid(),id,if model.is_empty(){"user"}else{"ai"},json!([get(v,"outline")]).to_string(),body,evidence.to_string(),model,t])?;
        tx.commit()?;
        self.edit(&id)
    }
    pub(super) fn latest(&self, task: &str) -> Result<[String; 4]> {
        self.rows("SELECT t.title,d.content,d.id,cast(d.version_no as text) FROM tasks t LEFT JOIN draft_versions d ON d.task_id=t.id WHERE t.id=? AND t.deleted_at IS NULL ORDER BY d.version_no DESC LIMIT 1",[task])?.pop().context("未找到该文稿")
    }
    pub(super) fn draft_format(&self, task: &str) -> Result<documents::Format> {
        let raw = self.setting(&format!("format/{task}"))?;
        let default = documents::Format::default();
        Ok(serde_json::from_str(&raw)
            .ok()
            .and_then(|values| default.with_values(&values).ok())
            .unwrap_or_default())
    }
    pub(super) fn edit(&mut self, task: &str) -> Result<Value> {
        let [title, body, version, n] = self.latest(task)?;
        let mut s = Screen::new("workspace", &title);
        let temp = self
            .rows::<2>("SELECT base,body FROM native_recovery WHERE task=?", [task])?
            .pop();
        let saved_rich = self.rich_at(&version)?;
        let recovered_rich = self.recovery_rich(task)?;
        let recovery = temp.as_ref().filter(|[base, content]| {
            base == &version
                && (content != &body || recovered_rich.as_ref().is_some_and(|r| r != &saved_rich))
        });
        if recovery.is_some() {
            s.panel("已恢复本机临时草稿，请保存为新版本或放弃临时改动。");
            s.button(
                "放弃临时改动",
                &format!("discard:{task}"),
                "confirm",
                "",
                "",
            );
        }
        s.draft = Some((task.into(), version.clone()));
        s.desk = json!({"kind":"editor","version":if n.is_empty(){"0"}else{&n}, "recovery":recovery.is_some(),
            "back":s.bind("go:workspace"),"delete":s.bind(&format!("delete:{task}"))});
        s.desk["rich"] = match recovery {
            Some([_, text]) => {
                recovered_rich.unwrap_or_else(|| rich::remap(&saved_rich, &body, text))
            }
            None => saved_rich,
        };
        s.desk["reviewCenter"] = json!(s.bind(&format!("revision-center:{task}")));
        s.desk["rename"] = json!(s.bind(&format!("rename-draft:{task}")));
        s.group(
            &format!(
                "正文 · V{} · {} 字",
                if n.is_empty() { "0" } else { &n },
                body.chars().count()
            ),
            "editor",
            "paper",
        );
        s.field(
            "content",
            "正文",
            recovery.map(|p| p[1].as_str()).unwrap_or(&body),
            "paper",
        );
        s.primary("保存新版本", &format!("save:{task}"));
        s.action("版式预览", &format!("preview:{task}"));
        s.button(
            "导出 Word",
            &format!("docx:{task}"),
            "export-folder",
            "",
            "",
        );
        s.button(
            "导出到 WPS",
            &format!("wps:{task}"),
            "export-folder",
            "",
            "document",
        );
        s.group("改动", "editor", "inspector");
        s.field("reason", "修改理由", "", "long");
        s.primary("保存修改", &format!("save:{task}"));
        s.group("意见", "editor", "inspector");
        s.field(
            "suggestion",
            "选中文字后记录意见，未选中时针对全文",
            "",
            "long",
        );
        s.action("记录意见", &format!("comment:{task}"));
        s.action("按意见修订", &format!("revise:{task}"));
        for [excerpt, comment] in self.rows(
            "SELECT excerpt,comment FROM native_comments WHERE version=? AND version<>'' ORDER BY rowid DESC",
            [&version],
        )? {
            s.blocks
                .push(json!({"kind":"annotation","label":comment,"detail":excerpt}));
        }
        s.group("审稿", "editor", "inspector");
        s.action("本地核查", &format!("check:{task}"));
        s.action("模型会审", &format!("review:{task}"));
        s.text("数字、政策与职务等高风险信息须人工确认。");
        let meta = self.task(task)?;
        s.text(get(&meta, "review"));
        s.group("版本", "editor", "inspector");
        for [id,no,reason,date,origin] in self.rows(
            "SELECT d.id,cast(version_no as text),reason,strftime('%Y-%m-%d %H:%M',created_at,'localtime'),origin
             FROM draft_versions d LEFT JOIN native_changes c ON c.draft=d.id WHERE task_id=? ORDER BY version_no DESC",[task])?{
             let author=if origin=="user"{"手动编辑"}else{"模型起草"};
             s.button(&format!("V{no}   {}",if id==version{"当前版本"}else{author}),&format!("version:{id}"),"list",&format!("{date}  {reason}"),"history");
        }
        s.group("排版", "editor", "inspector");
        s.text("首行缩进在 A4 预览和 WPS、Word 导出中生效。按母版导出沿用母版样式。");
        s.action("保存排版", &format!("save-format:{task}"));
        s.button(
            "另存为 Word 文档",
            &format!("docx:{task}"),
            "export-folder",
            "",
            "",
        );
        s.button(
            "导出纯文本",
            &format!("txt:{task}"),
            "export-folder",
            "",
            "",
        );
        s.button(
            "选择 DOCX 母版",
            &format!("template:{task}"),
            "select-files",
            "",
            "",
        );
        s.field("template", "母版路径", "", "field");
        s.text("母版正文用独立段落 {{BODY}}。也可使用 {{TITLE}}、{{HEADER}}、{{DOC_NO}}、{{SIGNER}}、{{RECIPIENT}}、{{ATTACHMENTS}}、{{ISSUER}}、{{DATE}}、{{IMPRINT}}。");
        s.action("预览母版", &format!("preview-template:{task}"));
        s.button(
            "按母版导出",
            &format!("export-template:{task}"),
            "export-folder",
            "",
            "",
        );
        s.button(
            "母版导出到 WPS",
            &format!("wps-template:{task}"),
            "export-folder",
            "",
            "",
        );
        let official = self.official_for(task, &Value::Null)?;
        s.group("发文", "editor", "inspector");
        for (key, label, kind) in official::FIELDS {
            s.field(key, label, get(&official, key), kind);
        }
        s.action("保存发文信息", &format!("save-official:{task}"));
        s.desk["official"] = official;
        s.desk["docType"] = json!(self.db.query_row(
            "SELECT doc_type FROM tasks WHERE id=?",
            [task],
            |r| r.get::<_, String>(0)
        )?);
        s.desk["format"] = self.draft_format(task)?.values();
        if !get(&meta, "materials").is_empty() {
            s.panel("本次材料");
            s.text(get(&meta, "materials"));
        }
        s.state = json!({"task":task,"title":title});
        Ok(self.show(s))
    }
    fn trash_document(&mut self, id: &str, v: &Value) -> Result<Value> {
        ensure!(self.active.page == "workspace", "请在文稿工作区操作");
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        ensure!(
            tx.execute(
                "UPDATE tasks SET deleted_at=? WHERE id=? AND deleted_at IS NULL",
                params![now(), id]
            )? == 1,
            "文稿已移出工作区，请刷新列表"
        );
        // Carry the last keystroke across a move even if a checkpoint is still queued.
        if let Some((task, base)) = &self.active.draft {
            ensure!(task == id, "请重新打开文稿");
            if let Some(body) = v["content"].as_str() {
                rich::checkpoint(&tx, task, base, body, v)?;
            }
        }
        tx.commit()?;
        let mut reply = if self.active.draft.is_some() {
            self.tasks("workspace", "")?
        } else {
            let state = &self.active.state;
            let tab = get(state, "tab").to_owned();
            let sort = get(state, "sort").to_owned();
            let offset = state["offset"].as_u64().unwrap_or(0) as usize;
            self.shelf("workspace", &tab, get(v, "query"), &sort, offset, "")?
        };
        reply["message"] = json!("文稿已移入回收站，可在左侧「回收站」中还原。");
        Ok(reply)
    }
    pub(super) fn write_action(
        &mut self,
        act: &str,
        id: &str,
        v: &Value,
        files: &[PathBuf],
    ) -> Result<Value> {
        if let Some((task, base)) = &self.active.draft {
            let [_, saved, current, _] = self.latest(task)?;
            ensure!(&current == base, "已有新版本，请重新打开");
            if !matches!(
                act,
                "save"
                    | "save-format"
                    | "save-official"
                    | "docx"
                    | "wps"
                    | "txt"
                    | "preview"
                    | "discard"
                    | "template"
                    | "preview-template"
                    | "export-template"
                    | "wps-template"
                    | "delete"
            ) && (get(v, "content") != saved || self.rich_for(task, v)? != self.rich_at(base)?)
            {
                bail!("请先保存当前改动，再进行此操作")
            }
        }
        match act {
            "configure-writer" => {
                let mut form = v.clone();
                trace::retain_selected(&self.active.state, &mut form);
                if let Some(hits) = self.active.state.get("hits") {
                    form["hits"] = hits.clone()
                }
                let result = self.models("new")?;
                self.active.state = json!({"returnToForm":form});
                Ok(result)
            }
            "start-kind" => self.form(json!({"docType":id,"topic":get(v,"message")})),
            "brief" | "rag" => {
                let mut data = v.clone();
                let query = if act == "brief" {
                    let message = required(v, "message", "交办要求")?;
                    let kind = match get(v, "docType") {
                        "" | "auto" => DOCUMENT_TYPES
                            .split_whitespace()
                            .filter(|t| *t != "其他")
                            .filter_map(|t| message.find(t).map(|at| (at, t)))
                            .min_by_key(|(at, _)| *at)
                            .map(|(_, t)| t)
                            .unwrap_or("通知"),
                        selected => selected,
                    };
                    let query = if get(v, "query").trim().is_empty() {
                        cut(message, 60)
                    } else {
                        get(v, "query").trim().to_owned()
                    };
                    data = json!({"title":cut(message.lines().next().unwrap_or_default(),28),"topic":message,
                        "docType":kind,"query":query,"materials":get(v,"materials"),
                        "recipients":get(v,"recipients"),"constraints":get(v,"constraints")});
                    query
                } else {
                    required(v, "query", "检索词")?.into()
                };
                trace::retain_selected(&self.active.state, &mut data);
                data["hits"] = json!(
                    self.trace_hits(&query)?
                        .into_iter()
                        .take(8)
                        .collect::<Vec<_>>()
                );
                if act == "rag" {
                    data["_tab"] = json!(1)
                }
                self.form(data)
            }
            "include" => {
                let h = &self.active.state["hits"][id.parse::<usize>()?];
                required(h, "text", "引用片段")?;
                let entry = trace::entry(h);
                ensure!(!get(v, "materials").contains(&entry), "已经加入本次素材");
                let before = get(v, "materials");
                let updated = if before.trim().is_empty() {
                    entry
                } else {
                    format!("{before}\n\n{entry}")
                };
                let source = h.clone();
                trace::append(&mut self.active.state, source);
                Ok(json!({"fields":{"materials":updated},"message":"已加入本次材料"}))
            }
            "manual" => {
                let mut data = v.clone();
                trace::retain_selected(&self.active.state, &mut data);
                self.create_task(&data, get(v, "outline"), "")
            }
            "outline" | "generate" | "deep" => {
                required(v, "title", "标题")?;
                required(v, "topic", "任务要求")?;
                let mut data = v.clone();
                trace::retain_selected(&self.active.state, &mut data);
                if let Some(hits) = self.active.state.get("hits") {
                    data["hits"] = hits.clone()
                }
                self.prepare_prompt(act, "", &data)
            }
            "revise" | "review" => self.prepare_prompt(act, id, v),
            "check" => self.review_page(id, ""),
            "edit" => self.edit(id),
            "save" => {
                required(v, "content", "正文")?;
                let body = get(v, "content");
                let rich = self.rich_for(id, v)?;
                let [_, prior, base, _] = self.latest(id)?;
                let official = self.official_for(id, v)?;
                ensure!(
                    body != prior
                        || rich != self.rich_at(&base)?
                        || official != self.official_for(id, &Value::Null)?,
                    "正文没有变化"
                );
                let format = if documents::Format::is_present(v) {
                    Some(self.draft_format(id)?.with_values(v)?.values().to_string())
                } else {
                    None
                };
                self.save_version_with_format(
                    id,
                    body,
                    get(v, "reason"),
                    "",
                    format.as_deref(),
                    Some(&rich),
                    Some(&official),
                )?;
                self.edit(id)
            }
            "comment" => {
                let suggestion = required(v, "suggestion", "意见")?;
                let [_, body, version, _] = self.latest(id)?;
                ensure!(!version.is_empty(), "请先保存首个版本，再记录意见");
                let a = get(v, "start").parse::<usize>().unwrap_or(0);
                let b = get(v, "end").parse::<usize>().unwrap_or(0);
                let selected = if self.active.page == "review"
                    && let Ok(index) = get(v, "anchor").parse::<usize>()
                {
                    ensure!(
                        self.active.desk["identity"] == version,
                        "正文版本已更新，请重新核查"
                    );
                    let mark = &self.active.desk["issues"][index];
                    let line = mark["line"].as_u64().context("请选择核查项")? + 1;
                    format!("第 {line} 行 · {}", get(mark, "label"))
                } else if b > a {
                    String::from_utf16_lossy(
                        &body.encode_utf16().skip(a).take(b - a).collect::<Vec<_>>(),
                    )
                } else {
                    "全文".into()
                };
                self.db.execute(
                    "INSERT INTO native_comments VALUES(?,?,?,?)",
                    params![uid(), version, selected, suggestion],
                )?;
                if self.active.page == "review" {
                    let advice = get(&self.active.desk, "advice").to_owned();
                    self.review_page(id, &advice)
                } else {
                    self.edit(id)
                }
            }
            "discard" => {
                self.db
                    .execute("DELETE FROM native_recovery WHERE task=?", [id])?;
                self.edit(id)
            }
            "version" => {
                let [task,old,no]=self.rows("SELECT task_id,content,cast(version_no as text) FROM draft_versions WHERE id=?",[id])?.pop().context("版本不存在")?;
                self.comparison(&task, id, &old, &no)
            }
            "revert" => {
                let [task, body] = self
                    .rows(
                        "SELECT task_id,content FROM draft_versions WHERE id=?",
                        [id],
                    )?
                    .pop()
                    .context("历史版本不存在")?;
                self.save_version_with_format(
                    &task,
                    &body,
                    "从历史版本恢复",
                    "",
                    None,
                    Some(&self.rich_at(id)?),
                    None,
                )?;
                self.edit(&task)
            }
            "delete" => self.trash_document(id, v),
            "save-format" => {
                let format = self.draft_format(id)?.with_values(v)?.values();
                self.set(&format!("format/{id}"), &format.to_string())?;
                self.active.desk["format"] = format;
                Ok(json!({"message":"已保存此文稿的排版设置","fields":{"_formatSaved":"1"}}))
            }
            "save-official" => {
                let official = self.official_for(id, v)?;
                self.set(&format!("official/{id}"), &official.to_string())?;
                self.active.desk["official"] = official;
                Ok(json!({"message":"已保存此文稿的发文信息","fields":{"_officialSaved":"1"}}))
            }
            "preview" => {
                required(v, "content", "正文")?;
                let format = self.draft_format(id)?.with_values(v)?;
                let official = self.official_for(id, v)?;
                let rich = self.rich_for(id, v)?;
                Ok(
                    json!({"document":documents::xml_with_details(&self.latest(id)?[0],get(v,"content"),format,&official,&rich)}),
                )
            }
            "template" => {
                ensure!(
                    files.len() == 1 && documents::ext(&files[0]) == "docx",
                    "请选择一份 DOCX 母版"
                );
                Ok(json!({"fields":{"template":files[0]}}))
            }
            "preview-template" | "export-template" | "wps-template" => {
                required(v, "content", "正文")?;
                let task = self.task(id)?;
                let [title, _, _, _] = self.latest(id)?;
                let official = self.official_for(id, v)?;
                let rich = self.rich_for(id, v)?;
                let master = template::Master::open(
                    Path::new(required(v, "template", "模板路径")?),
                    &[
                        ("{{TITLE}}", &title),
                        ("{{HEADER}}", get(&official, "officialHeader")),
                        ("{{DOC_NO}}", get(&official, "officialCode")),
                        ("{{SIGNER}}", get(&official, "officialSigner")),
                        ("{{ATTACHMENTS}}", get(&official, "officialAttachments")),
                        ("{{ISSUER}}", get(&official, "issuer")),
                        ("{{DATE}}", get(&official, "date")),
                        ("{{IMPRINT}}", get(&official, "officialImprint")),
                        ("{{RECIPIENT}}", get(&task, "recipients")),
                        ("{{BODY}}", get(v, "content")),
                    ],
                    &rich,
                )?;
                let warning = master.warning();
                if act == "preview-template" {
                    return Ok(json!({"document":master.preview(),"message":warning}));
                }
                let dir = files.first().context("请选择导出目录")?;
                let path = master.export(dir)?;
                if act == "wps-template" {
                    let mut response = wps::open_export(&path)?;
                    if !warning.is_empty() {
                        response["message"] =
                            json!(format!("{}。{warning}", get(&response, "message")));
                    }
                    return Ok(response);
                }
                let mut message = format!("已按母版导出至 {}", path.display());
                if !warning.is_empty() {
                    message.push_str(&format!("。{warning}"));
                }
                Ok(json!({"message":message}))
            }
            "docx" | "wps" | "txt" => {
                let dir = files.first().context("请选择导出文件夹")?;
                required(v, "content", "正文")?;
                let [title, _, _, _] = self.latest(id)?;
                let body = get(v, "content");
                let path = if act == "txt" {
                    documents::export_file(dir, &title, body, None)?
                } else {
                    let layout = self.draft_format(id)?.with_values(v)?;
                    let official = self.official_for(id, v)?;
                    let rich = self.rich_for(id, v)?;
                    let xml = documents::xml_with_details(&title, body, layout, &official, &rich);
                    documents::export_file(dir, &title, body, Some(&xml))?
                };
                if act == "wps" {
                    return super::wps::open_export(&path);
                }
                Ok(json!({"message":format!("已导出至 {}",path.display())}))
            }
            _ => bail!("操作已失效"),
        }
    }
}

pub(super) fn purge_document(tx: &rusqlite::Transaction<'_>, id: &str, mark: &str) -> Result<()> {
    ensure!(
        tx.prepare("SELECT 1 FROM tasks WHERE id=? AND deleted_at=?")?
            .exists([id, mark])?,
        "回收站中的文稿已变更，请重新确认"
    );
    // Some legacy rows have two independent cascading foreign keys. Refuse a
    // cross-task reference rather than deleting another manuscript's history.
    for table in [
        "review_comments",
        "draft_feedback",
        "risk_findings",
        "review_sessions_v2",
        "gold_documents",
    ] {
        let sql = format!(
            "SELECT 1 FROM {table} WHERE task_id<>?1 AND draft_version_id IN
            (SELECT id FROM draft_versions WHERE task_id=?1)"
        );
        ensure!(
            !tx.prepare(&sql)?.exists([id])?,
            "其他任务引用了这份文稿的版本，无法彻底删除"
        );
    }
    ensure!(
        !tx.prepare(
            "SELECT 1 FROM harness_access_requests WHERE task_id<>?1 AND run_id IN
            (SELECT id FROM agent_runs WHERE task_id=?1)"
        )?
        .exists([id])?,
        "其他任务引用了这份文稿的运行记录，无法彻底删除"
    );
    // Keep source documents and material folders isolated and intact. Their
    // task association is cleared by ON DELETE SET NULL. Keep audit summaries.
    for sql in [
        "DELETE FROM native_recovery WHERE task=?1",
        "DELETE FROM native_settings WHERE k IN ('star/'||?1, 'format/'||?1, 'official/'||?1)",
        "DELETE FROM native_comments WHERE version IN (SELECT id FROM draft_versions WHERE task_id=?1)",
        "DELETE FROM native_changes WHERE draft IN (SELECT id FROM draft_versions WHERE task_id=?1)",
        "DELETE FROM learning_samples WHERE source_task_id=?1 OR
            (coalesce(source_task_id,'')='' AND source_draft_version_id IN (SELECT id FROM draft_versions WHERE task_id=?1))",
        "DELETE FROM retrieval_runs WHERE task_id=?1",
        "DELETE FROM candidate_comparisons WHERE task_id=?1",
        "DELETE FROM assignment_sessions WHERE task_id=?1 AND NOT EXISTS (
            SELECT 1 FROM tasks t WHERE t.id<>?1 AND json_extract(
                CASE WHEN json_valid(t.task_brief_json) THEN t.task_brief_json ELSE '{}' END,
                '$.assignmentSessionId')=assignment_sessions.id)",
        "UPDATE privacy_transactions SET task_id=NULL WHERE task_id=?1",
        "DELETE FROM draft_versions WHERE task_id=?1",
    ] {
        tx.execute(sql, [id])?;
    }
    ensure!(
        tx.execute("DELETE FROM tasks WHERE id=? AND deleted_at=?", [id, mark])? == 1,
        "回收站中的文稿已变更，请重新确认"
    );
    Ok(())
}

#[cfg(test)]
mod tests;
