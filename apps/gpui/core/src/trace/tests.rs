use super::*;

fn invoke(service: &mut Service, command: &str, values: Value, files: &[PathBuf]) -> Result<Value> {
    let (action, _) = service
        .active
        .actions
        .iter()
        .find(|(_, value)| *value == command)
        .with_context(|| format!("缺少操作 {command}"))?;
    service.handle(
        json!({"screen":service.active.id,"action":action,"values":values,"selectedFiles":files}),
    )
}

fn issue<'a>(page: &'a Value, label: &str) -> &'a Value {
    page["screen"]["desk"]["issues"]
        .as_array()
        .unwrap()
        .iter()
        .find(|mark| mark["label"] == label)
        .unwrap()
}

#[test]
fn trace_quote_include_and_attach_survive_reindex_and_keep_distinct_locations() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut service = Service::open(
        tmp.path(),
        tmp.path(),
        Arc::new(AtomicBool::new(false)),
        |_| {},
    )?;
    let left = tmp.path().join("甲地");
    let right = tmp.path().join("乙地");
    fs::create_dir_all(&left)?;
    fs::create_dir_all(&right)?;
    let left = left.join("合成政策.txt");
    let right = right.join("合成政策.txt");
    let attachment = tmp.path().join("情况说明.txt");
    let padding = "甲".repeat(700);
    fs::write(&left, format!("{padding}甲地回访37户。"))?;
    fs::write(&right, "乙地回访37户。另有丙地回访137户。")?;
    fs::write(&attachment, "联络要求为2025年9月1日。")?;
    service.index_file(&left)?;
    service.index_file(&right)?;
    let hits = service.trace_hits("回访")?;
    let left_id = get(
        hits.iter()
            .find(|row| get(row, "text").contains("甲地"))
            .unwrap(),
        "id",
    )
    .to_owned();

    service.open_page("knowledge", "回访")?;
    let first = service.active.state["rows"]
        .as_array()
        .unwrap()
        .iter()
        .position(|row| get(row, "text").contains("甲地"))
        .unwrap();
    invoke(&mut service, &format!("source:{first}"), json!({}), &[])?;
    invoke(&mut service, "quote-source", json!({}), &[])?;
    let mut form = json!({"title":"核对合成数据","outline":"两地回访37户。\n依据《合成政策》。\n拟于2025年9月1日发出，合计99户。",
        "org":"","query":"回访","materials":service.active.state["materials"]});
    invoke(&mut service, "rag", form.clone(), &[])?;
    let next = service.active.state["hits"]
        .as_array()
        .unwrap()
        .iter()
        .position(|row| get(row, "text").contains("乙地"))
        .unwrap();
    let result = invoke(&mut service, &format!("include:{next}"), form.clone(), &[])?;
    form["materials"] = result["fields"]["materials"].clone();
    let result = invoke(
        &mut service,
        "attach",
        form.clone(),
        std::slice::from_ref(&attachment),
    )?;
    form["materials"] = result["fields"]["materials"].clone();
    let draft = invoke(&mut service, "manual", form, &[])?;
    let task = get(&draft["screen"], "draftId").to_owned();
    let persisted: String = service.db.query_row(
        "SELECT source_document_ids_json FROM tasks WHERE id=?",
        [&task],
        |row| row.get(0),
    )?;
    let ids: Value = serde_json::from_str(&persisted)?;
    assert_eq!(ids.as_array().unwrap().len(), 2);
    assert!(ids.as_array().unwrap().contains(&json!(left_id)));

    fs::write(&left, "调整后的原文改成20户。")?;
    service.index_file(&left)?;
    fs::remove_file(&right)?;
    fs::remove_file(&attachment)?;
    service.db.execute("DELETE FROM native_index", [])?;
    service.save_version(
        &task,
        "两地回访37户。依据《合成政策》。拟于2025年9月1日发出，合计99户。附件：情况说明.txt、另查“缺失.pdf”。",
        "校对分行",
        "",
    )?;
    let page = service.review_page(&task, "")?;
    let numeric = issue(&page, "37户");
    assert_eq!(numeric["candidateCount"], 2);
    let list = numeric["candidates"].as_array().unwrap();
    let quoted = list
        .iter()
        .find(|c| get(c, "path").contains("甲地"))
        .unwrap();
    assert_eq!(quoted["fragment"], "1/2");
    assert_eq!(quoted["location"], "提取文本第 1 行，第 705 字");
    assert!(get(quoted, "excerpt").contains("甲地回访37户"));
    for candidate in list {
        let highlighted = &get(candidate, "excerpt")[candidate["start"].as_u64().unwrap() as usize
            ..candidate["end"].as_u64().unwrap() as usize];
        assert_eq!(highlighted, "37户");
    }
    let title = issue(&page, "《合成政策》");
    assert_eq!(title["candidateCount"], 2);
    assert!(
        title["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["match"] == "title")
    );
    let date = issue(&page, "2025年9月1日");
    assert_eq!(date["candidates"][0]["title"], "情况说明.txt");
    let file = issue(&page, "情况说明.txt");
    assert_eq!(file["category"], "文件名称");
    assert_eq!(
        file["candidates"][0]["sourceExcerpt"],
        "联络要求为2025年9月1日。"
    );
    assert_eq!(issue(&page, "“缺失.pdf”")["candidateCount"], 0);
    assert_eq!(issue(&page, "99户")["candidateCount"], 0);
    Ok(())
}

