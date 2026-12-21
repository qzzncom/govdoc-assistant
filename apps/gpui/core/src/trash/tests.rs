use super::*;

fn open(dir: &Path) -> Result<Service> {
    Service::open(dir, dir, Arc::new(AtomicBool::new(false)), |_| {})
}

fn invoke(service: &mut Service, action: &str, values: Value) -> Result<Value> {
    service.handle(json!({"screen":service.active.id,"action":action,"values":values}))
}

fn desk(reply: &Value) -> &Value {
    &reply["screen"]["desk"]
}

fn rows(reply: &Value) -> &[Value] {
    desk(reply)["rows"].as_array().unwrap()
}

fn selected(reply: &Value, prefix: &str) -> Vec<Value> {
    rows(reply)
        .iter()
        .filter(|row| get(row, "title").starts_with(prefix))
        .map(|row| row["token"].clone())
        .collect()
}

fn submit(service: &mut Service, page: &Value, verb: &str, selection: Vec<Value>) -> Result<Value> {
    let action = get(desk(page), verb);
    invoke(
        service,
        action,
        json!({"confirmation":action,"selection":selection,"query":"测试"}),
    )
}

const MARK: &str = "2026-01-01T00:00:00Z";

fn org(service: &Service, id: &str, name: &str) -> Result<()> {
    service.db.execute(
        "INSERT INTO organizations(id,full_name,region,profile_json,local_only_json,created_at,updated_at)
         VALUES (?1,?2,'测试地区','{}','[]',?3,?3)",
        params![id, name, MARK],
    )?;
    Ok(())
}

fn draft(service: &Service, id: &str, title: &str, org: &str, mark: Option<&str>) -> Result<()> {
    service.db.execute(
        "INSERT INTO tasks(id,organization_id,title,doc_type,topic,source_document_ids_json,created_at,deleted_at)
         VALUES (?1,?2,?3,'纪要','测试事项','[]',?4,?5)",
        params![id, org, title, MARK, mark],
    )?;
    service.db.execute(
        "INSERT INTO draft_versions(id,task_id,version_no,origin,outline_json,content,evidence_pack_json,model_ref,created_at)
         VALUES (?1||'-v1',?1,1,'user','[]','留存正文','{}','',?2)",
        [id, MARK],
    )?;
    Ok(())
}

fn directory_marker(service: &Service, kind: &str, id: &str, mark: &str) -> Result<()> {
    service.db.execute(
        "INSERT INTO native_directory_trash(kind,entry,deleted_at) VALUES(?,?,?)",
        [kind, id, mark],
    )?;
    Ok(())
}

