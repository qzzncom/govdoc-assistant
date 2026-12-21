use super::*;
pub(super) fn load(p: &Path) -> Result<Service> {
    Service::open(p, p, Arc::new(AtomicBool::new(false)), |_| {})
}
// A process being launched can retain a duplicate file description until exec.
#[cfg(unix)]
#[test]
fn profile_reopens_after_shutdown_with_a_duplicated_file_description() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let service = load(tmp.path())?;
    let inherited = service._lock.0.try_clone()?;
    assert!(load(tmp.path()).is_err());
    drop(service);
    let reopened = load(tmp.path())?;
    drop(inherited);
    assert!(load(tmp.path()).is_err());
    drop(reopened);
    Ok(())
}

#[test]
fn navigation_and_instance_lock() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut service = load(tmp.path())?;
    assert!(load(tmp.path()).is_err());
    let nav: Value =
        serde_json::from_str(include_str!("../../../desktop/src/shared/navigation.json"))?;
    for group in nav.as_array().unwrap() {
        for page in group["items"].as_array().unwrap() {
            let reply = service.handle(json!({"page":page["id"]}))?;
            assert_eq!(reply["screen"]["page"], page["id"]);
            assert!(!service.active.blocks.is_empty());
        }
    }
    assert!(
        service
            .handle(json!({"screen":"old","action":"wrong"}))
            .is_err()
    );
    Ok(())
}
pub(super) fn invoke(
    s: &mut Service,
    cmd: &str,
    values: Value,
    files: &[PathBuf],
) -> Result<Value> {
    let action = s
        .active
        .actions
        .iter()
        .find(|(_, a)| a.as_str() == cmd)
        .unwrap_or_else(|| panic!("missing {cmd}"))
        .0
        .clone();
    s.handle(json!({"screen":s.active.id,"action":action,"values":values,"selectedFiles":files}))
}
#[test]
fn lifecycle_snapshot_and_recovery() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    fs::create_dir_all(p.join("data"))?;
    let old = p.join("data/qzzn.sqlite");
    let origin = Connection::open(&old)?;
    origin.execute_batch(
        "CREATE TABLE legacy_flag(value TEXT); INSERT INTO legacy_flag VALUES('intact');",
    )?;
    drop(origin);
    let hash = Sha256::digest(fs::read(&old)?);
    let mut s = load(p)?;
    assert!(s.db.query_row(
        "select 1 from legacy_flag where value='intact'",
        [],
        |_| Ok(true)
    )?);
    assert_eq!(Sha256::digest(fs::read(&old)?), hash);
    assert_eq!(
        s.db.query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r
            .get::<_, i32>(0))?,
        32
    );
    s.handle(json!({"page":"new"}))?;
    invoke(
        &mut s,
        "manual",
        json!({"org":"","title":"周报","docType":"报告","outline":"原稿","materials":"例会安排"}),
        &[],
    )?;
    let id = s.active.draft.as_ref().unwrap().0.clone();
    s.checkpoint(&json!({"screen":s.active.id,"checkpoint":"未保存修订"}))?;
    drop(s);
    let mut s = load(p)?;
    s.handle(json!({"page":"workspace"}))?;
    let restored = invoke(&mut s, &format!("edit:{id}"), json!({}), &[])?;
    assert!(restored.to_string().contains("未保存修订"));
    let body = "工期 & 任务 <测试>\n一、要求\n周五前报送。";
    invoke(
        &mut s,
        &format!("save:{id}"),
        json!({"content":body,"reason":"完善日期"}),
        &[],
    )?;
    assert_eq!(&s.latest(&id)?[3], "2");
    invoke(
        &mut s,
        &format!("docx:{id}"),
        json!({"content":body}),
        &[p.into()],
    )?;
    let path = fs::read_dir(p)?
        .filter_map(|d| d.ok().map(|e| e.path()))
        .find(|x| documents::ext(x) == "docx")
        .unwrap();
    assert_eq!(documents::extract(&path)?, format!("周报\n{body}"));
    invoke(
        &mut s,
        &format!("delete:{id}"),
        json!({"content":body}),
        &[],
    )?;
    assert!(s.latest(&id).is_err());
    s.handle(json!({"page":"trash"}))?;
    act_on_trash(&mut s, "restore-trash")?;
    assert_eq!(s.latest(&id)?[1], body);

    // Recycle an unsaved edit, recover it, then purge only this manuscript.
    s.edit(&id)?;
    invoke(
        &mut s,
        &format!("delete:{id}"),
        json!({"content":"末次修改"}),
        &[],
    )?;
    s.handle(json!({"page":"trash"}))?;
    let purge = "purge-trash";
    assert!(invoke(&mut s, purge, json!({}), &[]).is_err());
    act_on_trash(&mut s, "restore-trash")?;
    assert!(s.edit(&id)?.to_string().contains("末次修改"));
    invoke(
        &mut s,
        &format!("delete:{id}"),
        json!({"content":"末次修改"}),
        &[],
    )?;
    s.handle(json!({"page":"trash"}))?;
    act_on_trash(&mut s, purge)?;
    for sql in [
        "SELECT 1 FROM tasks WHERE id=?",
        "SELECT 1 FROM draft_versions WHERE task_id=?",
        "SELECT 1 FROM native_recovery WHERE task=?",
    ] {
        assert!(!s.db.prepare(sql)?.exists([&id])?);
    }
    assert!(path.is_file());
    assert_eq!(Sha256::digest(fs::read(&old)?), hash);
    Ok(())
}