#[test]
fn trace_legacy_inline_facts_match_only_complete_values_and_limit_candidates() {
    let references = format!(
        "具体数字为１３７户。\n{}\n材料明确引用《虚构文件》。",
        "另一个地方回访３７户。\n".repeat(10)
    );
    let page = proof(
        "这里回访37户。\n37户待确认，依据《虚构文件》和《其他文件》。",
        &json!({"references":references}),
        10,
    );
    let marks = page["issues"].as_array().unwrap();
    assert_eq!(marks[0]["candidateCount"], 10);
    assert_eq!(marks[0]["candidates"].as_array().unwrap().len(), 8);
    assert_eq!(
        marks[0]["candidates"][0]["location"],
        "参考材料第 2 行，第 8 字"
    );
    assert_eq!(marks[1]["candidateCount"], 10);
    assert_eq!(marks[3]["candidateCount"], 1);
    assert_eq!(marks[4]["candidateCount"], 0);
}

#[test]
fn trace_keeps_legacy_internal_sources_local_even_after_editing_excerpt() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut service = Service::open(
        tmp.path(),
        tmp.path(),
        Arc::new(AtomicBool::new(false)),
        |_| {},
    )?;
    service.db.execute(
        "INSERT INTO documents(id,title,source_path,source_type,content,knowledge_role,security_level,content_hash,metadata_json,created_at)
         VALUES ('old','合成材料','fixture.txt','txt','模拟项目','reference','internal','mock-hash','{}','2025-01-01')",
        [],
    )?;
    service.db.execute(
        "INSERT INTO chunks (id,document_id,section_path,paragraph_index,text,token_count,source_location,embedding_json)
         VALUES ('excerpt','old','[]',0,'模拟项目共37户',1,'第 5 页，会议结论','[]')",
        [],
    )?;
    service.model_action("save-model", "new", &json!({"name":"外部模拟","endpoint":"http://127.0.0.1:11329/v1","model":"fixture","scope":"cloud","auth":"none"}))?;
    let writer = service.setting("writer")?;
    service.set("external", "on")?;
    service.open_page("knowledge", "模拟项目")?;
    invoke(&mut service, "quote-source", json!({}), &[])?;
    let mut form = json!({"title":"本机任务","topic":"核对事实","model":writer,"materials":"编辑过的片段共37户","outline":"共37户","org":""});
    let error = invoke(&mut service, "generate", form.clone(), &[]).unwrap_err();
    assert!(error.to_string().contains("仅允许本机处理"));
    let page = invoke(&mut service, "manual", form.clone(), &[])?;
    let task = get(&page["screen"], "draftId");
    assert_eq!(service.task(task)?["securityLevel"], "internal");
    assert!(service.prepare_prompt("review", task, &json!({})).is_err());
    form["materials"] = "其他项目共47户".into();
    Ok(())
}

#[test]
fn official_reference_is_one_clickable_item() {
    let proof = proof(
        "根据示政发〔2026〕12号",
        &json!({"references":"示政发〔2026〕12号，报送有关情况。"}),
        10,
    );
    assert_eq!(proof["issues"].as_array().unwrap().len(), 1);
    assert_eq!(proof["issues"][0]["category"], "发文字号");
    assert_eq!(proof["issues"][0]["candidateCount"], 1);
}

#[test]
fn table_number_uses_complete_number_with_unit_and_never_matches_suffixes() {
    let result = proof(
        "东城\t25\t5",
        &json!({"references":"东城完成25个点位，西城125个点位，2025年。"}),
        10,
    );
    assert_eq!(result["issues"][0]["candidateCount"], 1);
    assert_eq!(result["issues"][1]["candidateCount"], 0);
}
