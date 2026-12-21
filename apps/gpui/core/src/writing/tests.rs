use super::*;

struct Client {
    service: Service,
    screen: Value,
}

impl Client {
    fn open(path: &Path) -> Result<Self> {
        Ok(Self {
            service: Service::open(path, path, Arc::new(AtomicBool::new(false)), |_| {})?,
            screen: Value::Null,
        })
    }

    fn page(&mut self, page: &str) -> Result<()> {
        let reply = self.service.handle(json!({"page":page}))?;
        self.screen = reply["screen"].clone();
        Ok(())
    }

    fn request(&self, key: &str, overrides: Value, files: &[PathBuf]) -> Value {
        let mut values = serde_json::Map::new();
        for block in self.screen["blocks"].as_array().unwrap() {
            if let (Some(key), Some(value)) = (block["key"].as_str(), block.get("value")) {
                values.insert(key.into(), value.clone());
            }
        }
        values.extend(overrides.as_object().unwrap().clone());
        json!({"screen":self.screen["id"],"action":key,"values":values,"selectedFiles":files})
    }

    fn act(&mut self, key: &str, values: Value, files: &[PathBuf]) -> Result<Value> {
        let request = self.request(key, values, files);
        let reply = self.service.handle(request)?;
        if !reply["screen"].is_null() {
            self.screen = reply["screen"].clone();
        }
        Ok(reply)
    }

    fn action(&self, label: &str) -> String {
        let block = self.screen["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| {
                b["kind"] == "action" && b["label"].as_str().is_some_and(|s| s.starts_with(label))
            })
            .unwrap_or_else(|| panic!("当前界面缺少操作 {label}"));
        get(block, "key").into()
    }

    fn named(&mut self, label: &str, values: Value, files: &[PathBuf]) -> Result<Value> {
        self.act(&self.action(label), values, files)
    }

    fn desk(&self) -> &Value {
        &self.screen["desk"]
    }

    fn desk_action(&mut self, path: &str, values: Value, files: &[PathBuf]) -> Result<Value> {
        let key = self
            .desk()
            .pointer(path)
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("当前界面缺少操作 {path}"))
            .to_owned();
        self.act(&key, values, files)
    }

    fn field(&self, key: &str) -> &str {
        let block = self.screen["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["key"] == key)
            .unwrap_or_else(|| panic!("当前界面缺少字段 {key}"));
        block["value"].as_str().unwrap()
    }

    fn count(&self, sql: &str) -> Result<i64> {
        Ok(self.service.db.query_row(sql, [], |row| row.get(0))?)
    }
}

#[test]
fn assignment_materials_and_manual_draft_survive_restart() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let shared = tmp.path().join("汛期资料.txt");
    let private = tmp.path().join("随附材料.md");
    fs::write(&shared, "汛期隐患排查须逐项核对。")?;
    fs::write(&private, "仅本次任务使用的会议编号。")?;

    let mut client = Client::open(tmp.path())?;
    client.page("knowledge")?;
    client.named("导入文件", json!({}), &[shared])?;
    client.page("assignment")?;
    assert!(
        client
            .named("整理简报", json!({"message":" 　 "}), &[])
            .is_err()
    );
    let attached = client.named("导入材料", json!({}), &[private])?;
    let materials = get(&attached["fields"], "materials");
    assert!(materials.contains("仅本次任务使用的会议编号"));
    assert_eq!(client.count("SELECT count(*) FROM native_sources")?, 1);

    client.named(
        "整理简报",
        json!({
            "message":"汛期隐患排查通知\n请核对重点点位。", "recipients":"各站点",
            "constraints":"周四前反馈", "query":"汛期隐患排查", "materials":materials
        }),
        &[],
    )?;
    assert_eq!(client.field("title"), "汛期隐患排查通知");
    assert_eq!(client.field("docType"), "通知");
    assert_eq!(client.field("recipients"), "各站点");
    assert_eq!(client.field("constraints"), "周四前反馈");
    let added = client.named("加入 · 汛期资料.txt", json!({}), &[])?;
    let materials = get(&added["fields"], "materials");
    assert!(materials.contains("汛期隐患排查须逐项核对"));
    assert!(
        client
            .named("加入 · 汛期资料.txt", json!({"materials":materials}), &[])
            .is_err()
    );
    client.named(
        "手动撰写",
        json!({"materials":materials, "outline":"逐项核对重点点位。"}),
        &[],
    )?;
    let task = get(&client.screen, "draftId").to_owned();
    assert_eq!(client.desk()["version"], "1");

    drop(client);
    let mut client = Client::open(tmp.path())?;
    client.page("workspace")?;
    client.desk_action("/rows/0/open", json!({}), &[])?;
    assert_eq!(client.field("content"), "逐项核对重点点位。");
    let meta = client.service.task(&task)?;
    assert_eq!(meta["recipients"], "各站点");
    assert_eq!(meta["constraints"], "周四前反馈");
    assert_eq!(meta["materials"], materials);
    assert!(meta.get("query").is_none());
    assert!(meta.get("hits").is_none());
    Ok(())
}