fn confirm_action(s: &mut Service, cmd: &str, field: &str, mut values: Value) -> Result<Value> {
    let id = s
        .active
        .actions
        .iter()
        .find(|(_, a)| a.as_str() == cmd)
        .context("操作未列在当前页面")?
        .0
        .clone();
    values[field] = json!(id);
    invoke(s, cmd, values, &[])
}

fn act_on_trash(s: &mut Service, cmd: &str) -> Result<Value> {
    let keys = s.active.desk["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["token"].clone())
        .collect::<Vec<_>>();
    confirm_action(s, cmd, "confirmation", json!({"selection":keys}))
}

#[test]
fn trash_group_is_atomic_and_rejects_stale_selections() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut s = load(tmp.path())?;
    s.db.execute_batch(
        "
        INSERT INTO native_rules VALUES('r','自定义简称','正文');
        INSERT INTO native_meetings VALUES('m','筹备会','实录','2026-01-01');
        INSERT INTO native_meeting_details VALUES('m','{}');
        INSERT INTO native_directory_trash VALUES('rule','r','2026-01-03');
        INSERT INTO native_meeting_trash VALUES('m','2026-01-02');
    ",
    )?;
    let page = s.handle(json!({"page":"trash"}))?;
    assert_eq!(page["screen"]["trashCount"], 2);
    let tokens = s.active.desk["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["token"].clone())
        .collect::<Vec<_>>();
    assert_eq!(s.active.desk["rows"][0]["kind"], "rule");
    for bad in [json!([]), json!([tokens[0], tokens[0]]), json!(["unknown"])] {
        assert!(
            confirm_action(
                &mut s,
                "purge-trash",
                "confirmation",
                json!({"selection":bad})
            )
            .is_err()
        );
    }
    s.db.execute(
        "UPDATE native_meeting_trash SET deleted_at='2026-01-04'",
        [],
    )?;
    assert!(act_on_trash(&mut s, "purge-trash").is_err());
    assert_eq!(s.trash_count()?, 2);
    assert!(
        s.db.prepare("SELECT 1 FROM native_rules WHERE id='r'")?
            .exists([])?
    );
    s.handle(json!({"page":"trash"}))?;
    assert!(
        confirm_action(
            &mut s,
            "purge-trash",
            "confirmation",
            json!({"selection":tokens})
        )
        .is_err()
    );
    act_on_trash(&mut s, "restore-trash")?;
    assert_eq!(s.trash_count()?, 0);
    s.db.execute_batch(
        "
        INSERT INTO native_directory_trash VALUES('rule','r','2026-01-05');
        INSERT INTO native_meeting_trash VALUES('m','2026-01-05');
    ",
    )?;
    s.handle(json!({"page":"trash"}))?;
    let reply = act_on_trash(&mut s, "purge-trash")?;
    assert_eq!(reply["screen"]["trashCount"], 0);
    for table in ["native_meetings", "native_meeting_details", "native_rules"] {
        assert!(
            !s.db
                .prepare(&format!("SELECT 1 FROM {table}"))?
                .exists([])?
        );
    }
    Ok(())
}

#[test]
fn linked_org_is_restorable_but_cannot_be_purged_with_a_draft() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut s = load(tmp.path())?;
    s.db.execute("INSERT INTO organizations(id,full_name,profile_json,local_only_json,created_at,updated_at) VALUES ('org1','某单位','{}','[]',?1,?1)",[now()])?;
    s.create_task(
        &json!({"title":"周报","docType":"报告","org":"org1"}),
        "报告正文",
        "",
    )?;
    let id = s.active.draft.as_ref().unwrap().0.clone();
    invoke(&mut s, &format!("delete:{id}"), json!({}), &[])?;
    s.handle(json!({"page":"organization"}))?;
    confirm_action(
        &mut s,
        "trash-entry:org/org1",
        "_entryConfirmation",
        json!({}),
    )?;
    s.handle(json!({"page":"trash"}))?;
    assert_eq!(s.trash_count()?, 2);
    assert!(act_on_trash(&mut s, "purge-trash").is_err());
    assert_eq!(s.trash_count()?, 2);
    act_on_trash(&mut s, "restore-trash")?;
    assert_eq!(s.latest(&id)?[1], "报告正文");
    assert_eq!(s.trash_count()?, 0);
    Ok(())
}

