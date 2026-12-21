use super::*;
use crate::tests::{invoke, load};
use std::io::Read;

const BASE: &str = "标题行\n删除段\n共同甲\n旧稿\n共同乙\n尾段\n";
const PROPOSAL: &str = "标题行\n共同甲\n新稿\n共同乙\n新增段\n尾段\n";

fn draft(s: &mut Service, body: &str) -> Result<(String, String)> {
    s.create_task(&json!({"title":"原送审标题","docType":"通知"}), body, "")?;
    Ok(s.active.draft.clone().context("未打开文稿")?)
}

fn enter(s: &mut Service, task: &str) -> Result<Value> {
    s.edit(task)?;
    invoke(s, &format!("revision-center:{task}"), json!({}), &[])
}

fn compare(s: &mut Service, task: &str, base: &str) -> Result<Value> {
    enter(s, task)?;
    invoke(s, &format!("revision-compare:{base}"), json!({}), &[])
}

fn change_indices(view: &Value) -> Vec<(String, String)> {
    view["screen"]["desk"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["changed"] == true)
        .map(|r| (get(r, "type").to_string(), get(r, "index").to_string()))
        .collect()
}

#[test]
fn persisted_mixed_review_applies_exact_text_and_retains_history_and_annotations() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut s = load(temp.path())?;
    let (task, base) = draft(&mut s, BASE)?;
    s.save_version(&task, PROPOSAL, "模型调整", "mock")?;
    let proposed = s.latest(&task)?[2].clone();
    s.db.execute(
        "INSERT INTO native_comments VALUES('base-note',?1,'共同甲','原批注')",
        [&base],
    )?;
    s.db.execute(
        "INSERT INTO native_comments VALUES('proposed-note',?1,'新增段','新批注')",
        [&proposed],
    )?;
    let view = compare(&mut s, &task, &base)?;
    let batch = get(&s.active.state, "batch").to_string();
    let choices = change_indices(&view);
    assert_eq!(
        choices.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
        ["delete", "replace", "insert"]
    );
    let result = invoke(&mut s, &format!("revision-apply:{batch}"), json!({}), &[]);
    assert!(result.unwrap_err().to_string().contains("逐项"));
    for (kind, index) in &choices {
        let action = if kind == "replace" {
            "reject"
        } else {
            "accept"
        };
        invoke(
            &mut s,
            &format!("revision-decide:{batch}"),
            json!({"index":index,"decision":action}),
            &[],
        )?;
    }

    drop(s);
    let mut s = load(temp.path())?;
    enter(&mut s, &task)?;
    let view = invoke(&mut s, &format!("revision-history:{batch}"), json!({}), &[])?;
    assert_eq!(view["screen"]["desk"]["decided"], 3);
    let reply = invoke(&mut s, &format!("revision-apply:{batch}"), json!({}), &[])?;
    assert_eq!(reply["screen"]["desk"]["version"], "3");
    let [_, text, new, _] = s.latest(&task)?;
    assert_eq!(text, "标题行\n共同甲\n旧稿\n共同乙\n新增段\n尾段\n");
    assert_eq!(
        s.rows::<1>(
            "SELECT content FROM draft_versions WHERE id IN (?1,?2) ORDER BY version_no",
            [&base, &proposed]
        )?,
        [[BASE], [PROPOSAL]]
    );
    assert_eq!(
        s.rows::<2>(
            "SELECT excerpt,comment FROM native_comments WHERE version=? ORDER BY excerpt",
            [&new]
        )?
        .len(),
        2
    );
    enter(&mut s, &task)?;
    let history = invoke(&mut s, &format!("revision-history:{batch}"), json!({}), &[])?;
    assert_eq!(history["screen"]["desk"]["output"], 3);
    assert!(history["screen"]["desk"]["apply"].is_null());
    Ok(())
}