#[test]
fn draft_proof_comments_comparison_and_restore_are_versioned() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut client = Client::open(tmp.path())?;
    let original = "一、进度\n截至12月20日已完成12项。\n负责人待确认。";
    let revised = "一、进度\n截至12月21日已完成13项。";
    client.page("new")?;
    client.named(
        "手动撰写",
        json!({"title":"进度报告","docType":"报告",
        "outline":original,"materials":"截至12月20日已完成12项。"}),
        &[],
    )?;
    let task = get(&client.screen, "draftId").to_owned();
    let stale = client.request(
        &client.action("保存新版本"),
        json!({"content":revised}),
        &[],
    );
    assert!(client.named("保存新版本", json!({}), &[]).is_err());
    assert!(
        client
            .named("保存新版本", json!({"content":"  "}), &[])
            .is_err()
    );
    assert!(
        client
            .named("本地核查", json!({"content":revised}), &[])
            .is_err()
    );
    client.named("本地核查", json!({}), &[])?;
    assert_eq!(client.desk()["body"], original);
    assert_eq!(client.desk()["issues"][0]["label"], "12月20日");
    assert_eq!(client.desk()["issues"][0]["line"], 1);
    assert_eq!(
        client.desk()["issues"][0]["hint"],
        "材料中有相同表述，请核对上下文"
    );
    assert!(
        client
            .named(
                "添加批注",
                json!({"suggestion":"校对日期","anchor":"999"}),
                &[]
            )
            .is_err()
    );
    client.named(
        "添加批注",
        json!({"suggestion":"校对日期","anchor":"0"}),
        &[],
    )?;
    assert_eq!(
        client.desk()["notes"],
        json!([["第 2 行 · 12月20日", "校对日期"]])
    );
    assert!(client.service.handle(stale).is_err());

    client.desk_action("/back", json!({}), &[])?;
    client.named(
        "保存新版本",
        json!({"content":revised,"reason":"采用正式统计"}),
        &[],
    )?;
    client.named("V1", json!({}), &[])?;
    assert_eq!(client.desk()["old"], "1");
    assert_eq!(client.desk()["new"], "2");
    assert_eq!(client.desk()["changes"], 2);
    assert_eq!(
        client.desk()["notes"],
        json!([["第 2 行 · 12月20日", "校对日期"]])
    );
    client.named("以历史稿创建新版本", json!({}), &[])?;
    assert_eq!(client.desk()["version"], "3");
    assert_eq!(client.field("content"), original);

    drop(client);
    let mut client = Client::open(tmp.path())?;
    client.page("workspace")?;
    client.desk_action("/rows/0/open", json!({}), &[])?;
    assert_eq!(client.desk()["version"], "3");
    assert_eq!(client.field("content"), original);
    assert_eq!(client.count("SELECT count(*) FROM native_comments")?, 1);
    let versions = client.service.rows::<4>(
        "SELECT d.id,d.parent_version_id,d.content,c.reason FROM draft_versions d
         LEFT JOIN native_changes c ON c.draft=d.id WHERE d.task_id=? ORDER BY d.version_no",
        [&task],
    )?;
    assert_eq!(versions.len(), 3);
    assert_eq!(versions[1][1], versions[0][0]);
    assert_eq!(versions[2][1], versions[1][0]);
    assert_eq!(versions[1][2], revised);
    assert_eq!(versions[1][3], "采用正式统计");
    assert_eq!(versions[2][3], "从历史版本恢复");
    Ok(())
}