#[test]
fn remove_selected_service_requires_a_new_choice() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut s = load(tmp.path())?;
    let mut config = json!({"name":"第一项","model":"a","endpoint":"http://127.0.0.1:1234/v1","scope":"device","auth":"none"});
    s.model_action("save-model", "new", &config)?;
    let id = s.setting("writer")?;
    s.set("reviewer", &id)?;
    config["name"] = json!("第二项");
    s.model_action("save-model", "new", &config)?;
    let cmd = format!("remove-model:{id}");
    assert!(invoke(&mut s, &cmd, json!({}), &[]).is_err());
    confirm_action(&mut s, &cmd, "_confirmedService", json!({}))?;
    assert!(s.config(&id).is_err());
    for role in ["writer", "reviewer"] {
        assert_eq!(s.setting(role)?, "pending");
    }
    Ok(())
}

#[test]
fn trash_excludes_index_from_retrieval_and_rescans() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut s = load(tmp.path())?;
    let file = tmp.path().join("资料.txt");
    fs::write(&file, "工程进度计划")?;
    s.index_file(&file)?;
    let id = s.hits("工程进度")?[0][0].clone();
    s.knowledge("")?;
    let cmd = format!("trash-entry:source/{id}");
    confirm_action(&mut s, &cmd, "_entryConfirmation", json!({}))?;
    assert!(s.hits("工程进度")?.is_empty());
    fs::write(&file, "新版安排")?;
    assert!(!s.index_file(&file)?);
    s.handle(json!({"page":"trash"}))?;
    act_on_trash(&mut s, "restore-trash")?;
    assert!(!s.hits("工程进度")?.is_empty());
    s.knowledge("")?;
    confirm_action(&mut s, &cmd, "_entryConfirmation", json!({}))?;
    s.handle(json!({"page":"trash"}))?;
    act_on_trash(&mut s, "purge-trash")?;
    assert_eq!(fs::read_to_string(&file)?, "新版安排");
    assert!(s.hits("工程进度")?.is_empty());
    assert!(
        !s.db
            .prepare("SELECT 1 FROM native_sources WHERE id=?")?
            .exists([id])?
    );
    Ok(())
}

