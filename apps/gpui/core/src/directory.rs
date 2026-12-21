use super::*;

fn labels(value: &Value) -> String {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join("、")
}

impl Service {
    pub(super) fn skills(
        &mut self,
        scope: &str,
        pick: &str,
        query: &str,
        focus: bool,
    ) -> Result<Value> {
        let mut s = Screen::new("learning", "技能中心");
        s.state = json!({"scope":scope,"pick":pick,"focus":focus,"query":query});
        s.button(
            "导入技能包",
            "import-skills",
            "select-skill-packages",
            "",
            "upload",
        );
        s.field("query", "筛选技能或改稿理由", query, "field");
        let rules = self.rows::<3>(
            "SELECT id,label,substr(body,1,96) FROM native_rules WHERE NOT EXISTS (SELECT 1 FROM native_directory_trash d WHERE d.kind='rule' AND d.entry=native_rules.id) ORDER BY rowid DESC",
            [],
        )?;
        let notes=self.rows::<3>("SELECT c.draft,t.title,substr(c.reason,1,96) FROM native_changes c JOIN draft_versions d ON d.id=c.draft JOIN tasks t ON t.id=d.task_id WHERE trim(c.reason)!='' AND t.deleted_at IS NULL ORDER BY d.created_at DESC LIMIT 15",[])?;
        let mut tabs = vec![];
        for (key, label, n) in [
            ("builtins", "内置技能", SKILLS.len()),
            ("custom", "自定义规则", rules.len()),
            ("notes", "改稿理由", notes.len()),
        ] {
            tabs.push(json!({"label":label,"count":n,"active":scope==key,"key":s.bind(&format!("skill-list:{key}"))}));
        }
        let mut desk = json!({"kind":"skills","scope":scope,"tabs":tabs,"add":s.bind("new-rule"),"focus":focus});
        let mut rows = vec![];
        let mut detail = json!({});
        let editing = scope == "custom" && (pick == "new" || pick.starts_with("from/"));
        if scope == "builtins" {
            for (i, (manifest, body)) in SKILLS.iter().enumerate() {
                let spec: Value = serde_json::from_str(manifest)?;
                let name = get(&spec, "name");
                let types = labels(&spec["matching"]["docTypes"]);
                let scenes = labels(&spec["matching"]["scenarios"]);
                let id = i.to_string();
                let active = if pick.is_empty() { i == 0 } else { pick == id };
                rows.push(json!({"title":name,"subtitle":if types.is_empty(){get(&spec,"description")}else{&types},
                    "filter":format!("{} {types} {scenes}",get(&spec,"description")),"key":s.bind(&format!("skill:{id}")),"active":active}));
                if active {
                    s.button(
                        "导出技能包",
                        &format!("export-skill:builtin/{i}"),
                        "export-folder",
                        "",
                        "download",
                    );
                    let normalized = body.replace("\r\n", "\n");
                    let text = normalized
                        .strip_prefix("---\n")
                        .and_then(|raw| raw.split_once("\n---\n"))
                        .map_or(*body, |(_, body)| body);
                    detail = json!({"title":name,"description":spec["description"],"version":spec["releaseVersion"],
                        "types":types,"scenes":scenes,"body":text.trim(),"use":s.bind(&format!("use-skill:builtin/{i}"))});
                }
            }
        } else {
            let custom = scope == "custom";
            let list = if custom { &rules } else { &notes };
            for (i, [id, title, excerpt]) in list.iter().enumerate() {
                let active = !editing && if pick.is_empty() { i == 0 } else { pick == id };
                let cmd = if custom { "rule" } else { "change-note" };
                rows.push(json!({"title":title,"subtitle":excerpt,"active":active,"key":s.bind(&format!("{cmd}:{id}"))}));
                if active && custom {
                    let body: String = self.db.query_row(
                        "SELECT body FROM native_rules WHERE id=?",
                        [id],
                        |r| r.get(0),
                    )?;
                    s.field("label", "规则名称", title, "field");
                    s.field("rule", "写作规则", &body, "long");
                    s.primary("保存规则", &format!("save-rule:{id}"));
                    s.button(
                        "导出技能包",
                        &format!("export-skill:rule/{id}"),
                        "export-folder",
                        "",
                        "download",
                    );
                    detail = json!({"title":title,"use":s.bind(&format!("use-skill:{id}")),"trash":s.bind(&format!("trash-entry:rule/{id}"))});
                } else if active {
                    let body: String = self.db.query_row(
                        "SELECT reason FROM native_changes WHERE draft=?",
                        [id],
                        |r| r.get(0),
                    )?;
                    detail = json!({"title":title,"body":body,"convert":s.bind(&format!("rule-from:{id}"))});
                }
            }
            if editing {
                let body = if let Some(id) = pick.strip_prefix("from/") {
                    self.db.query_row(
                        "SELECT reason FROM native_changes WHERE draft=?",
                        [id],
                        |r| r.get::<_, String>(0),
                    )?
                } else {
                    String::new()
                };
                s.field("label", "规则名称", "", "field");
                s.field("rule", "写作规则", &body, "long");
                s.primary("保存规则", "save-rule");
                detail = json!({"new":true,"title":"新建规则","fromNote":!body.is_empty()});
            }
        }
        if editing {
            desk["tabsBack"] = json!(s.bind(if pick.starts_with("from/") {
                "skill-list:notes"
            } else {
                "skill-list:custom"
            }));
        }
        desk["rows"] = json!(rows);
        desk["detail"] = detail;
        s.desk = desk;
        Ok(self.show(s))
    }
    pub(super) fn organizations(&mut self, pick: &str, query: &str, focus: bool) -> Result<Value> {
        let mut s = Screen::new("organization", "单位信息");
        s.field("query", "筛选单位", query, "field");
        let mut rows = vec![];
        let mut selected = String::new();
        let mut date = String::new();
        for [id,name,short,region,updated] in self.rows(
            "SELECT id,full_name,short_name,region,strftime('%Y-%m-%d',updated_at,'localtime') FROM organizations WHERE id!='rust-personal' AND NOT EXISTS (SELECT 1 FROM native_directory_trash d WHERE d.kind='org' AND d.entry=organizations.id) ORDER BY updated_at DESC",[])? {
            let active=if pick.is_empty(){rows.is_empty()}else{pick==id};
            if active{selected=id.clone();date=updated.clone();}
            let sub=[short.as_str(),region.as_str()].into_iter().filter(|part|!part.is_empty()).collect::<Vec<_>>().join("  ·  ");
            rows.push(json!({"title":name,"subtitle":if sub.is_empty(){format!("{updated} 更新")}else{sub},
                "active":active,"key":s.bind(&format!("org:{id}"))}));
        }
        let fresh = selected.is_empty();
        let [name, short, region, level, raw] = if fresh {
            [
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                "{}".into(),
            ]
        } else {
            self.rows("SELECT full_name,short_name,region,level,profile_json FROM organizations WHERE id=?",[&selected])?.pop().context("单位不存在")?
        };
        let profile: Value = serde_json::from_str(&raw)?;
        let mut detail = json!({"title":name,"new":fresh,"updated":date});
        if !fresh {
            detail["use"] = json!(s.bind(&format!("use-org:{selected}")));
            detail["trash"] = json!(s.bind(&format!("trash-entry:org/{selected}")));
            if let Some(fields) = profile.as_object() {
                let mut old = fields.clone();
                old.remove("rustContext");
                if !old.is_empty() {
                    detail["legacy"] = Value::Object(old);
                }
            }
        }
        s.field("name", "单位全称", &name, "field");
        s.field("short", "单位简称", &short, "field");
        s.field("region", "所属地区", &region, "field");
        s.field("level", "单位层级", &level, "field");
        s.field(
            "context",
            "职责、称谓与行文习惯",
            get(&profile, "rustContext"),
            "long",
        );
        s.primary("保存单位", &format!("save-org:{selected}"));
        let desk = json!({"kind":"organizations","rows":rows,"focus":focus,"add":s.bind("add-org"),"tabsBack":s.bind("go:organization"),"detail":detail});
        s.desk = desk;
        Ok(self.show(s))
    }
    pub(super) fn directory_action(&mut self, act: &str, id: &str, v: &Value) -> Result<Value> {
        let q = get(v, "query");
        match act {
            "skill-list" => self.skills(id, "", "", false),
            "skill" => self.skills("builtins", id, q, true),
            "rule" => self.skills("custom", id, q, true),
            "change-note" => self.skills("notes", id, q, true),
            "rule-from" => self.skills("custom", &format!("from/{id}"), "", true),
            "new-rule" => self.skills("custom", "new", "", true),
            "save-rule" => {
                let title = required(v, "label", "规则名称")?;
                let body = required(v, "rule", "写作规则")?;
                let key = if id.is_empty() { uid() } else { id.to_owned() };
                self.db.execute("INSERT INTO native_rules(id,label,body) VALUES(?,?,?) ON CONFLICT(id) DO UPDATE SET label=excluded.label,body=excluded.body",params![key,title,body])?;
                self.skills("custom", &key, "", true)
            }
            "use-skill" => self.form(json!({"skill":id})),
            "use-org" => self.form(json!({"org":id})),
            "add-org" => self.organizations("new", "", true),
            "org" => self.organizations(id, q, true),
            "save-org" => {
                let mut profile = if id.is_empty() {
                    json!({})
                } else {
                    let raw: String = self.db.query_row(
                        "SELECT profile_json FROM organizations WHERE id=?",
                        [id],
                        |r| r.get(0),
                    )?;
                    serde_json::from_str(&raw)?
                };
                ensure!(profile.is_object(), "单位信息格式错误");
                profile["rustContext"] = json!(get(v, "context"));
                let key = if id.is_empty() { uid() } else { id.to_owned() };
                self.db.execute("INSERT INTO organizations(id,full_name,short_name,region,level,profile_json,local_only_json,created_at,updated_at)
                    VALUES(?1,?2,?3,?4,?5,?6,'[]',?7,?7)
                    ON CONFLICT(id) DO UPDATE SET full_name=?2,short_name=?3,region=?4,level=?5,profile_json=?6,updated_at=?7",
                    params![key,required(v,"name","单位全称")?,get(v,"short").trim(),get(v,"region").trim(),get(v,"level").trim(),profile.to_string(),now()])?;
                self.organizations(&key, "", true)
            }
            _ => bail!("未知操作"),
        }
    }
}