#[test]
fn review_import_and_quick_save_keep_body_and_validate_inputs() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let input = tmp.path().join("测试来稿.MD");
    let empty = tmp.path().join("空.txt");
    let broken = tmp.path().join("损坏.docx");
    fs::write(&input, "需审正文\r\n《管理规定》待确认。")?;
    fs::write(&empty, "　\n")?;
    fs::write(&broken, "不是 Word 文档")?;

    let mut client = Client::open(tmp.path())?;
    client.page("review")?;
    assert!(
        client
            .desk_action("/start", json!({"quick":" \n"}), &[])
            .is_err()
    );
    assert!(
        client
            .desk_action("/start", json!({"quick":"段\n".repeat(6001)}), &[])
            .is_err()
    );
    for files in [
        vec![],
        vec![empty],
        vec![broken],
        vec![input.clone(), input.clone()],
    ] {
        assert!(client.desk_action("/import", json!({}), &files).is_err());
    }
    assert!(
        client
            .desk_action(
                "/import",
                json!({"quick":"尚未核查的文字"}),
                std::slice::from_ref(&input)
            )
            .is_err()
    );

    client.desk_action("/import", json!({}), &[input])?;
    assert_eq!(client.field("title"), "测试来稿");
    assert_eq!(client.desk()["body"], "需审正文\n《管理规定》待确认。");
    assert_eq!(client.desk()["issues"][0]["label"], "《管理规定》");
    assert_eq!(client.count("SELECT count(*) FROM tasks")?, 0);
    client.desk_action("/back", json!({"title":"核查后标题"}), &[])?;
    assert_eq!(client.field("quick"), "需审正文\n《管理规定》待确认。");
    client.desk_action("/start", json!({"quick":"已补充《管理规定》。"}), &[])?;
    assert_eq!(client.field("title"), "核查后标题");
    assert!(
        client
            .desk_action("/save", json!({"title":" "}), &[])
            .is_err()
    );
    client.desk_action("/save", json!({}), &[])?;

    drop(client);
    let mut client = Client::open(tmp.path())?;
    client.page("workspace")?;
    assert_eq!(client.desk()["rows"][0]["title"], "核查后标题");
    client.desk_action("/rows/0/proof", json!({}), &[])?;
    assert_eq!(client.desk()["body"], "已补充《管理规定》。");
    Ok(())
}