#[test]
fn recovery_and_a_newer_version_prevent_overwriting_unsaved_or_stale_work() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut s = load(temp.path())?;
    let (task, base) = draft(&mut s, "原文")?;
    s.save_version(&task, "模型文稿", "修订", "mock")?;
    let proposal = s.latest(&task)?[2].clone();
    let view = compare(&mut s, &task, &base)?;
    let batch = get(&s.active.state, "batch").to_string();
    let index = &change_indices(&view)[0].1;
    invoke(
        &mut s,
        &format!("revision-decide:{batch}"),
        json!({"index":index,"decision":"reject"}),
        &[],
    )?;
    s.db.execute(
        "INSERT INTO native_recovery VALUES(?1,?2,'尚未保存')",
        [&task, &proposal],
    )?;
    assert!(
        invoke(&mut s, &format!("revision-apply:{batch}"), json!({}), &[])
            .unwrap_err()
            .to_string()
            .contains("临时修改")
    );
    assert_eq!(s.latest(&task)?[1], "模型文稿");
    assert!(
        s.revision_action("review-lock", &proposal, &Value::Null, &[])
            .unwrap_err()
            .to_string()
            .contains("临时修改")
    );
    s.save_version(&task, "后续保存稿", "继续编辑", "")?;
    enter(&mut s, &task)?;
    let stale = invoke(&mut s, &format!("revision-history:{batch}"), json!({}), &[])?;
    assert_eq!(stale["screen"]["desk"]["stale"], true);
    assert!(stale["screen"]["desk"]["apply"].is_null());
    assert_eq!(s.latest(&task)?[1], "后续保存稿");
    Ok(())
}

#[test]
fn review_lock_keeps_exact_content_layout_and_outcomes_and_can_fork() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut s = load(temp.path())?;
    let (task, version) = draft(&mut s, "供审核的正文\n第二段")?;
    s.set(
        &format!("format/{task}"),
        r#"{"bodyFont":"楷体","bodySize":"18","linePt":"32"}"#,
    )?;
    s.set(
        &format!("official/{task}"),
        r#"{"officialHeader":"测试红头","officialCode":"模拟〔2026〕1号"}"#,
    )?;
    let style = json!({"spans":[[{"start":0,"end":3},1]]});
    assert!(
        invoke(
            &mut s,
            &format!("revision-center:{task}"),
            json!({"officialHeader":"未保存的标识"}),
            &[]
        )
        .unwrap_err()
        .to_string()
        .contains("公文要素")
    );
    assert!(
        invoke(
            &mut s,
            &format!("revision-center:{task}"),
            json!({"rich":style}),
            &[]
        )
        .unwrap_err()
        .to_string()
        .contains("保存当前格式")
    );
    rich::save(&s.db, &version, &style)?;
    s.db.execute(
        "INSERT INTO native_comments VALUES('locked-note',?1,'第二段','送审批注')",
        [&version],
    )?;
    enter(&mut s, &task)?;
    let view = invoke(&mut s, &format!("review-lock:{version}"), json!({}), &[])?;
    assert_eq!(view["screen"]["desk"]["version"], "1");
    let record = get(&s.active.state, "record").to_string();
    assert!(
        invoke(
            &mut s,
            &format!("review-outcome:{record}/changes"),
            json!({}),
            &[]
        )
        .is_err()
    );
    invoke(
        &mut s,
        &format!("review-outcome:{record}/changes"),
        json!({"reviewNote":"复核模拟金额"}),
        &[],
    )?;
    invoke(
        &mut s,
        &format!("review-outcome:{record}/passed"),
        json!({"reviewNote":"修改已确认"}),
        &[],
    )?;

    s.save_version(&task, "后来的正文", "后续编辑", "")?;
    s.db.execute("UPDATE tasks SET title='后改标题' WHERE id=?", [&task])?;
    s.set(
        &format!("official/{task}"),
        r#"{"officialHeader":"后改红头"}"#,
    )?;
    s.set(&format!("format/{task}"), r#"{"bodyFont":"宋体"}"#)?;
    s.db.execute(
        "UPDATE native_comments SET comment='后追加意见' WHERE id='locked-note'",
        [],
    )?;
    drop(s);
    let mut s = load(temp.path())?;
    enter(&mut s, &task)?;
    let record_view = invoke(&mut s, &format!("review-record:{record}"), json!({}), &[])?;
    assert_eq!(record_view["screen"]["title"], "原送审标题");
    assert_eq!(
        record_view["screen"]["desk"]["body"],
        "供审核的正文\n第二段"
    );
    assert_eq!(record_view["screen"]["desk"]["notes"][0][1], "送审批注");
    assert_eq!(
        record_view["screen"]["desk"]["outcomes"][0]["label"],
        "审稿通过"
    );
    assert_eq!(
        record_view["screen"]["desk"]["outcomes"][1]["note"],
        "复核模拟金额"
    );

    let export = invoke(
        &mut s,
        &format!("review-export:{record}"),
        json!({}),
        &[temp.path().to_owned()],
    )?;
    let file = fs::File::open(get(&export["fields"], "exportedPath"))?;
    let mut archive = zip::ZipArchive::new(file)?;
    let mut xml = String::new();
    archive
        .by_name("word/document.xml")?
        .read_to_string(&mut xml)?;
    assert_eq!(get(&record_view["screen"], "previewDocument"), xml);
    for content in [
        "原送审标题",
        "测试红头",
        "模拟〔2026〕1号",
        "楷体",
        "w:b",
        "供",
        "第二段",
    ] {
        assert!(xml.contains(content), "{content}");
    }
    assert!(!xml.contains("后改"));
    assert!(
        invoke(
            &mut s,
            &format!("review-fork:{record}"),
            json!({"reviewNote":"待记录的意见"}),
            &[]
        )
        .unwrap_err()
        .to_string()
        .contains("先记录")
    );

    let fork = invoke(&mut s, &format!("review-fork:{record}"), json!({}), &[])?;
    let fork_id = get(&fork["screen"], "draftId");
    assert_ne!(fork_id, task);
    assert_eq!(fork["screen"]["title"], "原送审标题（修订副本）");
    assert_eq!(s.latest(fork_id)?[1], "供审核的正文\n第二段");
    assert_eq!(s.draft_format(fork_id)?.values()["bodyFont"], "楷体");
    assert_eq!(
        s.official_for(fork_id, &Value::Null)?["officialHeader"],
        "测试红头"
    );
    assert_eq!(s.rich_at(&s.latest(fork_id)?[2])?, style);
    assert_eq!(s.latest(&task)?[1], "后来的正文");
    Ok(())
}