#[test]
fn restores_and_purges_only_selected_mixed_entries_across_page_boundaries() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut service = open(dir.path())?;
    org(&service, "rust-personal", "内置单位")?;
    let kinds = ["draft", "meeting", "org", "rule", "source"];
    for i in 0..8 {
        let label = format!("测试批次 {i}");
        let mark = format!("2026-01-02T00:00:{i:02}Z");
        draft(
            &service,
            &format!("draft{i}"),
            &format!("{label} 文稿"),
            "rust-personal",
            Some(&mark),
        )?;
        service.db.execute(
            "INSERT INTO native_meetings VALUES(?1,?2,'会议实录',?3)",
            params![format!("meeting{i}"), format!("{label} 会议"), mark],
        )?;
        service.db.execute(
            "INSERT INTO native_meeting_trash VALUES(?,?)",
            params![format!("meeting{i}"), mark],
        )?;
        org(&service, &format!("org{i}"), &format!("{label} 单位"))?;
        service.db.execute(
            "INSERT INTO native_rules VALUES(?1,?2,'写作规则')",
            params![format!("rule{i}"), format!("{label} 规则")],
        )?;
        let file = dir.path().join(format!("{label} 资料.txt"));
        fs::write(&file, format!("索引正文 {i}"))?;
        assert!(service.index_file(&file)?);
        let [source] = service
            .rows::<1>(
                "SELECT id FROM native_sources WHERE title=?",
                [file.file_name().unwrap().to_str().unwrap()],
            )?
            .pop()
            .context("找不到本机索引")?;
        for (kind, id) in [
            ("org", format!("org{i}")),
            ("rule", format!("rule{i}")),
            ("source", source),
        ] {
            directory_marker(&service, kind, &id, &mark)?;
        }
    }
    let page = service.handle(json!({"page":"trash"}))?;
    assert_eq!(page["screen"]["trashCount"], 40);
    let actions = [("restore", [7, 1], 30), ("purge", [6, 0], 20)];
    let mut page = page;
    for (verb, [first, last], remaining) in actions {
        let positions: Vec<_> = rows(&page)
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                [first, last]
                    .iter()
                    .any(|i| get(row, "title").starts_with(&format!("测试批次 {i} ")))
            })
            .collect();
        assert_eq!(positions.len(), 10);
        assert!(positions[0].0 < 25 && positions[5].0 >= 25);
        for group in positions.chunks_exact(5) {
            let actual: Vec<_> = group.iter().map(|(_, row)| get(row, "kind")).collect();
            assert_eq!(actual, kinds);
        }
        let tokens = positions
            .iter()
            .map(|(_, row)| row["token"].clone())
            .collect();
        page = submit(&mut service, &page, verb, tokens)?;
        let expected = if verb == "restore" {
            "已恢复 10 项。"
        } else {
            "已彻底删除 10 项。"
        };
        assert_eq!(page["message"], expected);
        assert_eq!(page["screen"]["trashCount"], remaining);
        assert_eq!(rows(&page).len(), remaining);
        assert!(selected(&page, &format!("测试批次 {first} ")).is_empty());
        assert!(selected(&page, &format!("测试批次 {last} ")).is_empty());
    }
    for i in 2..6 {
        assert_eq!(selected(&page, &format!("测试批次 {i} ")).len(), 5);
        assert!(service.latest(&format!("draft{i}")).is_err());
    }
    for i in [1, 7] {
        assert_eq!(service.latest(&format!("draft{i}"))?[1], "留存正文");
        assert!(service.meeting(&format!("meeting{i}")).is_ok());
        assert!(
            service
                .organizations(&format!("org{i}"), "", false)?
                .to_string()
                .contains(&format!("测试批次 {i} 单位"))
        );
        assert!(
            service
                .skills("custom", &format!("rule{i}"), "", false)?
                .to_string()
                .contains("写作规则")
        );
        assert!(
            service
                .db
                .prepare("SELECT 1 FROM native_index WHERE title=?")?
                .exists([format!("测试批次 {i} 资料.txt")])?
        );
    }
    for i in [0, 6] {
        for (sql, value) in [
            ("SELECT 1 FROM tasks WHERE id=?", format!("draft{i}")),
            (
                "SELECT 1 FROM draft_versions WHERE task_id=?",
                format!("draft{i}"),
            ),
            (
                "SELECT 1 FROM native_meetings WHERE id=?",
                format!("meeting{i}"),
            ),
            ("SELECT 1 FROM organizations WHERE id=?", format!("org{i}")),
            ("SELECT 1 FROM native_rules WHERE id=?", format!("rule{i}")),
            (
                "SELECT 1 FROM native_sources WHERE title=?",
                format!("测试批次 {i} 资料.txt"),
            ),
            (
                "SELECT 1 FROM native_index WHERE title=?",
                format!("测试批次 {i} 资料.txt"),
            ),
        ] {
            assert!(!service.db.prepare(sql)?.exists([value])?, "{sql}");
        }
        let original = dir.path().join(format!("测试批次 {i} 资料.txt"));
        assert_eq!(fs::read_to_string(&original)?, format!("索引正文 {i}"));
        assert!(service.index_file(&original)?);
    }
    Ok(())
}