#[test]
fn draft_exports_utf8_word_and_master_without_changing_saved_version() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("导出");
    fs::create_dir(&dir)?;
    let master = documents::export(
        tmp.path(),
        "{{TITLE}}",
        "{{RECIPIENT}}\n{{BO**DY**}}\n{{ISSUER}}\n{{DATE}}",
        "docx",
        documents::Format::default(),
    )?;
    let invalid = documents::export(
        tmp.path(),
        "无占位符",
        "这里没有正文占位符",
        "docx",
        documents::Format::default(),
    )?;
    let inline = documents::export(
        tmp.path(),
        "{{TITLE}}",
        "正文：{{BODY}}",
        "docx",
        documents::Format::default(),
    )?;
    let mut client = Client::open(tmp.path())?;
    client.page("new")?;
    client.named(
        "手动撰写",
        json!({"title":"工作通知","recipients":"各站点",
        "docType":"通知","outline":"已保存的上一版。"}),
        &[],
    )?;
    let body = "　　请核对 & <数据>。\n第二段。\n";
    assert!(
        client
            .named(
                "导出 Word",
                json!({"content":" "}),
                std::slice::from_ref(&dir)
            )
            .is_err()
    );
    assert!(
        client
            .named("导出纯文本", json!({"content":body}), &[])
            .is_err()
    );
    let preview = client.named("版式预览", json!({"content":body}), &[])?;
    assert!(get(&preview, "document").contains("&amp; &lt;数据&gt;"));
    client.named(
        "导出纯文本",
        json!({"content":body}),
        std::slice::from_ref(&dir),
    )?;
    client.named(
        "导出 Word",
        json!({"content":body}),
        std::slice::from_ref(&dir),
    )?;
    for wrong_master in [invalid, inline] {
        assert!(
            client
                .named(
                    "按母版导出",
                    json!({"template":wrong_master, "content":body}),
                    std::slice::from_ref(&dir)
                )
                .is_err()
        );
    }
    let selected = client.named("选择 DOCX 母版", json!({}), std::slice::from_ref(&master))?;
    assert_eq!(selected["fields"]["template"], json!(master));
    client.named(
        "按母版导出",
        json!({"template":master,"content":body,
        "issuer":"{{DATE}} 数据 & 中心","date":"2026年12月21日"}),
        std::slice::from_ref(&dir),
    )?;

    let mut exports = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let path = entry?.path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if documents::ext(&path) == "txt" {
            assert_eq!(fs::read_to_string(&path)?, body);
        } else if name.starts_with("套版公文-") {
            assert_eq!(
                documents::extract(&path)?,
                "工作通知\n各站点\n　　请核对 & <数据>。\n第二段。\n\n{{DATE}} 数据 & 中心\n2026年12月21日"
            );
        } else {
            assert_eq!(
                documents::extract(&path)?,
                "工作通知\n　　请核对 & <数据>。\n第二段。"
            );
        }
        exports.push(path);
    }
    assert_eq!(exports.len(), 3);
    assert_eq!(client.count("SELECT count(*) FROM draft_versions")?, 1);
    assert_eq!(client.field("content"), "已保存的上一版。");
    Ok(())
}

#[test]
fn native_meeting_import_save_and_minutes_survive_restart() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let transcript = tmp.path().join("实录.txt");
    let broken = tmp.path().join("损坏.docx");
    fs::write(&transcript, "张主任：先核对数据。")?;
    fs::write(&broken, "不是 Word 文档")?;
    let mut client = Client::open(tmp.path())?;
    client.page("meetings")?;
    assert!(
        client
            .named("保存记录", json!({"title":"周例会"}), &[])
            .is_err()
    );
    assert!(client.named("导入文档", json!({}), &[]).is_err());
    assert!(
        client
            .named(
                "导入文档",
                json!({"message":"原记录"}),
                &[transcript.clone(), broken]
            )
            .is_err()
    );
    assert_eq!(client.count("SELECT count(*) FROM native_meetings")?, 0);
    let imported = client.named("导入文档", json!({"message":"议题：周例会"}), &[transcript])?;
    assert_eq!(
        imported["fields"]["message"],
        "议题：周例会\n\n张主任：先核对数据。"
    );
    client.named(
        "保存记录",
        json!({"title":"周例会","message":imported["fields"]["message"],
        "when":" 12月21日 ","place":"会议室","host":"张主任",
        "people":"办公室、信息中心","followup":"办公室周三前核对。"}),
        &[],
    )?;
    assert_eq!(client.desk()["saved"], true);

    drop(client);
    let mut client = Client::open(tmp.path())?;
    client.page("meetings")?;
    client.desk_action("/recent/0/key", json!({}), &[])?;
    assert_eq!(client.field("when"), "12月21日");
    assert_eq!(client.field("place"), "会议室");
    assert_eq!(client.field("host"), "张主任");
    assert_eq!(client.field("people"), "办公室、信息中心");
    assert_eq!(client.field("message"), imported["fields"]["message"]);
    client.named(
        "保存并整理纪要",
        json!({"followup":"办公室周五前核对。"}),
        &[],
    )?;
    assert_eq!(client.field("title"), "周例会纪要");
    assert_eq!(client.field("docType"), "纪要");
    assert!(
        client
            .field("materials")
            .contains("【议定事项与责任分工】\n办公室周五前核对。")
    );
    assert!(
        client
            .field("materials")
            .contains("【会议实录】\n议题：周例会")
    );
    assert_eq!(client.count("SELECT count(*) FROM native_meetings")?, 1);
    assert_eq!(client.count("SELECT count(*) FROM tasks")?, 0);
    client.named("手动撰写", json!({"outline":"办公室周五前核对。"}), &[])?;

    drop(client);
    let mut client = Client::open(tmp.path())?;
    client.page("meetings")?;
    client.desk_action("/recent/0/key", json!({}), &[])?;
    assert_eq!(client.field("followup"), "办公室周五前核对。");
    client.page("workspace")?;
    assert_eq!(client.desk()["rows"][0]["title"], "周例会纪要");
    client.desk_action("/rows/0/open", json!({}), &[])?;
    assert_eq!(client.field("content"), "办公室周五前核对。");
    Ok(())
}

