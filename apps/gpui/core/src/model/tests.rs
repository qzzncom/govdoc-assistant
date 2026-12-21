use super::*;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    thread,
    time::Instant,
};

fn local_model(s: &mut Service, id: &str, name: &str, address: &str, model: &str) -> Result<()> {
    s.model_action(
        "save-model",
        id,
        &json!({"name":name,"endpoint":address,"model":model,"scope":"device","auth":"none"}),
    )?;
    Ok(())
}

fn serve(
    listener: &TcpListener,
    request: &str,
    model: Option<&str>,
    response: Value,
) -> Result<()> {
    let start = Instant::now();
    let mut stream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                ensure!(
                    start.elapsed() < Duration::from_secs(5),
                    "missing {request}"
                );
                thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(e.into()),
        }
    };
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut reader = BufReader::new(&mut stream);
    let mut line = String::new();
    assert!(reader.read_line(&mut line)? > 0);
    assert!(line.starts_with(request), "{line}");
    let mut len = 0;
    loop {
        line.clear();
        assert!(reader.read_line(&mut line)? > 0);
        let lower = line.trim().to_ascii_lowercase();
        if lower.is_empty() {
            break;
        }
        assert!(!lower.starts_with("authorization:"));
        if let Some(value) = lower.strip_prefix("content-length:") {
            len = value.trim().parse()?;
        }
    }
    if let Some(model) = model {
        let mut body = vec![0; len];
        reader.read_exact(&mut body)?;
        let payload: Value = serde_json::from_slice(&body)?;
        assert_eq!(payload["model"], model);
        assert_eq!(payload["stream"], false);
        assert!(payload["messages"].is_array());
    }
    let body = response.to_string();
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len(),
    )?;
    Ok(())
}

#[test]
fn model_service_edits_legacy_rows_and_routes_explicit_roles() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut s = Service::open(
        tmp.path(),
        tmp.path(),
        Arc::new(AtomicBool::new(false)),
        |_| {},
    )?;
    let writing = TcpListener::bind("127.0.0.1:0")?;
    let review = TcpListener::bind("127.0.0.1:0")?;
    writing.set_nonblocking(true)?;
    review.set_nonblocking(true)?;
    let address = |endpoint: &TcpListener| -> Result<String> {
        Ok(format!("http://{}/v1", endpoint.local_addr()?))
    };
    let writer_base = address(&writing)?;
    let reviewer_base = address(&review)?;
    s.db.execute(
        "INSERT INTO provider_configs (id,name,type,endpoint,default_model,network_scope,auth_mode,created_at,updated_at)
         VALUES ('legacy','旧版写作','local',?,'old-model','device','none','2025-01-01','2025-01-01'),
                ('incomplete','待补全服务','local',NULL,NULL,'device','none','2025-01-01','2025-01-01')",
        [&writer_base],
    )?;
    let invalid = s.models("")?;
    assert!(
        invalid["screen"]["desk"]["services"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["name"] == "待补全服务" && row["active"] == false)
    );
    assert_eq!(s.config("legacy")?[4], "");
    let edit = s.models("stored/legacy")?;
    assert_eq!(edit["screen"]["desk"]["editing"], true);
    assert!(edit["screen"]["blocks"].to_string().contains("old-model"));
    let incomplete = s.models("stored/incomplete")?;
    assert_eq!(incomplete["screen"]["desk"]["editing"], true);
    local_model(
        &mut s,
        "legacy",
        "更新写作",
        &format!("{writer_base}/chat/completions/"),
        "writer-v2",
    )?;
    local_model(
        &mut s,
        "incomplete",
        "更新会审",
        &reviewer_base,
        "reviewer-v2",
    )?;
    assert_eq!(
        s.config("legacy")?,
        [
            writer_base,
            "writer-v2".into(),
            "device".into(),
            "none".into(),
            String::new()
        ]
    );
    assert_eq!(s.setting("writer")?, "legacy");
    s.save_roles(&json!({"writer":"legacy","reviewer":"incomplete","speech":"local"}))?;
    let rejected = json!({"writer":"incomplete","reviewer":"legacy","speech":"legacy"});
    assert!(s.save_roles(&rejected).is_err());
    assert_eq!(s.setting("writer")?, "legacy");
    assert_eq!(s.setting("reviewer")?, "incomplete");

    let endpoint = s.config("incomplete")?[0].clone();
    let server = thread::spawn(move || -> Result<()> {
        serve(
            &review,
            "GET /v1/models ",
            None,
            json!({"data":[{"id":"reviewer-v2"},{"id":""},{"id":"x".repeat(129)},{}]}),
        )?;
        serve(
            &writing,
            "POST /v1/chat/completions ",
            Some("writer-v2"),
            json!({"choices":[{"message":{"role":"assistant","content":"写作正文"}}]}),
        )?;
        serve(
            &review,
            "POST /v1/chat/completions ",
            Some("reviewer-v2"),
            json!({"choices":[{"message":{"role":"assistant","content":"会审建议"}}]}),
        )
    });
    let route_result = (|| -> Result<String> {
        let inventory = s.model_action(
            "test-model",
            "incomplete",
            &json!({"endpoint":endpoint,"scope":"device","auth":"none"}),
        )?;
        assert_eq!(inventory["models"], json!(["reviewer-v2"]));
        let task = s.create_task(
            &json!({"title":"测试公文","topic":"分工测试","org":""}),
            "原稿",
            "",
        )?;
        let task_id = get(&task["screen"], "draftId").to_owned();
        assert!(!task_id.is_empty());
        let data = json!({"title":"测试公文","topic":"分工测试","model":"legacy","org":""});
        s.prepare_prompt("generate", "", &data)?;
        assert_eq!(s.active.state["provider"], "legacy");
        s.model_action("send", "", &json!({}))?;
        assert!(
            s.rows::<1>("SELECT content FROM draft_versions", [])?
                .contains(&["写作正文".into()])
        );
        s.prepare_prompt("review", &task_id, &json!({"suggestion":"核对格式"}))?;
        assert_eq!(s.active.state["provider"], "incomplete");
        let reviewed = s.model_action("send", "", &json!({}))?;
        assert!(reviewed.to_string().contains("会审建议"), "{reviewed}");
        Ok(task_id)
    })();
    let result = server.join().expect("loopback model worker panicked");
    let task_id = route_result?;
    result?;

    s.handle(json!({"page":"settings"}))?;
    let confirmation = s
        .active
        .actions
        .iter()
        .find(|(_, cmd)| cmd.as_str() == "remove-model:incomplete")
        .context("missing removal action")?
        .0
        .clone();
    assert!(
        s.model_action(
            "remove-model",
            "legacy",
            &json!({"_confirmedService":confirmation})
        )
        .is_err()
    );
    s.model_action(
        "remove-model",
        "incomplete",
        &json!({"_confirmedService":confirmation}),
    )?;
    assert_eq!(s.setting("writer")?, "legacy");
    assert_eq!(s.setting("reviewer")?, "pending");
    assert_eq!(s.latest(&task_id)?[1], "原稿");
    assert!(
        s.prepare_prompt(
            "deep",
            "",
            &json!({"model":"legacy","title":"新稿","topic":"选模型"})
        )
        .is_err()
    );
    s.save_roles(&json!({"writer":"legacy","reviewer":"","speech":"auto"}))?;
    s.prepare_prompt(
        "deep",
        "",
        &json!({"model":"legacy","title":"新稿","topic":"选模型"}),
    )?;
    assert_eq!(s.active.state["reviewer"], "legacy");
    Ok(())
}