#[test]
fn library_incremental_and_assignment() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut s = load(tmp.path())?;
    let p = tmp.path().join("检查.txt");
    fs::write(&p, "一、消防整改\n本周五报送台账")?;
    assert!(s.index_file(&p)?);
    assert!(!s.index_file(&p)?);
    assert!(!s.hits("消防整改")?.is_empty());
    fs::write(&p, "关于汛期隐患排查的安排")?;
    assert!(s.index_file(&p)?);
    assert!(s.hits("消防")?.is_empty());
    s.handle(json!({"page":"assignment"}))?;
    let brief = invoke(&mut s, "brief", json!({"message":"汛期隐患排查通知"}), &[])?;
    assert!(brief.to_string().contains("关于汛期隐患排查"));
    let added = invoke(&mut s, "include:0", json!({"materials":"本次资料"}), &[])?;
    assert!(get(&added["fields"], "materials").contains("本次资料"));
    Ok(())
}
#[test]
fn prevent_unapproved_transfer() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut s = load(tmp.path())?;
    let mut values = json!({"endpoint":"https://example.invalid/v1","name":"test","model":"local","auth":"none","scope":"device"});
    assert!(s.model_action("save-model", "new", &values).is_err());
    values["scope"] = json!("cloud");
    s.model_action("save-model", "new", &values)?;
    let mut input = json!({"title":"测试","topic":"开会","model":s.setting("writer")?});
    assert!(s.prepare_prompt("generate", "", &input).is_err());
    s.set("external", "on")?;
    input["materials"] = json!("绝密");
    assert!(s.prepare_prompt("generate", "", &input).is_err());
    input["materials"] = json!("测试数据 13900000000");
    s.set("words", "测试数据")?;
    let prompt = s.prepare_prompt("generate", "", &input)?.to_string();
    assert!(!prompt.contains("13900000000") && !prompt.contains("测试数据"));
    Ok(())
}
fn runtime() -> PathBuf {
    std::env::var_os("QZZN_TEST_RESOURCES")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../desktop/build"))
}
#[test]
fn deep_writing_on_local_fixture() -> Result<()> {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
    };
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let endpoint = format!("http://{}/v1", listener.local_addr()?);
    let tmp = tempfile::tempdir()?;
    let mut s = Service::open(
        tmp.path(),
        &runtime(),
        Arc::new(AtomicBool::new(false)),
        |_| {},
    )?;
    let path = tmp.path().join("方案.txt");
    fs::write(&path, "会务筹备组安排在三楼，电话 13800000000。")?;
    s.index_file(&path)?;
    s.set_review(|request, answer| {
        assert!(request.stage.starts_with("DSH "));
        assert!(
            !request.preview.contains("13900000000") && !request.preview.contains("13800000000")
        );
        answer.send(Some(vec![false; request.items.len()])).unwrap();
    });
    s.set_approval(|detail, tx| {
        assert!(detail.contains("三楼"));
        assert!(!detail.contains("13800000000"));
        tx.send(true).unwrap();
    });
    s.model_action("save-model","new",&json!({"endpoint":endpoint,"scope":"device","auth":"none","name":"测试","model":"fixture"}))?;
    let server = std::thread::spawn(move || -> Result<()> {
        for name in ["任务", "补充", "初稿", "复核", "定稿"] {
            let (mut stream, _) = listener.accept()?;
            let mut reader = BufReader::new(&stream);
            let mut len = 0;
            for header in reader.by_ref().lines() {
                let h = header?.to_ascii_lowercase();
                if h.is_empty() {
                    break;
                }
                if let Some(l) = h.strip_prefix("content-length:") {
                    len = l.trim().parse()?
                }
            }
            let mut buf = vec![0; len];
            reader.read_exact(&mut buf)?;
            let input = String::from_utf8(buf)?;
            assert!(
                input.contains("fixture")
                    && !input.contains("13900000000")
                    && !input.contains("13800000000")
            );
            let msg: Value = serde_json::from_str(&input)?;
            assert_eq!(msg["stream"], matches!(name, "任务" | "补充" | "初稿"));
            if name == "任务" {
                assert_eq!(msg["tools"].as_array().unwrap().len(), 5);
                assert!(!input.contains("三楼"));
            } else if name == "补充" {
                let tool = msg["messages"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|m| m["role"] == "tool")
                    .unwrap();
                assert!(get(tool, "content").contains("会务通知"));
                assert!(!input.contains("三楼"));
            } else {
                assert!(input.contains("三楼"))
            }
            let (kind, body) = if name == "任务" || name == "补充" {
                let (tool, args) = if name == "任务" {
                    ("get_task_context", json!({"taskId":"current"}))
                } else {
                    (
                        "request_document_access",
                        json!({"query":"会务筹备组","reason":"核对地点"}),
                    )
                };
                let msg = json!({"choices":[{"index":0,"delta":{"role":"assistant","tool_calls":[{"index":0,"id":uid(),"type":"function","function":{"name":tool,"arguments":args.to_string()}}]},"finish_reason":"tool_calls"}]});
                (
                    "text/event-stream",
                    format!("data: {msg}\n\ndata: [DONE]\n\n"),
                )
            } else {
                (
                    "application/json",
                    json!({"choices":[{"message":{"role":"assistant","content":name}}]})
                        .to_string(),
                )
            };
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: {kind}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )?;
        }
        Ok(())
    });
    s.handle(json!({"page":"new"}))?;
    let model = s.setting("writer")?;
    invoke(
        &mut s,
        "deep",
        json!({"model":model,"title":"会务通知","topic":"筹备会议","materials":"电话 13900000000","org":""}),
        &[],
    )?;
    let reply = invoke(&mut s, "send", json!({}), &[])?;
    assert!(reply.to_string().contains("定稿"), "{reply}");
    server.join().unwrap()?;
    assert_eq!(
        s.db.query_row(
            "SELECT count(*) FROM native_audit WHERE status='完成'",
            [],
            |r| r.get::<_, i64>(0)
        )?,
        5
    );
    assert_eq!(
        s.rows::<1>("SELECT content FROM draft_versions ORDER BY version_no", [])?,
        [["初稿"], ["定稿"]]
    );
    assert!(
        s.task(&s.active.draft.as_ref().unwrap().0)?
            .to_string()
            .contains("13800000000")
    );
    Ok(())
}