#[test]
fn legacy_meeting_copy_preserves_original_and_confirmed_speaker_names() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut client = Client::open(tmp.path())?;
    let legacy = json!({"title":"旧版例会",
        "speakers":{"clip-1:1":"王主任"},
        "clips":[{"utterances":[{"speaker":"clip-1:1","text":"请核对台账。"},
            {"speaker":"clip-1:2","text":"本周提交。"}]}]})
    .to_string();
    client.service.db.execute(
        "INSERT INTO meetings(id,payload,updated_at) VALUES(?,?,?)",
        params!["legacy-meeting", legacy, now()],
    )?;
    client.page("meetings")?;
    assert_eq!(client.desk()["recent"][0]["legacy"], true);
    client.desk_action("/recent/0/key", json!({}), &[])?;
    assert_eq!(client.desk()["legacy"], true);
    assert_eq!(
        client.field("message"),
        "王主任：请核对台账。\nclip-1:2：本周提交。\n"
    );
    client.named(
        "保存记录",
        json!({"title":"旧版例会副本","place":"第一会议室"}),
        &[],
    )?;
    assert_eq!(client.desk()["legacy"], false);
    assert_eq!(client.desk()["recent"].as_array().unwrap().len(), 2);
    assert_eq!(client.count("SELECT count(*) FROM native_meetings")?, 1);
    let stored: String = client.service.db.query_row(
        "SELECT payload FROM meetings WHERE id=?",
        ["legacy-meeting"],
        |row| row.get(0),
    )?;
    assert_eq!(stored, legacy);

    drop(client);
    let mut client = Client::open(tmp.path())?;
    client.page("meetings")?;
    let index = client.desk()["recent"]
        .as_array()
        .unwrap()
        .iter()
        .position(|row| row["title"] == "旧版例会副本")
        .unwrap();
    client.desk_action(&format!("/recent/{index}/key"), json!({}), &[])?;
    assert_eq!(client.field("place"), "第一会议室");
    assert!(client.field("message").starts_with("王主任："));
    Ok(())
}

#[test]
fn organization_and_rule_from_a_revision_are_reusable_after_restart() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut client = Client::open(tmp.path())?;
    client.page("organization")?;
    client.desk_action("/add", json!({}), &[])?;
    assert!(client.named("保存单位", json!({"name":" "}), &[]).is_err());
    client.named(
        "保存单位",
        json!({"name":" 测试信息中心 ","short":"信息中心",
        "region":"甲区","level":"区级","context":"首次出现使用正式全称。"}),
        &[],
    )?;
    client.desk_action("/detail/use", json!({}), &[])?;
    let org = client.field("org").to_owned();
    assert!(!org.is_empty());
    client.named(
        "手动撰写",
        json!({"title":"值班报告","docType":"报告","outline":"原班次。"}),
        &[],
    )?;
    client.named(
        "保存新版本",
        json!({"content":"夜班由信息中心协调。","reason":"行文中明确责任单位。"}),
        &[],
    )?;
    client.page("learning")?;
    client.desk_action("/tabs/2/key", json!({}), &[])?;
    assert_eq!(client.desk()["detail"]["body"], "行文中明确责任单位。");
    client.desk_action("/detail/convert", json!({}), &[])?;
    assert_eq!(client.field("rule"), "行文中明确责任单位。");
    assert!(client.named("保存规则", json!({"label":" "}), &[]).is_err());
    client.named("保存规则", json!({"label":"责任单位核对"}), &[])?;
    client.named("保存规则", json!({"rule":"明示责任单位与办理时限。"}), &[])?;
    assert_eq!(client.count("SELECT count(*) FROM native_rules")?, 1);

    drop(client);
    let mut client = Client::open(tmp.path())?;
    client.page("organization")?;
    assert_eq!(client.field("name"), "测试信息中心");
    assert_eq!(client.field("context"), "首次出现使用正式全称。");
    client.page("learning")?;
    client.desk_action("/tabs/1/key", json!({}), &[])?;
    assert_eq!(client.field("rule"), "明示责任单位与办理时限。");
    client.desk_action("/detail/use", json!({}), &[])?;
    let rule = client.field("skill").to_owned();
    assert!(!rule.is_empty());
    let draft = client.named(
        "手动撰写",
        json!({"title":"交接通知","org":org,"outline":"请按时交接。"}),
        &[],
    )?;
    let id = get(&draft["screen"], "draftId");
    let meta = client.service.task(id)?;
    assert_eq!(meta["org"], org);
    assert_eq!(meta["skill"], rule);
    assert_eq!(
        client
            .service
            .rows::<1>("SELECT organization_id FROM tasks WHERE id=?", [id])?,
        vec![[org]]
    );
    Ok(())
}