#[test]
fn model_service_rejects_invalid_endpoint_scope_auth_and_credential_retargeting() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut s = Service::open(
        tmp.path(),
        tmp.path(),
        Arc::new(AtomicBool::new(false)),
        |_| {},
    )?;
    let config = |endpoint: &str, scope: &str, auth: &str| json!({"endpoint":endpoint,"scope":scope,"auth":auth,"name":"测试","model":"fixture"});
    for bad in [
        config("https://example.invalid/v1", "device", "none"),
        config("http://example.invalid/v1", "intranet", "none"),
        config("http://localhost.example.invalid/v1", "device", "none"),
        config("http://[::1]/v1?token=mock", "device", "none"),
        config("https://fixture:mock@example.invalid/v1", "cloud", "none"),
        config("https://example.invalid/v1#mock", "cloud", "none"),
        config("https://example.invalid/v1", "unknown", "none"),
        config("https://example.invalid/v1", "cloud", "unknown"),
        config("https://example.invalid/v1", "cloud", "bearer"),
    ] {
        assert!(s.model_action("save-model", "new", &bad).is_err(), "{bad}");
    }
    assert!(s.providers()?.is_empty());
    assert_eq!(s.setting("writer")?, "");
    assert_eq!(
        endpoint(" http://[::1]:8888/v1/chat/completions/ ", "device")?,
        "http://[::1]:8888/v1"
    );
    s.db.execute(
        "INSERT INTO provider_configs (id,name,type,endpoint,credential_ref,default_model,network_scope,auth_mode,created_at,updated_at)
         VALUES ('fake-key','预约测试','openai-compatible','https://example.invalid/v1','rust/fake-fixture','writer','cloud','bearer','2025-01-01','2025-01-01')",
        [],
    )?;
    let other = config("https://example.invalid/other-version", "cloud", "bearer");
    for action in ["save-model", "test-model"] {
        let err = s.model_action(action, "fake-key", &other).unwrap_err();
        assert!(err.to_string().contains("重新录入密钥"), "{err}");
    }
    assert_eq!(s.config("fake-key")?[0], "https://example.invalid/v1");
    Ok(())
}

#[test]
fn automatic_revision_opens_tracked_comparison_against_the_saved_source() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut s = crate::tests::load(temp.path())?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    local_model(
        &mut s,
        "new",
        "本机模拟服务",
        &format!("http://{}/v1", listener.local_addr()?),
        "mock-editor",
    )?;
    s.create_task(
        &json!({"title":"原稿","topic":"核对用语","org":""}),
        "原文\n待更新正文",
        "",
    )?;
    let (task, source) = s.active.draft.clone().unwrap();
    let worker = thread::spawn(move || {
        serve(
            &listener,
            "POST /v1/chat/completions ",
            Some("mock-editor"),
            json!({"choices":[{"message":{"role":"assistant","content":"原文\n自动修订正文"}}]}),
        )
    });
    let attempt = (|| -> Result<Value> {
        s.prepare_prompt("revise", &task, &json!({"suggestion":"更新第二段"}))?;
        s.model_action("send", "", &json!({}))
    })();
    worker.join().expect("loopback model worker panicked")?;
    let reply = attempt?;
    assert_eq!(reply["screen"]["desk"]["kind"], "compare");
    assert_eq!(reply["screen"]["desk"]["old"], "1");
    assert_eq!(reply["screen"]["desk"]["new"], "2");
    assert_eq!(reply["screen"]["desk"]["changeGroups"], 1);
    assert_eq!(
        s.rows::<1>("SELECT content FROM draft_versions WHERE id=?", [source])?,
        [["原文\n待更新正文"]]
    );
    assert_eq!(s.latest(&task)?[1], "原文\n自动修订正文");
    Ok(())
}