#[test]
fn disclosure_is_per_request_and_fail_closed() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut s = load(tmp.path())?;
    let (safe, mut pairs) = model::mask("张某 13900000000 张某", "张某\n139000");
    assert_eq!(pairs.len(), 2);
    let make = || json!([{"role":"user","content":safe}]);
    assert!(
        s.review_messages(
            &mut make(),
            "测试".into(),
            "核对",
            "张某",
            &mut pairs,
            false
        )
        .is_err()
    );
    s.set_review(|r, tx| {
        assert_eq!(r.items.len(), 2);
        assert_eq!(r.items[0].occurrences, 2);
        assert!(r.items.iter().all(|i| !i.effect.is_empty()));
        tx.send(Some(vec![true, false])).unwrap();
    });
    let mut first = make();
    s.review_messages(&mut first, "测试".into(), "核对", "张某", &mut pairs, false)?;
    assert_eq!(get(&first[0], "content").matches("张某").count(), 2);
    assert!(!first.to_string().contains("13900000000"));
    s.set_review(|r, tx| {
        assert_eq!(r.items[0].occurrences, 3);
        tx.send(Some(vec![false, false])).unwrap();
    });
    let mut next = json!([{"role":"assistant","content":"张某"},{"role":"user","content":safe}]);
    s.review_messages(
        &mut next,
        "测试".into(),
        "DSH 会审",
        "张某",
        &mut pairs,
        false,
    )?;
    assert!(!next.to_string().contains("张某"));
    s.set_review(|_, tx| tx.send(None).unwrap());
    assert!(
        s.review_messages(
            &mut make(),
            "测试".into(),
            "核对",
            "张某",
            &mut pairs,
            false
        )
        .is_err()
    );
    s.set_review(|_, tx| tx.send(Some(vec![true])).unwrap());
    assert!(
        s.review_messages(
            &mut make(),
            "测试".into(),
            "核对",
            "张某",
            &mut pairs,
            false
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn cloud_speech_allowlist() {
    use crate::cloud_speech::speech_model;
    assert_eq!(
        speech_model("https://api.deepseek.com"),
        Some("deepseek-asr")
    );
    assert_eq!(
        speech_model("https://example.cn-beijing.maas.aliyuncs.com/compatible-mode/v1"),
        Some("qwen3-asr-flash")
    );
    for invalid in [
        "https://api.deepseek.com.example.org",
        "http://api.deepseek.com",
        "https://name@api.deepseek.com",
        "https://dashscope.aliyuncs.com/test",
        "https://api.deepseek.com?secret=example",
    ] {
        assert_eq!(speech_model(invalid), None);
    }
}