#[test]
fn workspace_filters_paginate_and_recover_only_the_current_draft() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut client = Client::open(tmp.path())?;
    for i in 0..21 {
        client.page("new")?;
        client.named(
            "手动撰写",
            json!({
                "title":format!("例行报告 {i:02}"),"outline":"已保存正文。","docType":"报告"
            }),
            &[],
        )?;
    }

    client.page("workspace")?;
    assert_eq!(client.desk()["total"], 21);
    assert_eq!(client.desk()["rows"].as_array().unwrap().len(), 20);
    client.desk_action("/order", json!({}), &[])?;
    assert_eq!(client.desk()["rows"][0]["title"], "例行报告 00");
    client.desk_action("/next", json!({}), &[])?;
    assert_eq!(client.desk()["offset"], 20);
    assert_eq!(client.desk()["rows"][0]["title"], "例行报告 20");
    client.desk_action("/rows/0/toggle", json!({}), &[])?;
    client.desk_action("/tabs/1/key", json!({}), &[])?;
    assert_eq!(client.desk()["total"], 1);
    client.desk_action("/rows/0/open", json!({}), &[])?;
    let stale_screen = client.screen["id"].clone();
    client
        .service
        .checkpoint(&json!({"screen":stale_screen,"checkpoint":"只保存在本机的临时稿。"}))?;

    drop(client);
    let mut client = Client::open(tmp.path())?;
    client.page("workspace")?;
    client.desk_action("/tabs/3/key", json!({}), &[])?;
    assert_eq!(client.desk()["total"], 1);
    assert_eq!(client.desk()["rows"][0]["title"], "例行报告 20");
    client.desk_action("/rows/0/open", json!({}), &[])?;
    assert_eq!(client.desk()["recovery"], true);
    assert_eq!(client.field("content"), "只保存在本机的临时稿。");
    client
        .service
        .checkpoint(&json!({"screen":stale_screen,"checkpoint":"上次运行已失效的草稿"}))?;
    client.named("放弃临时改动", json!({}), &[])?;
    assert_eq!(client.field("content"), "已保存正文。");
    assert_eq!(client.desk()["recovery"], false);
    assert_eq!(client.count("SELECT count(*) FROM native_recovery")?, 0);

    client.desk_action("/back", json!({}), &[])?;
    client.named("搜索", json!({"query":"报告 07"}), &[])?;
    assert_eq!(client.desk()["total"], 1);
    assert_eq!(client.desk()["rows"][0]["title"], "例行报告 07");
    client.named("搜索", json!({"query":"没有此文稿"}), &[])?;
    assert_eq!(client.desk()["total"], 0);
    Ok(())
}