#[test]
fn older_version_locks_its_historical_heading_and_layout() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut s = load(temp.path())?;
    let (task, version) = draft(&mut s, "首版正文")?;
    s.set(&format!("format/{task}"), r#"{"bodyFont":"楷体"}"#)?;
    s.save_version(&task, "后来版本", "修改", "")?;
    s.db.execute("UPDATE tasks SET title='后来标题' WHERE id=?", [&task])?;
    s.set(&format!("format/{task}"), r#"{"bodyFont":"宋体"}"#)?;
    enter(&mut s, &task)?;
    let locked = invoke(&mut s, &format!("review-lock:{version}"), json!({}), &[])?;
    assert_eq!(locked["screen"]["title"], "原送审标题");
    assert_eq!(locked["screen"]["desk"]["estimatedLayout"], false);
    let [format] = s
        .rows::<1>(
            "SELECT format FROM native_review_records WHERE version=?",
            [version],
        )?
        .pop()
        .unwrap();
    assert_eq!(serde_json::from_str::<Value>(&format)?["bodyFont"], "楷体");
    Ok(())
}

#[test]
fn consecutive_changes_can_be_decided_independently_with_inline_terms() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut s = load(temp.path())?;
    let base_body = "开头\n本次完成三项。\n材料周三提交。\n过渡\n删除甲\n删除乙\n下一节\n结束";
    let proposal = "开头\n本次完成五项。\n材料周五提交。\n过渡\n下一节\n新增甲\n新增乙\n结束";
    let (task, base) = draft(&mut s, base_body)?;
    s.save_version(&task, proposal, "调整", "")?;
    let view = compare(&mut s, &task, &base)?;
    let rows: Vec<_> = view["screen"]["desk"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["changed"] == true)
        .collect();
    assert_eq!(
        rows.iter().map(|row| get(row, "type")).collect::<Vec<_>>(),
        ["replace", "replace", "delete", "delete", "insert", "insert"]
    );
    for (row, expected) in [(&rows[0], ["三", "五"]), (&rows[1], ["三", "五"])] {
        for (i, key) in ["old", "new"].into_iter().enumerate() {
            let range = &row["inline"][i][0];
            let start = range[0].as_u64().unwrap() as usize;
            let end = range[1].as_u64().unwrap() as usize;
            assert_eq!(get(row, key).get(start..end), Some(expected[i]));
        }
    }
    let batch = get(&s.active.state, "batch").to_owned();
    for (i, row) in rows.iter().enumerate() {
        invoke(
            &mut s,
            &format!("revision-decide:{batch}"),
            json!({"index":row["index"],"decision":if i%2==0 {"accept"}else{"reject"}}),
            &[],
        )?;
    }
    invoke(&mut s, &format!("revision-apply:{batch}"), json!({}), &[])?;
    assert_eq!(
        s.latest(&task)?[1],
        "开头\n本次完成五项。\n材料周三提交。\n过渡\n删除乙\n下一节\n新增甲\n结束"
    );
    Ok(())
}