#[test]
fn new_assignment_and_reviewer_links_block_purge_and_roll_back_earlier_items() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut service = open(dir.path())?;
    org(&service, "assign", "关联交办的单位")?;
    org(&service, "review", "关联审稿的单位")?;
    directory_marker(&service, "org", "assign", MARK)?;
    directory_marker(&service, "org", "review", MARK)?;
    service
        .db
        .execute("INSERT INTO native_rules VALUES('r','测试规则','正文')", [])?;
    directory_marker(&service, "rule", "r", MARK)?;

    let before = service.handle(json!({"page":"trash"}))?;
    assert!(rows(&before).iter().all(|row| row["locked"] == false));
    service.db.execute_batch(
        "INSERT INTO task_material_sessions(id,folder_path,created_at,updated_at)
         VALUES ('materials','/test','2026-01-01','2026-01-01');
         INSERT INTO assignment_sessions VALUES ('a','assign','intake','materials','example','example','local','{}',NULL,'2026-01-01','2026-01-01');
         INSERT INTO reviewer_profiles(id,organization_id,display_name,role_type,business_scope_json,review_focus_json,must_check_json,created_at)
         VALUES ('rv','review','测试档案','editor','[]','[]','[]','2026-01-01');",
    )?;

    for name in ["关联交办", "关联审稿"] {
        let mut tokens = selected(&before, "测试规则");
        tokens.extend(selected(&before, name));
        let err = submit(&mut service, &before, "purge", tokens).unwrap_err();
        assert!(err.to_string().contains("仍被文稿、交办或审稿档案引用"));
        assert_eq!(service.trash_count()?, 3);
        assert!(
            service
                .db
                .prepare("SELECT 1 FROM native_rules WHERE id='r'")?
                .exists([])?
        );
    }
    let after = service.handle(json!({"page":"trash"}))?;
    assert!(
        rows(&after)
            .iter()
            .filter(|r| r["kind"] == "org")
            .all(|r| r["locked"] == true)
    );
    let restored = submit(&mut service, &after, "restore", selected(&after, "关联"))?;
    assert_eq!(restored["screen"]["trashCount"], 1);
    assert!(
        service
            .db
            .prepare("SELECT 1 FROM assignment_sessions WHERE id='a' AND organization_id='assign'")?
            .exists([])?
    );
    assert!(
        service
            .db
            .prepare("SELECT 1 FROM reviewer_profiles WHERE id='rv' AND organization_id='review'")?
            .exists([])?
    );
    Ok(())
}

#[test]
fn database_failure_rolls_back_meeting_and_draft_purge_then_retry_preserves_independent_data()
-> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut service = open(dir.path())?;
    let audio = dir.path().join("原始会议音频.wav");
    let material = dir.path().join("随附资料.txt");
    fs::write(&audio, "模拟原始音频文件")?;
    fs::write(&material, "随附资料正文")?;
    org(&service, "rust-personal", "内置单位")?;
    draft(
        &service,
        "discard",
        "待处理文稿",
        "rust-personal",
        Some(MARK),
    )?;
    draft(&service, "minutes", "独立纪要", "rust-personal", None)?;
    service.db.execute(
        "INSERT INTO task_material_sessions(id,folder_path,task_id,created_at,updated_at)
         VALUES('materials',?1,'discard',?2,?2)",
        params![dir.path().display().to_string(), MARK],
    )?;
    service.db.execute(
        "INSERT INTO task_material_items(id,session_id,stored_path,title,status,created_at,updated_at)
         VALUES('m','materials',?1,'附带资料','indexed',?2,?2)",
        params![material.display().to_string(), MARK],
    )?;
    service.db.execute_batch(
        "INSERT INTO native_meetings VALUES('meeting','待处理会议','实录','2026-01-01');
         INSERT INTO native_meeting_details VALUES('meeting','{\"place\":\"一号会议室\"}');
         INSERT INTO native_meeting_trash VALUES('meeting','2026-01-01T00:00:00Z');
         INSERT INTO native_recovery VALUES('discard','discard-v1','临时修改');
         INSERT INTO native_comments VALUES('c','discard-v1','节选','批注内容');
         INSERT INTO native_changes VALUES('discard-v1','修改理由');
         INSERT INTO native_settings VALUES('star/discard','true');
         INSERT INTO learning_samples(id,scope,suggestion,reason,category,source_task_id,created_at)
         VALUES('l','personal','建议','原因','style','discard','2026-01-01');
         INSERT INTO privacy_transactions(id,provider_id,purpose,privacy_mode,status,redaction_summary_json,request_hash,created_at,task_id)
         VALUES('audit','test','draft','local','ok','{}','hash','2026-01-01','discard');
         CREATE TRIGGER fail_purge BEFORE DELETE ON tasks WHEN OLD.id='discard'
         BEGIN SELECT RAISE(ABORT,'simulated storage error'); END;",
    )?;
    let page = service.handle(json!({"page":"trash"}))?;
    let mut tokens = selected(&page, "待处理会议");
    tokens.extend(selected(&page, "待处理文稿"));
    let err = submit(&mut service, &page, "purge", tokens.clone()).unwrap_err();
    assert!(format!("{err:#}").contains("simulated storage error"));
    let owned = [
        "SELECT 1 FROM draft_versions WHERE id='discard-v1'",
        "SELECT 1 FROM native_recovery WHERE task='discard'",
        "SELECT 1 FROM native_comments WHERE id='c'",
        "SELECT 1 FROM native_changes WHERE draft='discard-v1'",
        "SELECT 1 FROM native_settings WHERE k='star/discard'",
        "SELECT 1 FROM learning_samples WHERE id='l'",
        "SELECT 1 FROM native_meetings WHERE id='meeting'",
        "SELECT 1 FROM native_meeting_details WHERE meeting='meeting'",
    ];
    assert_eq!(service.trash_count()?, 2);
    for sql in owned {
        assert!(service.db.prepare(sql)?.exists([])?, "{sql}");
    }
    assert!(
        service
            .db
            .prepare(
                "SELECT 1 FROM task_material_sessions WHERE id='materials' AND task_id='discard'"
            )?
            .exists([])?
    );
    assert!(
        service
            .db
            .prepare("SELECT 1 FROM privacy_transactions WHERE id='audit' AND task_id='discard'")?
            .exists([])?
    );

    service.db.execute_batch("DROP TRIGGER fail_purge;")?;
    let after = submit(&mut service, &page, "purge", tokens)?;
    assert_eq!(after["screen"]["trashCount"], 0);
    for sql in owned {
        assert!(!service.db.prepare(sql)?.exists([])?, "{sql}");
    }
    assert_eq!(service.latest("minutes")?[1], "留存正文");
    assert!(service.db.prepare("SELECT 1 FROM task_material_sessions s JOIN task_material_items i ON i.session_id=s.id WHERE s.id='materials' AND i.id='m' AND s.task_id IS NULL")?.exists([])?);
    assert!(service.db.prepare("SELECT 1 FROM privacy_transactions WHERE id='audit' AND task_id IS NULL AND request_hash='hash'")?.exists([])?);
    assert_eq!(fs::read_to_string(audio)?, "模拟原始音频文件");
    assert_eq!(fs::read_to_string(material)?, "随附资料正文");
    Ok(())
}