#[test]
fn draft_format_is_per_document_and_shared_by_preview_and_word() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let folder = tmp.path().join("导出");
    let mut client = Client::open(tmp.path())?;
    client.page("new")?;
    client.named(
        "手动撰写",
        json!({"title":"值班报告","docType":"报告","outline":"已保存正文。"}),
        &[],
    )?;
    assert_eq!(client.desk()["docType"], "报告");
    assert_eq!(
        client.desk()["format"],
        json!({"bodyFont":"仿宋","bodySize":"16","linePt":"28","indentChars":"2"})
    );
    let id = client.screen["id"].clone();
    let body = "值班报告\n各站点：\n一、办理情况\n　　原有空格。\n后续\t安排。";
    let request =
        json!({"content":body,"bodyFont":"楷体","bodySize":"18","linePt":"32","indentChars":"2"});
    let saved = client.named("保存排版", request.clone(), &[])?;
    assert_eq!(saved["fields"]["_formatSaved"], "1");
    assert!(saved["screen"].is_null());
    assert_eq!(client.screen["id"], id);
    assert_eq!(client.count("SELECT count(*) FROM draft_versions")?, 1);
    assert!(
        client
            .named("保存排版", json!({"bodyFont":"不支持的字体"}), &[])
            .is_err()
    );

    let preview = client.named("版式预览", request.clone(), &[])?;
    let xml = get(&preview, "document");
    let parsed = roxmltree::Document::parse(xml)?;
    const WORD: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let actual = parsed
        .descendants()
        .filter(|p| p.has_tag_name((WORD, "p")))
        .map(|p| {
            let get = |tag, name| {
                p.descendants()
                    .find(|n| n.has_tag_name((WORD, tag)))
                    .unwrap()
                    .attribute((WORD, name))
                    .unwrap()
            };
            (
                get("rFonts", "eastAsia"),
                get("sz", "val"),
                get("spacing", "line"),
                get("ind", "firstLine"),
                get("jc", "val"),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        actual,
        [
            ("方正小标宋简体", "44", "560", "0", "center"),
            ("楷体", "36", "640", "0", "left"),
            ("黑体", "32", "560", "640", "both"),
            ("楷体", "36", "640", "0", "both"),
            ("楷体", "36", "640", "720", "both")
        ]
    );
    client.named("导出 Word", request, std::slice::from_ref(&folder))?;
    let docx = fs::read_dir(&folder)?.next().unwrap()?.path();
    let mut archive = zip::ZipArchive::new(fs::File::open(&docx)?)?;
    use std::io::Read;
    let mut exported = String::new();
    archive
        .by_name("word/document.xml")?
        .read_to_string(&mut exported)?;
    assert_eq!(exported, xml);
    assert_eq!(documents::extract(&docx)?, body);

    drop(client);
    let mut client = Client::open(tmp.path())?;
    client.page("workspace")?;
    client.desk_action("/rows/0/open", json!({}), &[])?;
    assert_eq!(client.field("content"), "已保存正文。");
    assert_eq!(
        client.desk()["format"],
        json!({"bodyFont":"楷体","bodySize":"18","linePt":"32","indentChars":"2"})
    );
    let preview = client.named("版式预览", json!({"content":body}), &[])?;
    assert_eq!(preview["document"], xml);
    let preview = client.named("版式预览", json!({"content":body,"indentChars":"0"}), &[])?;
    assert!(!get(&preview, "document").contains("firstLineChars=\"200\""));
    client.named(
        "保存新版本",
        json!({"content":"新版内容","bodyFont":"宋体","bodySize":"22","linePt":"36","indentChars":"0"}),
        &[],
    )?;
    assert_eq!(
        client.desk()["format"],
        json!({"bodyFont":"宋体","bodySize":"22","linePt":"36","indentChars":"0"})
    );
    client.named("保存新版本", json!({"content":"只编辑正文"}), &[])?;
    assert_eq!(client.desk()["format"]["bodyFont"], "宋体");
    client.page("new")?;
    client.named("手动撰写", json!({"title":"另一份文稿"}), &[])?;
    assert_eq!(client.desk()["format"]["bodyFont"], "仿宋");
    Ok(())
}

#[test]
fn saving_a_version_rolls_back_if_format_cannot_be_written() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut client = Client::open(tmp.path())?;
    client.page("new")?;
    client.named(
        "手动撰写",
        json!({"title":"测试报告","outline":"已保存。"}),
        &[],
    )?;
    client
        .service
        .checkpoint(&json!({"screen":client.screen["id"],"checkpoint":"本机临时稿。"}))?;
    client.service.db.execute_batch(
        "CREATE TEMP TRIGGER fail_format BEFORE INSERT ON native_settings WHEN new.k LIKE 'format/%' BEGIN
          SELECT RAISE(ABORT,'test simulated write failure'); END;",
    )?;
    assert!(
        client
            .named(
                "保存新版本",
                json!({"content":"本机临时稿。","bodySize":"18"}),
                &[]
            )
            .is_err()
    );
    assert_eq!(client.count("SELECT count(*) FROM draft_versions")?, 1);
    assert_eq!(client.count("SELECT count(*) FROM native_recovery")?, 1);
    assert_eq!(
        client.count("SELECT count(*) FROM native_settings WHERE k LIKE 'format/%'")?,
        0
    );
    client
        .service
        .db
        .execute_batch("DROP TRIGGER fail_format")?;
    client.named(
        "保存新版本",
        json!({"content":"本机临时稿。","bodySize":"18"}),
        &[],
    )?;
    assert_eq!(client.desk()["version"], "2");
    assert_eq!(client.desk()["format"]["bodySize"], "18");
    assert_eq!(client.count("SELECT count(*) FROM native_recovery")?, 0);
    Ok(())
}