#[test]
fn mixed_decisions_after_a_former_final_paragraph_preserve_line_endings() -> Result<()> {
    for (base, proposed, expected) in [
        ("旧尾", "新尾\n新增", "旧尾\n新增"),
        ("旧尾", "新尾\r\n新增", "旧尾\r\n新增"),
        ("旧尾\r\n删除", "新尾", "新尾\r\n删除"),
    ] {
        let changes = split_changes(base, proposed, &Value::Null, &Value::Null)?;
        assert_eq!(changes.len(), 2);
        let mut mixed = String::new();
        let mut original = String::new();
        let mut revised = String::new();
        for change in &changes {
            let proposed = match change.kind() {
                "insert" => true,
                "delete" => false,
                _ => base.ends_with("删除"),
            };
            change.append(&mut mixed, proposed);
            change.append(&mut original, false);
            change.append(&mut revised, true);
        }
        assert_eq!(mixed, expected);
        assert_eq!(original, base);
        assert_eq!(revised, proposed);
    }
    Ok(())
}

#[test]
fn whole_tables_remain_one_change_and_rejecting_all_restores_original_rich_layout() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut s = load(temp.path())?;
    let base_body = "固定开头\n甲\t乙\n丙\t丁\n固定过渡\n旧段\n固定结尾";
    let new_body = "固定开头\n固定过渡\n新段\n一\t二\n三\t四\n固定结尾";
    let (task, base) = draft(&mut s, base_body)?;
    let original_table = "甲\t乙\n丙\t丁";
    let new_table = "一\t二\n三\t四";
    let table = |body: &str, text: &str| {
        let start = body.find(text).unwrap();
        rich::Rich {
            tables: vec![start..start + text.len()],
            spans: vec![(0..3, rich::BOLD)],
            ..Default::default()
        }
        .value()
    };
    let base_rich = table(base_body, original_table);
    rich::save(&s.db, &base, &base_rich)?;
    s.save_version(&task, new_body, "模型调整", "mock")?;
    let proposed_id = s.latest(&task)?[2].clone();
    s.db.execute("DELETE FROM native_rich WHERE version=?", [&proposed_id])?;
    rich::save(&s.db, &proposed_id, &table(new_body, new_table))?;
    let view = compare(&mut s, &task, &base)?;
    let batch = get(&s.active.state, "batch").to_owned();
    let rows = view["screen"]["desk"]["rows"].as_array().unwrap();
    let changed: Vec<_> = rows.iter().filter(|r| r["changed"] == true).collect();
    assert_eq!(
        changed.iter().map(|r| get(r, "type")).collect::<Vec<_>>(),
        ["delete", "replace", "insert"]
    );
    assert_eq!(get(changed[0], "old"), format!("{original_table}\n"));
    assert_eq!(get(changed[2], "new"), format!("{new_table}\n"));
    for row in changed {
        invoke(
            &mut s,
            &format!("revision-decide:{batch}"),
            json!({"index":row["index"],"decision":"reject"}),
            &[],
        )?;
    }
    invoke(&mut s, &format!("revision-apply:{batch}"), json!({}), &[])?;
    let [_, body, version, _] = s.latest(&task)?;
    assert_eq!(body, base_body);
    assert_eq!(s.rich_at(&version)?, base_rich);
    Ok(())
}
