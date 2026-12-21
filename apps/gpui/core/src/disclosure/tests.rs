use super::*;

#[test]
fn disclosure_checks_structured_history_and_blocks_restricted_restoration() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut s = Service::open(
        tmp.path(),
        tmp.path(),
        Arc::new(AtomicBool::new(false)),
        |_| {},
    )?;
    s.set("external", "on")?;
    let source = r#"   {"results":[{"name":"虚构\"联系人","phone":"13900000000"}]}"#;
    let argument = json!({"query":"虚构\"联系人","topK":8}).to_string();
    let make = || {
        json!([
            {"role":"assistant","content":"","tool_calls":[
                {"id":"fixture-call","type":"function","function":{"name":"search_govdocs","arguments":argument}},
            ]},
            {"role":"tool","tool_call_id":"fixture-call","content":source}
        ])
    };
    let phone = "13900000000";
    let name = "虚构\"联系人";
    let mut pairs = Vec::new();
    s.set_review(move |review, tx| {
        assert_eq!(review.items.len(), 2);
        assert!(
            review
                .items
                .iter()
                .any(|item| item.original == name && item.occurrences == 2)
        );
        assert!(
            review
                .items
                .iter()
                .any(|item| item.original == phone && item.occurrences == 1)
        );
        assert!(!review.preview.contains(phone) && !review.preview.contains(name));
        tx.send(Some(
            review
                .items
                .iter()
                .map(|item| item.original == name)
                .collect(),
        ))
        .unwrap();
    });
    let mut payload = make();
    s.review_messages(
        &mut payload,
        "外部模拟".into(),
        "DSH 历史核对",
        name,
        &mut pairs,
        true,
    )?;
    let tool: Value = serde_json::from_str(get(&payload[1], "content"))?;
    assert_eq!(tool["results"][0]["name"], name);
    assert!(get(&tool["results"][0], "phone").starts_with("【隐去-"));
    let args: Value =
        serde_json::from_str(get(&payload[0]["tool_calls"][0]["function"], "arguments"))?;
    assert_eq!(args["query"], name);
    assert_eq!(args["topK"], 8);
    assert_eq!(payload[1]["tool_call_id"], "fixture-call");

    let restriction = "内部资料";
    let masked = sanitize(restriction, restriction, &mut pairs);
    let mut payload = json!([{"role":"user","content":masked}]);
    s.set_review(move |review, tx| {
        assert_eq!(review.items.len(), 1);
        assert_eq!(review.items[0].original, restriction);
        tx.send(Some(vec![true])).unwrap();
    });
    let err = s
        .review_messages(
            &mut payload,
            "外部模拟".into(),
            "DSH 历史核对",
            restriction,
            &mut pairs,
            true,
        )
        .unwrap_err();
    assert!(err.to_string().contains("受限标记"), "{err}");
    assert_eq!(payload[0]["content"], masked);
    Ok(())
}
