use super::*;
use std::{cell::RefCell, os::unix::fs::PermissionsExt, thread};

thread_local! {
    static FIXTURE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

pub(super) fn fixture_path(kind: &str) -> Option<PathBuf> {
    FIXTURE.with_borrow(|dir| dir.as_ref().map(|dir| dir.join(kind).join("client")))
}

pub(super) fn isolate_account(cmd: &mut Command) {
    FIXTURE.with_borrow(|dir| {
        if let Some(dir) = dir {
            let account = dir.join("fake-account");
            for key in [
                "HOME",
                "USERPROFILE",
                "APPDATA",
                "LOCALAPPDATA",
                "CODEX_HOME",
                "GOVDOC_DSH_ACCOUNT_HOME",
            ] {
                cmd.env(key, &account);
            }
        }
    });
}

struct Fixture(tempfile::TempDir);

impl Fixture {
    fn new() -> Result<Self> {
        let tmp = tempfile::tempdir()?;
        FIXTURE.with_borrow_mut(|dir| {
            assert!(dir.is_none());
            *dir = Some(tmp.path().to_owned());
        });
        Ok(Self(tmp))
    }

    fn install(&self, kind: &str) -> Result<PathBuf> {
        let dir = self.0.path().join(kind);
        fs::create_dir(&dir)?;
        let executable = dir.join("client");
        fs::write(
            &executable,
            r#"#!/bin/sh
set -eu
base=${0%/*}
n=1
while [ -e "$base/args.$n" ]; do n=$(( n + 1 )); done
printf '%s\n' "$@" > "$base/args.$n"
printf '%s\n' "$PWD" "$HOME" "${CODEX_HOME-}" "${GOVDOC_DSH_ACCOUNT_HOME-}" "${DSH_HOME-}" "${GOVDOC_DSH_TURN-}" > "$base/env.$n"
if [ -f "$base/before.$n" ]; then cat "$base/before.$n"; fi
if [ -f "$base/no-input.$n" ]; then
    if IFS= read -r text; then printf '%s\n' "$text" > "$base/unexpected-input.$n"; fi
    exit 0
fi
cat > "$base/input.$n"
if [ -f "$base/wait.$n" ]; then
    printf '%s\n' "$$" > "$base/pid.$n"
    mv "$base/pid.$n" "$base/blocked.$n"
    exec /bin/sleep 30
fi
cat "$base/reply.$n"
"#,
        )?;
        fs::set_permissions(executable, fs::Permissions::from_mode(0o700))?;
        Ok(dir)
    }

    fn service(&self, with_harness: bool) -> Result<Service> {
        let resources = if with_harness {
            std::env::var_os("QZZN_TEST_RESOURCES")
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../desktop/build")
                })
        } else {
            self.0.path().to_owned()
        };
        Service::open(
            self.0.path(),
            &resources,
            Arc::new(AtomicBool::new(false)),
            |_| {},
        )
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        FIXTURE.with_borrow_mut(|dir| *dir = None);
    }
}

fn write_events(dir: &Path, filename: &str, events: &[Value]) -> Result<()> {
    let mut out = fs::File::create(dir.join(filename))?;
    for event in events {
        writeln!(out, "{event}")?;
    }
    Ok(())
}

fn codex_result(dir: &Path, n: u8, text: &str) -> Result<()> {
    write_events(
        dir,
        &format!("reply.{n}"),
        &[
            json!({"type":"thread.started"}),
            json!({"type":"turn.started"}),
            json!({"type":"item.completed","item":{"type":"agent_message","phase":"commentary","text":"草稿过程"}}),
            json!({"type":"item.completed","item":{"type":"agent_message","phase":"final_answer","text":text}}),
            json!({"type":"turn.completed"}),
        ],
    )
}

fn dsh_result(dir: &Path, n: u8, text: &str) -> Result<()> {
    write_events(dir, &format!("before.{n}"), &[json!({"type":"ready"})])?;
    write_events(
        dir,
        &format!("reply.{n}"),
        &[json!({"type":"result","text":text})],
    )
}

#[test]
fn cli_deep_writing_reviews_each_turn_and_routes_independent_reviewer() -> Result<()> {
    let fixture = Fixture::new()?;
    let codex = fixture.install("codex")?;
    let dsh = fixture.install("dsh")?;
    let mut s = fixture.service(true)?;
    let source = fixture.0.path().join("筹备材料.txt");
    fs::write(&source, "会务筹备组安排在三楼，电话 13800000000。")?;
    s.index_file(&source)?;
    s.activate_cli("dsh")?;
    s.activate_cli("codex")?;
    s.save_roles(&json!({"writer":"cli/codex","reviewer":"cli/dsh","speech":"local"}))?;
    s.set("external", "on")?;

    codex_result(
        &codex,
        1,
        &json!({"action":"get_task_context","draft":"","taskId":"other"}).to_string(),
    )?;
    codex_result(&codex, 2, &json!({"action":"request_document_access","draft":"","query":"会务筹备组","reason":"核对地点"}).to_string())?;
    codex_result(
        &codex,
        3,
        &json!({"action":"draft","draft":"三楼通知初稿"}).to_string(),
    )?;
    codex_result(&codex, 4, "三楼通知定稿")?;
    dsh_result(&dsh, 1, "会审建议")?;

    let reviews = Arc::new(std::sync::Mutex::new(Vec::new()));
    let observed = reviews.clone();
    s.set_review(move |request, tx| {
        assert!(request.stage.starts_with("DSH "));
        assert!(
            !request.preview.contains("13900000000"),
            "{}",
            request.preview
        );
        assert!(
            !request.preview.contains("13800000000"),
            "{}",
            request.preview
        );
        let mut seen = observed.lock().unwrap();
        let index = seen.len();
        seen.push((request.stage, request.destination));
        let allowed = request
            .items
            .iter()
            .map(|item| index == 0 && item.original == "13900000000")
            .collect();
        tx.send(Some(allowed)).unwrap();
    });
    s.set_approval(|approval, tx| {
        assert!(approval.contains("三楼"), "{approval}");
        assert!(!approval.contains("13800000000"), "{approval}");
        tx.send(true).unwrap();
    });

    s.prepare_prompt("deep", "", &json!({"model":"cli/codex","title":"会务通知","topic":"筹备会议","materials":"电话 13900000000","org":""}))?;
    assert_eq!(s.active.state["reviewer"], "cli/dsh");
    s.model_action("send", "", &json!({}))?;
    let stages = reviews.lock().unwrap();
    assert_eq!(stages.len(), 5);
    for (index, (stage, destination)) in stages.iter().enumerate() {
        if index < 3 {
            assert_eq!(stage, &format!("DSH 第 {} 次模型请求", index + 1));
        }
        if index == 3 {
            assert!(stage.starts_with("DSH 会审") && destination.starts_with("DSH CLI"));
        } else {
            assert!(destination.starts_with("Codex CLI"));
        }
    }
    assert!(stages[4].0.starts_with("DSH 修订"));

    for n in 1..=4 {
        let args = fs::read_to_string(codex.join(format!("args.{n}")))?;
        let env = fs::read_to_string(codex.join(format!("env.{n}")))?;
        let work = env.lines().next().context("missing working directory")?;
        assert!(!Path::new(work).exists(), "temporary workspace leaked");
        assert!(env.contains("fake-account") && args.contains("--ephemeral"));
        assert!(args.contains("permissions.govdoc.network.enabled=false"));
        assert!(!args.contains("13900000000") && !args.contains("会务通知"));
        assert_eq!(args.contains("--output-schema"), n < 4);
        let input = fs::read_to_string(codex.join(format!("input.{n}")))?;
        assert_eq!(input.contains("13900000000"), n == 1, "round {n}");
        assert!(!input.contains("13800000000"));
        assert_eq!(input.contains("三楼"), n >= 3, "round {n}");
        assert_eq!(input.contains("会审建议"), n == 4);
    }
    let review_prompt = fs::read_to_string(dsh.join("input.1"))?;
    assert!(review_prompt.contains("三楼通知初稿"));
    assert!(!review_prompt.contains("13900000000") && !review_prompt.contains("13800000000"));
    assert_eq!(
        s.rows::<1>("SELECT content FROM draft_versions ORDER BY version_no", [])?,
        [["三楼通知初稿"], ["三楼通知定稿"]]
    );
    assert_eq!(
        s.rows::<2>("SELECT model,status FROM native_audit ORDER BY id", [])?,
        [
            ["Codex CLI", "完成"],
            ["Codex CLI", "完成"],
            ["DSH", "同意"],
            ["Codex CLI", "完成"],
            ["DSH CLI", "完成"],
            ["Codex CLI", "完成"],
        ]
    );
    let task = &s.active.draft.as_ref().context("missing saved task")?.0;
    assert!(get(&s.task(task)?, "materials").contains("13800000000"));
    assert_eq!(get(&s.task(task)?, "review"), "会审建议");
    Ok(())
}

#[test]
fn cli_dsh_checks_readiness_and_rejects_unoffered_tools() -> Result<()> {
    let fixture = Fixture::new()?;
    let dsh = fixture.install("dsh")?;
    let mut s = fixture.service(false)?;
    s.activate_cli("dsh")?;
    s.set("external", "on")?;
    s.set_review(|review, tx| tx.send(Some(vec![false; review.items.len()])).unwrap());
    let request = json!({
        "stream":true,
        "messages":[{"role":"user","content":"测试手机号 13900000000"}],
        "tools":[{"type":"function","function":{"name":"get_task_context"}}],
    });

    write_events(&dsh, "before.1", &[json!({"type":"no-flash"})])?;
    fs::File::create(dsh.join("no-input.1"))?;
    let send = |s: &Service| {
        s.model_request(
            "cli/dsh",
            "DSH 测试请求",
            request.clone(),
            "",
            &mut Vec::new(),
        )
    };
    let err = send(&s).unwrap_err();
    assert!(err.to_string().contains("文稿未发送"), "{err}");
    assert!(!dsh.join("input.1").exists() && !dsh.join("unexpected-input.1").exists());
    dsh_result(&dsh, 2, &json!({"draft":"","calls":[{"name":"get_task_context","arguments":r#"{"taskId":"fake","path":"unoffered"}"#}]}).to_string())?;
    let returned: Value = serde_json::from_str(&send(&s)?)?;
    assert_eq!(
        returned["choices"][0]["message"]["tool_calls"][0]["function"]["arguments"],
        r#"{"taskId":"current"}"#
    );
    let sent: Value = serde_json::from_str(&fs::read_to_string(dsh.join("input.2"))?)?;
    assert_eq!(sent["tools"], request["tools"]);
    assert!(get(&sent["messages"][0], "content").contains("【隐去-"));
    assert!(!sent.to_string().contains("13900000000"));
    dsh_result(
        &dsh,
        3,
        &json!({"draft":"","calls":[{"name":"get_document","arguments":r#"{"documentId":"M1"}"#}]})
            .to_string(),
    )?;
    let err = send(&s).unwrap_err();
    assert!(err.to_string().contains("未提供的工具"), "{err}");
    assert_eq!(
        s.rows::<1>("SELECT status FROM native_audit ORDER BY id", [])?,
        [["未完成"], ["完成"], ["未完成"]]
    );
    Ok(())
}

#[test]
fn cli_cancellation_during_disclosure_and_after_spawn_stops_processing() -> Result<()> {
    let fixture = Fixture::new()?;
    let codex = fixture.install("codex")?;
    let mut s = fixture.service(false)?;
    s.activate_cli("codex")?;
    let send = |s: &Service| s.chat("cli/codex", "DSH 测试起草", "测试材料", "", &mut Vec::new());
    assert!(send(&s).is_err());
    assert!(!codex.join("args.1").exists());
    s.set("external", "on")?;
    s.set_review(|request, tx| {
        assert!(request.items.is_empty());
        tx.send(None).unwrap();
    });
    assert!(send(&s).unwrap_err().to_string().contains("本次请求未发出"));
    assert!(!codex.join("args.1").exists());
    assert!(
        s.rows::<1>("SELECT status FROM native_audit", [])?
            .is_empty()
    );

    s.set_review(|request, tx| tx.send(Some(vec![false; request.items.len()])).unwrap());
    fs::File::create(codex.join("wait.1"))?;
    let cancel = s.cancel.clone();
    let blocked = codex.join("blocked.1");
    let cancellation = thread::spawn(move || {
        let start = Instant::now();
        while !blocked.is_file() && start.elapsed() < Duration::from_secs(3) {
            thread::sleep(Duration::from_millis(10));
        }
        cancel.store(true, Ordering::Relaxed);
    });
    let result = send(&s);
    cancellation.join().unwrap();
    let err = result.unwrap_err();
    assert!(err.to_string().contains("已停止"), "{err}");
    assert!(fs::read_to_string(codex.join("input.1"))?.contains("测试材料"));
    let pid = fs::read_to_string(codex.join("blocked.1"))?;
    assert!(
        !Command::new("/bin/kill")
            .args(["-0", pid.trim()])
            .stderr(Stdio::null())
            .status()?
            .success()
    );
    assert_eq!(
        s.rows::<1>("SELECT status FROM native_audit", [])?,
        [["未完成"]]
    );
    assert!(s.rows::<1>("SELECT id FROM tasks", [])?.is_empty());
    Ok(())
}

#[test]
fn cli_cancelled_review_keeps_the_dsh_draft_without_starting_reviewer() -> Result<()> {
    let fixture = Fixture::new()?;
    let dsh = fixture.install("dsh")?;
    let codex = fixture.install("codex")?;
    let mut s = fixture.service(true)?;
    s.activate_cli("codex")?;
    s.activate_cli("dsh")?;
    s.save_roles(&json!({"writer":"cli/dsh", "reviewer":"cli/codex", "speech":"local"}))?;
    s.set("external", "on")?;
    dsh_result(
        &dsh,
        1,
        &json!({"draft":"保留的初稿","calls":[]}).to_string(),
    )?;
    s.set_review(|review, tx| {
        let answer = if review.stage == "DSH 第 1 次模型请求" {
            assert!(review.destination.starts_with("DSH CLI"));
            Some(vec![false; review.items.len()])
        } else {
            assert!(review.stage.starts_with("DSH 会审"));
            assert!(review.destination.starts_with("Codex CLI"));
            assert!(review.preview.contains("保留的初稿"));
            None
        };
        tx.send(answer).unwrap();
    });
    s.prepare_prompt(
        "deep",
        "",
        &json!({"model":"cli/dsh","title":"取消会审","topic":"保留初稿","org":""}),
    )?;
    let page = s.model_action("send", "", &json!({}))?;
    assert!(get(&page, "message").contains("初稿已保存"), "{page}");
    assert!(!codex.join("args.1").exists());
    assert!(!dsh.join("args.2").exists());
    assert_eq!(
        s.rows::<1>("SELECT content FROM draft_versions", [])?,
        [["保留的初稿"]]
    );
    assert_eq!(
        s.rows::<2>("SELECT model,status FROM native_audit", [])?,
        [["DSH CLI", "完成"]]
    );
    Ok(())
}