#[test]
fn stale_directory_confirmation_cannot_create_a_hidden_trash_marker() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut service = open(dir.path())?;
    service
        .db
        .execute("INSERT INTO native_rules VALUES('r','测试规则','正文')", [])?;
    let page = service.skills("custom", "r", "", false)?;
    let confirmation = get(&desk(&page)["detail"], "trash");
    service
        .db
        .execute("DELETE FROM native_rules WHERE id='r'", [])?;
    let err = invoke(
        &mut service,
        confirmation,
        json!({"_entryConfirmation":confirmation}),
    )
    .unwrap_err();
    assert!(err.to_string().contains("条目已更新"));
    assert!(
        !service
            .db
            .prepare("SELECT 1 FROM native_directory_trash WHERE entry='r'")?
            .exists([])?
    );
    Ok(())
}

#[test]
fn trash_badge_counts_only_visible_items_with_legacy_invalid_markers() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut service = open(dir.path())?;
    org(&service, "rust-personal", "内置单位")?;
    directory_marker(&service, "org", "rust-personal", MARK)?;
    directory_marker(&service, "source", "removed-source", MARK)?;
    directory_marker(&service, "unknown", "invalid-kind", MARK)?;
    service
        .db
        .execute("INSERT INTO native_rules VALUES('r','有效规则','正文')", [])?;
    directory_marker(&service, "rule", "r", MARK)?;

    let page = service.handle(json!({"page":"trash"}))?;
    assert_eq!(rows(&page).len(), 1);
    assert_eq!(page["screen"]["trashCount"], 1);
    let restored = submit(&mut service, &page, "restore", selected(&page, "有效规则"))?;
    assert!(rows(&restored).is_empty());
    assert_eq!(restored["screen"]["trashCount"], 0);
    assert!(
        service
            .db
            .prepare("SELECT 1 FROM organizations WHERE id='rust-personal'")?
            .exists([])?
    );
    Ok(())
}
