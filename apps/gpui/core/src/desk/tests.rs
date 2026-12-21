use super::*;

fn open(dir: &Path) -> Result<Service> {
    Service::open(dir, dir, Arc::new(AtomicBool::new(false)), |_| {})
}

fn action(service: &mut Service, command: &str, values: Value) -> Result<Value> {
    let (key, _) = service
        .active
        .actions
        .iter()
        .find(|(_, name)| name.as_str() == command)
        .with_context(|| format!("操作未显示：{command}"))?;
    service.handle(json!({"screen":service.active.id,"action":key,"values":values}))
}

fn create_blank(service: &mut Service, title: &str) -> Result<Value> {
    service.handle(json!({"page":"workspace"}))?;
    action(service, "blank-draft", json!({"blankTitle":title}))
}

#[test]
fn blank_workspace_action_opens_a_local_editor_and_saves_the_first_edit() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut service = open(dir.path())?;
    let editor = create_blank(&mut service, "  ")?;
    let screen = &editor["screen"];
    assert_eq!(screen["page"], "workspace");
    assert_eq!(screen["desk"]["kind"], "editor");
    assert_eq!(screen["title"], UNTITLED);
    let paper = screen["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|block| block["key"] == "content")
        .context("正文输入框未显示")?;
    assert_eq!(paper["kind"], "paper");
    assert_eq!(paper["value"], "");
    let id = get(screen, "draftId");
    assert!(!id.is_empty());
    assert_eq!(service.latest(id)?[1], "");
    assert_eq!(
        service.rows::<2>(
            "SELECT origin,model_ref FROM draft_versions WHERE task_id=?",
            [id],
        )?,
        [["user".to_owned(), String::new()]]
    );

    let body = "一、工作安排\n周五汇总材料。";
    action(&mut service, &format!("save:{id}"), json!({"content":body}))?;
    let shelf = action(&mut service, "go:workspace", json!({}))?;
    assert_eq!(shelf["screen"]["desk"]["rows"][0]["title"], UNTITLED);
    assert_eq!(shelf["screen"]["desk"]["rows"][0]["version"], "2");
    let reopened = action(&mut service, &format!("edit:{id}"), json!({}))?;
    assert_eq!(reopened["screen"]["draftId"], id);
    assert_eq!(service.latest(id)?[1], body);
    Ok(())
}

#[test]
fn blank_titles_skip_occupied_names_in_the_workspace_and_trash() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut service = open(dir.path())?;
    let custom = create_blank(&mut service, "  问题清单  ")?;
    assert_eq!(custom["screen"]["title"], "问题清单");
    create_blank(&mut service, "未命名文稿 2")?;

    let first = create_blank(&mut service, "")?;
    assert_eq!(first["screen"]["title"], UNTITLED);
    let first_id = get(&first["screen"], "draftId");
    action(&mut service, &format!("delete:{first_id}"), json!({}))?;
    assert_eq!(service.trash_count()?, 1);
    for expected in ["未命名文稿 3", "未命名文稿 4"] {
        let editor = create_blank(&mut service, "")?;
        assert_eq!(editor["screen"]["title"], expected);
    }
    Ok(())
}

#[test]
fn workspace_shelf_controls_keep_the_optional_title_and_review_has_no_create_action() -> Result<()>
{
    let dir = tempfile::tempdir()?;
    let mut service = open(dir.path())?;
    let start = service.handle(json!({"page":"workspace"}))?;
    assert!(!get(&start["screen"]["desk"], "import").is_empty());
    let filtered = action(
        &mut service,
        "shelf:star/recent/0",
        json!({"query":"纪要","blankTitle":"待新建的文稿"}),
    )?;
    assert_eq!(filtered["fields"]["blankTitle"], "待新建的文稿");
    assert_eq!(filtered["screen"]["desk"]["tab"], "star");
    let review = service.handle(json!({"page":"review"}))?;
    assert_eq!(review["screen"]["desk"]["kind"], "shelf");
    assert!(
        !service
            .active
            .actions
            .values()
            .any(|act| act == "blank-draft")
    );
    assert!(
        !review["screen"]["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|block| block["key"] == "blankTitle")
    );
    assert!(
        service
            .desk_action("blank-draft", "", &json!({}), &[])
            .is_err()
    );
    Ok(())
}
