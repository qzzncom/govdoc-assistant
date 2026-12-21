use super::*;
#[test]
fn selection_overlap_preserves_existing_styles_and_utf8() {
    let mut d = Rich::default();
    d.apply(0..6, BOLD, true);
    d.apply(3..9, UNDERLINE, true);
    assert_eq!(d.style(4), BOLD | UNDERLINE);
    d.apply(6..9, d.style(3), false);
    assert_eq!(d.spans, [(0..3, BOLD), (3..9, BOLD | UNDERLINE)]);
    d.apply(3..6, 0, false);
    d.edit("甲乙丙", "甲乙新增丙");
    assert_eq!(d.style(12), BOLD | UNDERLINE);
    assert_eq!(d.style(3), 0);
    assert!(d.valid("甲乙新增丙"));
    assert!(checked(&d.value(), "甲乙").is_err());
}
#[test]
fn tables_and_breaks_survive_disjoint_revisions() {
    let old = "摘要\n单位\t人数\n甲\t3\n结语";
    let start = old.find("单位").unwrap();
    let end = old.find("\n结语").unwrap();
    let d = Rich {
        tables: vec![start..end],
        breaks: vec![end + 1],
        spans: vec![(start..start + 6, BOLD)],
    };
    let new = "本月摘要\n单位\t人数\n甲\t38\n结语。";
    let data = remap(&d.value(), old, new);
    checked(&data, new).unwrap();
    let actual: Rich = serde_json::from_value(data).unwrap();
    assert_eq!(actual.breaks, vec![new.find("结语").unwrap()]);
    assert_eq!(actual.style(new.find("单位").unwrap()), BOLD);
    assert_eq!(&new[actual.tables[0].clone()], "单位\t人数\n甲\t38");
}
#[test]
fn rich_only_checkpoint_recovers_and_saves_a_real_version() -> Result<()> {
    let profile = tempfile::tempdir()?;
    let new = || {
        Service::open(
            profile.path(),
            profile.path(),
            Arc::new(AtomicBool::new(false)),
            |_| {},
        )
    };
    let mut service = new()?;
    let text = "请核实\n单位\t人数\n甲\t3\n结语";
    let doc = service.create_task(
        &json!({"title":"报送通知","docType":"通知","org":""}),
        text,
        "",
    )?;
    let task = get(&doc["screen"], "draftId");
    let start = text.find("单位").unwrap();
    let end = text.find("\n结语").unwrap();
    let style = Rich {
        spans: vec![(0..6, BOLD | MARK | ITALIC | UNDERLINE)],
        tables: vec![start..end],
        breaks: vec![end + 1],
    }
    .value();
    service.checkpoint(&json!({"screen":service.active.id,"checkpoint":text,"rich":style}))?;
    drop(service);
    let mut service = new()?;
    let recovered = service.edit(task)?;
    assert_eq!(recovered["screen"]["desk"]["recovery"], true);
    assert_eq!(recovered["screen"]["desk"]["rich"], style);
    let saved = service.write_action(
        "save",
        task,
        &json!({"content":text,"rich":style.to_string(),"officialCode":"办发〔2026〕3 号"}),
        &[],
    )?;
    assert_eq!(saved["screen"]["desk"]["version"], "2");
    assert_eq!(saved["screen"]["desk"]["recovery"], false);
    assert_eq!(saved["screen"]["desk"]["rich"], style);
    assert!(service.recovery_rich(task)?.is_none());
    let preview = service.write_action("preview", task, &json!({"content":text}), &[])?;
    let xml = get(&preview, "document");
    let doc = roxmltree::Document::parse(xml)?;
    for name in ["b", "i", "highlight", "u", "tbl", "pageBreakBefore"] {
        assert!(
            doc.descendants().any(|e| e.tag_name().name() == name),
            "{name} missing"
        );
    }
    assert_eq!(xml.matches("单位").count(), 1);
    assert!(xml.contains("办发〔2026〕3 号"));
    assert_eq!(
        doc.descendants()
            .filter(|e| e.tag_name().name() == "tc")
            .count(),
        4
    );
    let remove = service.write_action("save", task, &json!({"content":text,"rich":"null"}), &[])?;
    assert_eq!(remove["screen"]["desk"]["version"], "3");
    assert!(remove["screen"]["desk"]["rich"].is_null());
    Ok(())
}
#[test]
fn bulk_edits_never_duplicate_ranges_or_erase_intervening_styles() {
    let mut d = Rich::default();
    d.apply(0..3, BOLD, false);
    d.apply(3..6, ITALIC, false);
    d.apply(6..9, MARK, false);
    d.replace_all("甲乙甲", "东城乙东城", "甲", "东城");
    assert_eq!(d.style(6), ITALIC);
    assert_eq!(d.style(9), MARK);
    assert!(d.valid("东城乙东城"));
    d.edit("东城乙东城", "新的正文");
    assert!(d.valid("新的正文"));
    assert_eq!(d.spans, [(0..12, BOLD)]);
}