#[test]
fn official_details_are_saved_per_manuscript_and_exported_from_the_current_form() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("导出");
    let mut client = Client::open(temp.path())?;
    client.page("new")?;
    client.named(
        "手动撰写",
        json!({"title":"工作通知","outline":"原稿。"}),
        &[],
    )?;
    let mut fields = json!({"content":"本次正文","officialHeader":"试点信息中心文件","officialCode":"试信〔2026〕7号",
        "officialSigner":"张主任","officialAttachments":"摸底表\n核对表","issuer":"试点信息中心",
        "date":"2026年12月21日","officialImprint":"抄送：有关单位。\n2026年12月21日印发"});
    let save = client.named("保存发文信息", fields.clone(), &[])?;
    assert_eq!(save["fields"]["_officialSaved"], "1");
    assert_eq!(client.count("SELECT count(*) FROM draft_versions")?, 1);
    drop(client);

    let mut client = Client::open(temp.path())?;
    client.page("workspace")?;
    client.desk_action("/rows/0/open", json!({}), &[])?;
    assert_eq!(client.field("officialCode"), "试信〔2026〕7号");
    assert_eq!(client.field("officialAttachments"), "摸底表\n核对表");
    assert_eq!(client.field("content"), "原稿。");
    fields["officialCode"] = json!("试信〔2026〕8号");
    let preview = client.named("版式预览", fields.clone(), &[])?;
    let document = get(&preview, "document");
    assert!(document.contains("w:val=\"C7272D\"") && document.contains("w:color=\"C7272D\""));
    let expected = [
        "试点信息中心文件",
        "试信〔2026〕8号",
        "签发人：张主任",
        "工作通知",
        "本次正文",
        "附件：1. 摸底表",
        "2. 核对表",
        "试点信息中心",
        "2026年12月21日",
        "抄送：有关单位。",
        "2026年12月21日印发",
    ];
    let mut at = 0;
    for text in expected {
        let index = document[at..]
            .find(text)
            .with_context(|| format!("未找到文字 {text}"))?;
        at += index + text.len();
    }
    client.named("导出 Word", fields, std::slice::from_ref(&dir))?;
    let file = fs::read_dir(&dir)?.next().unwrap()?.path();
    let mut zip = zip::ZipArchive::new(fs::File::open(&file)?)?;
    use std::io::Read;
    let mut exported = String::new();
    zip.by_name("word/document.xml")?
        .read_to_string(&mut exported)?;
    assert_eq!(document, exported);
    assert_eq!(client.field("officialCode"), "试信〔2026〕7号");
    Ok(())
}
