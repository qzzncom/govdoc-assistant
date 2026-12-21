mod chrome;
mod dashboard;
mod desk;
mod feedback;
mod layout;
mod manuscript;
mod style;
use crate::audio::Recording;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::{
    App, Context, Entity, EntityInputHandler, Image, ImageFormat, SharedString, Window, div, img,
    prelude::*, px, rgb,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};
use style::*;

#[derive(Clone)]
enum FormField {
    Single(Entity<InputState>),
    Multi(Entity<TextareaState>),
}

impl FormField {
    fn value(&self, cx: &App) -> SharedString {
        match self {
            Self::Single(input) => input.read(cx).value(),
            Self::Multi(input) => input.read(cx).value(),
        }
    }

    fn set_value(&self, value: String, window: &mut Window, cx: &mut App) {
        match self {
            Self::Single(input) => input.update(cx, |f, cx| f.set_value(value, window, cx)),
            Self::Multi(input) => input.update(cx, |f, cx| f.set_value(value, window, cx)),
        }
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Single(input) => input.update(cx, |f, cx| f.focus(window, cx)),
            Self::Multi(input) => input.update(cx, |f, cx| f.focus(window, cx)),
        }
    }
}

#[derive(Clone, Deserialize)]
struct Section {
    group: String,
    items: Vec<Route>,
}
#[derive(Clone, Deserialize)]
struct Route {
    id: String,
    label: String,
}
#[derive(Clone, Deserialize, Default)]
pub struct Screen {
    #[serde(rename = "trashCount")]
    trash_count: Option<usize>,
    #[serde(rename = "previewDocument")]
    preview_document: Option<String>,
    #[serde(rename = "draftId")]
    draft_id: Option<String>,
    #[serde(rename = "scrollKey")]
    scroll_key: Option<String>,
    id: String,
    page: String,
    title: String,
    blocks: Vec<Block>,
    #[serde(default)]
    desk: Value,
}
#[derive(Clone, Deserialize)]
struct Block {
    kind: String,
    label: String,
    #[serde(default)]
    key: String,
    #[serde(default)]
    value: String,
    #[serde(default)]
    choices: Vec<Choice>,
    #[serde(default)]
    primary: bool,
    #[serde(default)]
    row: String,
    #[serde(default)]
    presentation: String,
    #[serde(default)]
    detail: String,
    #[serde(default)]
    icon: String,
}
#[derive(Clone, Deserialize)]
struct Choice {
    value: String,
    label: String,
}
#[derive(Deserialize)]
pub struct Info {
    version: String,
    date: String,
}
#[derive(Deserialize)]
pub struct Message {
    #[serde(skip)]
    review: Option<(govdoc_core::Outgoing, govdoc_core::Decisions)>,
    #[serde(skip)]
    approval: Option<(String, std::sync::mpsc::Sender<bool>)>,
    info: Option<Info>,
    activate: Option<bool>,
    reply: Option<Reply>,
    progress: Option<String>,
    #[serde(rename = "canStop")]
    can_stop: Option<bool>,
    percent: Option<u8>,
    stage: Option<String>,
}
#[derive(Deserialize)]
struct Clip {
    data: String,
    start: f64,
    duration: f64,
}
#[derive(Deserialize)]
struct Reply {
    models: Option<Vec<String>>,
    clip: Option<Clip>,
    document: Option<String>,
    screen: Option<Screen>,
    error: Option<String>,
    message: Option<String>,
    fields: Option<BTreeMap<String, String>>,
}

impl Message {
    pub fn review(request: govdoc_core::Outgoing, answer: govdoc_core::Decisions) -> Self {
        Self {
            review: Some((request, answer)),
            reply: None,
            ..Self::invalid()
        }
    }
    pub fn approval(detail: String, answer: std::sync::mpsc::Sender<bool>) -> Self {
        Self {
            approval: Some((detail, answer)),
            reply: None,
            ..Self::invalid()
        }
    }

    pub fn invalid() -> Self {
        Self {
            review: None,
            approval: None,
            info: None,
            activate: None,
            progress: None,
            can_stop: None,
            percent: None,
            stage: None,
            reply: Some(Reply {
                models: None,
                clip: None,
                document: None,
                screen: None,
                error: Some("当前内容无法显示，请重新打开栏目。".into()),
                message: None,
                fields: None,
            }),
        }
    }
}

struct PendingReview {
    request: govdoc_core::Outgoing,
    answer: govdoc_core::Decisions,
    choices: Vec<Option<bool>>,
    scroll: gpui_kit::ScrollHandle,
    preview_open: bool,
}
pub struct Desktop {
    outgoing: Option<PendingReview>,
    root_focus: gpui_kit::FocusHandle,
    backend: crate::runtime::Backend,
    sections: Vec<Section>,
    titles: BTreeMap<String, [String; 2]>,
    search: Entity<InputState>,
    _search_events: gpui_kit::Subscription,
    office: desk::Office,
    manuscript: manuscript::State,
    inspector_tab: String,
    inspector_visible: Option<bool>,
    dragging_title: bool,
    screen: Screen,
    fields: BTreeMap<String, FormField>,
    choices: BTreeMap<String, String>,
    preview: Option<crate::preview::Preview>,
    ready: bool,
    can_stop: bool,
    status: String,
    error: bool,
    version: String,
    date: String,
    compact: Option<bool>,
    subscriptions: Vec<gpui_kit::Subscription>,
    scroll: gpui_kit::ScrollHandle,
    confirming: bool,
    progress: feedback::Progress,
    narrow_inspector: bool,
    nav_scroll: gpui_kit::ScrollHandle,
    recording: Option<Recording>,
    pending_recording: Option<String>,
    playback: Option<crate::audio::Playback>,
    logo: Arc<Image>,
    landscape: Arc<Image>,
}
impl Desktop {
    pub fn new(
        events: async_channel::Receiver<Message>,
        backend: crate::runtime::Backend,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.spawn_in(window, async move |view, cx| {
            while let Ok(event) = events.recv().await {
                if view
                    .update_in(cx, |this, window, cx| {
                        if let Some((request, answer)) = event.review {
                            if this.progress.stopping || this.outgoing.is_some() {
                                let _ = answer.send(None);
                            } else {
                                this.root_focus.focus(window, cx);
                                this.outgoing = Some(PendingReview {
                                    choices: vec![None; request.items.len()],
                                    request,
                                    answer,
                                    scroll: gpui_kit::ScrollHandle::new(),
                                    preview_open: false,
                                });
                            }
                        }
                        if let Some((detail, answer)) = event.approval {
                            use gpui_kit::{PromptButton, PromptLevel};
                            if this.progress.stopping {
                                let _ = answer.send(false);
                            } else {
                                let result = window.prompt(
                                    PromptLevel::Warning,
                                    "将以下片段发给本次写作和会审模型？",
                                    Some(&detail),
                                    &[
                                        PromptButton::Cancel("拒绝".into()),
                                        PromptButton::Other("仅本次允许".into()),
                                    ],
                                    cx,
                                );
                                cx.spawn_in(window, async move |_, _| {
                                    let _ = answer.send(matches!(result.await, Ok(1)));
                                })
                                .detach();
                            }
                        }
                        if let Some(info) = event.info {
                            this.version = info.version;
                            this.date = info.date;
                            this.request(json!({"page":"home"}), cx);
                        }
                        if event.activate == Some(true) {
                            window.activate_window();
                        }
                        if let Some(status) = event.progress {
                            if !this.progress.stopping {
                                this.can_stop = event.can_stop.unwrap_or(false);
                                this.progress.stage = event.stage.unwrap_or_default();
                                this.progress.percent = event.percent;
                                this.status = status;
                            }
                        }
                        if let Some(reply) = event.reply {
                            this.outgoing = None;
                            this.ready = true;
                            this.can_stop = false;
                            this.progress = feedback::Progress::default();
                            this.error = reply.error.is_some();
                            this.status = reply.error.or(reply.message).unwrap_or_default();
                            if this.pending_recording.is_some() {
                                if !this.error {
                                    this.pending_recording = None;
                                } else {
                                    this.status
                                        .push_str(" 录音仍暂存在本机内存，可重新选择转写方式。");
                                }
                            }
                            if let Some(models) = reply.models {
                                this.office.model_catalog = models;
                            }
                            if let Some(clip) = reply.clip {
                                this.playback = None;
                                match crate::audio::Playback::start(
                                    &clip.data,
                                    clip.start,
                                    clip.duration,
                                ) {
                                    Ok(audio) => {
                                        this.playback = Some(audio);
                                        this.status = "正在回听所选发言".into();
                                    }
                                    Err(e) => {
                                        this.error = true;
                                        this.status = format!("无法播放录音：{e}");
                                    }
                                }
                            }
                            if let Some(xml) = reply.document {
                                match crate::preview::Preview::parse(&xml) {
                                    Ok(p) => {
                                        this.manuscript.master_preview =
                                            xml.trim_start().starts_with('{');
                                        this.preview = Some(p);
                                        this.manuscript.preview_scroll = Default::default();
                                        this.manuscript.find_open = false;
                                        this.narrow_inspector = false;
                                    }
                                    Err(e) => {
                                        this.status = e;
                                        this.error = true;
                                    }
                                }
                            }
                            if let Some(screen) = reply.screen {
                                this.playback = None;
                                this.load(screen, window, cx);
                            }
                            for (key, value) in reply.fields.unwrap_or_default() {
                                if this.screen.desk["kind"] == "editor" {
                                    if key == "_officialSaved" {
                                        for b in &mut this.screen.blocks {
                                            if this.screen.desk["official"].get(&b.key).is_some()
                                                && let Some(field) = this.fields.get(&b.key)
                                            {
                                                b.value = field.value(cx).to_string();
                                                this.screen.desk["official"][&b.key] =
                                                    json!(b.value);
                                            }
                                        }
                                        continue;
                                    }
                                    if key == "_renamedTitle" {
                                        this.screen.title = value;
                                        window.set_window_title(&this.screen.title);
                                        this.manuscript.renaming = false;
                                        continue;
                                    }
                                    if key == "_formatSaved" {
                                        this.remember_format();
                                        continue;
                                    }
                                }
                                if this.screen.desk["kind"] == "conference" && key == "message" {
                                    this.office.tab = 2;
                                }
                                if let Some(field) = this.fields.get(&key) {
                                    field.set_value(value, window, cx);
                                }
                            }
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
            let _ = cx.update(|_, cx| cx.quit());
        })
        .detach();
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索本地资料…"));
        let search_events = cx.subscribe_in(&search, window, |this, _, e, window, cx| {
            if matches!(e, gpui_kit::component::input::InputEvent::PressEnter { .. }) {
                this.search_library(window, cx);
            }
        });
        let root_focus = cx.focus_handle();
        root_focus.focus(window, cx);
        Self {
            outgoing: None,
            root_focus,
            backend,
            titles: serde_json::from_str(include_str!("../../desktop/src/shared/page-titles.json"))
                .expect("栏目名称"),
            search,
            _search_events: search_events,
            office: Default::default(),
            manuscript: Default::default(),
            inspector_tab: "意见".into(),
            inspector_visible: None,
            dragging_title: false,
            sections: serde_json::from_str(include_str!(
                "../../desktop/src/shared/navigation.json"
            ))
            .expect("导航配置"),
            screen: Screen::default(),
            fields: Default::default(),
            choices: Default::default(),
            preview: None,
            ready: false,
            can_stop: false,
            status: "正在连接本机服务…".into(),
            error: false,
            compact: None,
            confirming: false,
            progress: feedback::Progress::default(),
            narrow_inspector: false,
            nav_scroll: gpui_kit::ScrollHandle::new(),
            subscriptions: Vec::new(),
            scroll: gpui_kit::ScrollHandle::new(),
            recording: None,
            pending_recording: None,
            playback: None,
            version: String::new(),
            date: String::new(),
            landscape: Arc::new(Image::from_bytes(
                ImageFormat::Svg,
                include_bytes!("shell/landscape.svg").to_vec(),
            )),
            logo: Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!("../../desktop/build/icon.png").to_vec(),
            )),
        }
    }
    fn request(&mut self, request: Value, cx: &mut Context<Self>) {
        if let Some(audio) = request["audio"].as_str() {
            self.pending_recording = Some(audio.to_owned());
        } else if self.pending_recording.is_some() {
            self.ready = true;
            self.status = "录音尚未转写，请先重试或放弃这段录音。".into();
            cx.notify();
            return;
        }
        self.ready = false;
        self.error = false;
        self.status = self
            .screen
            .blocks
            .iter()
            .find(|b| b.kind == "action" && request["action"].as_str() == Some(&b.key))
            .filter(|b| b.presentation != "list")
            .map(|b| format!("正在{}…", b.label))
            .unwrap_or_else(|| {
                if request.get("audio").is_some() {
                    "正在转写录音…".into()
                } else {
                    "正在打开…".into()
                }
            });
        self.start_timer(cx);
        self.backend.send(request);
    }
    fn dirty(&self, cx: &App) -> bool {
        if self.screen.desk["kind"] == "editor"
            && (self.format_changed()
                || self.manuscript.rich != self.manuscript.baseline
                || self.manuscript.grid.is_some())
        {
            return true;
        }
        if self.screen.desk["kind"] == "proof" && self.screen.desk["save"].is_string() {
            return true;
        }
        self.screen
            .blocks
            .iter()
            .filter(|b| {
                !matches!(
                    b.key.as_str(),
                    "findMeeting" | "sample" | "masked" | "blankTitle"
                ) && (b.key != "query" || self.screen.page == "assignment")
                    && !(self.screen.page == "review" && b.key == "mode")
            })
            .any(|b| {
                self.fields.get(&b.key).is_some_and(|f| {
                    let text = f.value(cx);
                    let unfinished = match self.screen.page.as_str() {
                        "new" => matches!(
                            b.key.as_str(),
                            "title"
                                | "topic"
                                | "constraints"
                                | "materials"
                                | "outline"
                                | "recipients"
                        ),
                        "assignment" => b.key == "message",
                        "learning" => {
                            b.key == "rule" && self.screen.desk["detail"]["fromNote"] == true
                        }
                        "review" => b.key == "quick",
                        _ => {
                            self.screen.draft_id.is_some()
                                && matches!(
                                    b.key.as_str(),
                                    "suggestion" | "reason" | "feedbackReason"
                                )
                        }
                    };
                    text.as_ref() != b.value || (unfinished && !text.trim().is_empty())
                }) || self.choices.get(&b.key).is_some_and(|v| v != &b.value)
            })
    }
    fn values(&mut self, window: &mut Window, cx: &mut Context<Self>) -> BTreeMap<String, String> {
        let mut v = self.choices.clone();
        if self.screen.desk["kind"] == "editor" {
            self.sync_rich(cx);
            v.insert("rich".into(), self.manuscript.rich.value().to_string());
        }
        if self.screen.desk["kind"] == "brief" {
            v.insert("_view".into(), self.office.tab.to_string());
            v.insert("_method".into(), self.office.method.to_string());
        }
        if self.screen.desk["kind"] == "proof"
            && let Some(i) = self.office.mark
        {
            v.insert("anchor".into(), i.to_string());
        }
        for (key, field) in &self.fields {
            v.insert(key.clone(), field.value(cx).to_string());
            if key == "content"
                && let FormField::Multi(field) = field
            {
                let selection =
                    field.update(cx, |state, cx| state.selected_text_range(false, window, cx));
                if let Some(range) = selection {
                    v.insert("start".into(), range.range.start.to_string());
                    v.insert("end".into(), range.range.end.to_string());
                }
            }
        }
        v
    }
    fn choose_paths(
        &mut self,
        action: &str,
        mode: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.ready || self.recording.is_some() {
            return;
        }
        let skill_transfer = self.screen.desk["kind"] == "skills";
        if skill_transfer && (self.dirty(cx) || self.screen.desk["detail"]["new"] == true) {
            self.status = "请先保存当前规则".into();
            cx.notify();
            return;
        }
        self.ready = false;
        self.error = false;
        let directory = matches!(mode, "select-library-directory" | "export-folder");
        let prompt = match mode {
            "select-library-directory" => "选择资料库文件夹",
            "export-folder" => "选择保存目录",
            "select-skill-packages" => "选择 .qzznskill 技能包或 ZIP 合集",
            _ => "选择文件",
        };
        let values = self.values(window, cx);
        self.status = prompt.into();
        cx.notify();
        let choose = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: !directory,
            directories: directory,
            multiple: !directory && mode != "select-draft",
            prompt: Some(prompt.into()),
        });
        let action = action.to_owned();
        cx.spawn_in(window, async move |view, cx| {
            let result = choose.await;
            let _ = view.update_in(cx, |this, _, cx| {
                this.ready = true;
                match result {
                    Ok(Ok(Some(_))) if skill_transfer && this.dirty(cx) => {
                        this.status = "规则已修改，请保存后重新操作".into();
                    }
                    Ok(Ok(Some(paths))) if !paths.is_empty() => {
                        this.request(
                            json!({"screen":this.screen.id,"action":action,"selectedFiles":paths,"values":values}), cx,
                        );
                        this.status = "正在处理…".into();
                    }
                    Ok(Ok(_)) => this.status = "已取消选择".into(),
                    Ok(Err(e)) => {
                        this.error = true;
                        this.status = format!("无法打开文件选择窗口：{e}");
                    }
                    Err(_) => {
                        this.error = true;
                        this.status = "文件选择窗口意外关闭，请重试。".into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn search_library(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ready || self.recording.is_some() {
            return;
        }
        let query = self.search.read(cx).value().trim().to_string();
        if query.is_empty() {
            self.search.update(cx, |s, cx| s.focus(window, cx));
            return;
        }
        self.leave(Some(json!({"page":"knowledge","search":query})), window, cx);
    }
    fn load(&mut self, screen: Screen, window: &mut Window, cx: &mut Context<Self>) {
        let same_editor = self.screen.desk["kind"] == "editor"
            && screen.desk["kind"] == "editor"
            && self.screen.draft_id == screen.draft_id;
        let old_body = same_editor
            .then(|| self.fields.get("content").cloned())
            .flatten();
        let old_choices = if same_editor {
            self.choices.clone()
        } else {
            BTreeMap::new()
        };
        self.office.reset(&self.screen, &screen);
        if self.screen.draft_id != screen.draft_id {
            self.inspector_tab = "意见".into();
            self.narrow_inspector = false;
        }
        self.preview = screen
            .preview_document
            .as_deref()
            .and_then(|xml| crate::preview::Preview::parse(xml).ok());
        self.subscriptions.clear();
        if screen.scroll_key.is_none() || self.screen.scroll_key != screen.scroll_key {
            self.scroll = gpui_kit::ScrollHandle::new();
        }
        // Keep unfinished side-panel inputs when the same document reloads after saving or annotating.
        let mut retained = BTreeMap::new();
        if screen.desk["kind"] == "editor" && screen.draft_id == self.screen.draft_id {
            let new_version = screen.desk["version"] != self.screen.desk["version"];
            for key in [
                "template",
                "officialHeader",
                "officialCode",
                "officialSigner",
                "officialAttachments",
                "officialImprint",
                "issuer",
                "date",
                if new_version { "suggestion" } else { "reason" },
            ] {
                if let Some(field) = self.fields.get(key) {
                    retained.insert(key, field.value(cx).to_string());
                }
            }
        }
        self.fields.clear();
        self.choices.clear();
        let live = matches!(
            screen.desk["kind"].as_str(),
            Some(
                "dispatch"
                    | "conference"
                    | "brief"
                    | "skills"
                    | "organizations"
                    | "library"
                    | "accounts"
                    | "trash"
                    | "privacy"
            )
        );
        for block in &screen.blocks {
            if block.kind == "choice" {
                self.choices.insert(block.key.clone(), block.value.clone());
            }
            if ["field", "long", "paper", "secret"].contains(&block.kind.as_str()) {
                let placeholder = match block.key.as_str() {
                    "blankTitle" => "留空自动命名",
                    "query" if screen.page == "trash" => "搜索名称或资料路径",
                    "query" if screen.desk["kind"] == "skills" => {
                        match screen.desk["scope"].as_str() {
                            Some("notes") => "按文稿标题或改稿摘要筛选",
                            Some("custom") => "按规则名称或摘要筛选",
                            _ => "按名称、文种或场景筛选",
                        }
                    }
                    "query" if screen.desk["kind"] == "organizations" => "搜索全称、简称或地区",
                    "query" if screen.desk["kind"] == "library" => "搜索文件名、正文或文号",
                    "name" if screen.page == "organization" => "填写正式发文时使用的全称",
                    "short" if screen.page == "organization" => "常用简称",
                    "level" if screen.page == "organization" => "例如县级",
                    "region" if screen.page == "organization" => "省、市或区县",
                    "context" if screen.page == "organization" => {
                        "说明单位的职责范围、常用称谓和正式行文要求。"
                    }
                    "label" if screen.page == "learning" => "例如督办通知的反馈要求",
                    "rule" if screen.page == "learning" => {
                        "写清适用场景和具体写法，每项要求单独一行。"
                    }
                    "query" if screen.desk["kind"] == "shelf" => "搜索标题或文种",
                    "key" => "输入服务密钥",
                    "endpoint" => "https://…",
                    "model" => "输入模型 ID 或查询服务目录",
                    "words" => "每行填写一个姓名、单位简称或项目名称",
                    "sample" => "输入需要预览的非涉密示例文字",
                    "quick" => "在这里粘贴正文，或打开本地文件。",
                    "content" => "在此输入正文……",
                    "message" if screen.page == "meetings" => {
                        "在此记录讨论内容，或导入已有实录、音视频。"
                    }
                    "title" if screen.page == "meetings" => "输入会议名称",
                    "findMeeting" => "搜索会议名称",
                    "when" => "例如 12 月 21 日 14 时",
                    "place" => "会议室或线上会议",
                    "host" => "姓名或职务",
                    "people" => "按单位或姓名填写",
                    "followup" => "写下已确定的事项、责任人和完成时限。",
                    "query" if screen.page == "assignment" => "留空时按交办内容检索",
                    "query" if screen.page == "new" => "输入关键词、文号或资料名称",
                    "query" => "搜索政策、历史公文、单位资料……",
                    "materials" if screen.page == "assignment" => {
                        "粘贴政策依据或工作数据，也可以直接导入文档。"
                    }
                    "constraints" if screen.page == "assignment" => {
                        "例如周五前报送，篇幅控制在 800 字内。"
                    }
                    "message" if screen.page == "assignment" => {
                        "说明要写什么、发给谁、需要解决什么问题。也可以从下方示例开始。"
                    }
                    "message" => "例如，根据防汛检查台账，给各乡镇起草一份整改通知，周五前反馈。",
                    "title" => "输入公文标题",
                    "materials" => "粘贴材料，或选择文件、检索知识库添加依据。",
                    "outline" => "按段落填写提纲，可随时调整。",
                    "topic" => "写清背景、希望解决的问题和需要强调的事项。",
                    "docType" => "例如通知、请示、讲话稿",
                    "recipients" => "例如各乡镇人民政府、县直各单位",
                    "objective" => "希望读者了解或落实什么",
                    "authorRole" => "例如县政府办公室",
                    "constraints" => "例如只用本次材料中的数据。每行写一条。",
                    "suggestion" => "写下希望调整的地方和方向……",
                    "reason" | "feedbackReason" => "请说明这次修改的原因……",
                    _ => "",
                };
                let initial = retained
                    .remove(block.key.as_str())
                    .unwrap_or_else(|| block.value.clone());
                let input = if matches!(block.kind.as_str(), "long" | "paper") {
                    let manuscript = screen.desk["kind"] == "editor" && block.key == "content";
                    let reuse = match &old_body {
                        Some(FormField::Multi(state))
                            if manuscript
                                && state.read(cx).value().as_ref() == initial.as_str() =>
                        {
                            Some(state.clone())
                        }
                        _ => None,
                    };
                    let input = reuse.unwrap_or_else(|| {
                        cx.new(|cx| {
                            let state = TextareaState::new(window, cx).placeholder(placeholder);
                            if manuscript {
                                state.auto_grow(1, 20_000)
                            } else {
                                state
                            }
                            .default_value(initial)
                        })
                    });
                    if live {
                        self.subscriptions.push(cx.subscribe(&input, |_, _, e, cx| {
                            if matches!(e, gpui_kit::component::input::InputEvent::Change) {
                                cx.notify()
                            }
                        }));
                    }
                    if block.kind == "paper" && screen.draft_id.is_some() {
                        let id = screen.id.clone();
                        self.subscriptions
                            .push(cx.subscribe(&input, move |this, field, event, cx| {
                            if matches!(event, gpui_kit::component::input::InputEvent::Change) {
                                if this.screen.desk.is_null(){this.inspector_tab = "改动".into();}
                                cx.notify();
                                if this.screen.desk["kind"]=="editor"{
                                    this.sync_rich(cx);
                                    this.checkpoint_styles(cx);
                                }else{
                                    this.backend.send(json!({"screen":id,"checkpoint":field.read(cx).value().as_ref()}));
                                }
                            }
                        }));
                    }
                    FormField::Multi(input)
                } else {
                    let input = cx.new(|cx| {
                        InputState::new(window, cx)
                            .placeholder(placeholder)
                            .masked(block.kind == "secret")
                            .default_value(initial)
                    });
                    if live {
                        let invalidate_models = matches!(block.key.as_str(), "key" | "endpoint");
                        let reset_secret =
                            screen.desk["kind"] == "accounts" && block.key == "endpoint";
                        let recycle_filter = screen.page == "trash" && block.key == "query";
                        let reset_list = block.key == "findMeeting"
                            || (block.key == "query"
                                && matches!(
                                    screen.desk["kind"].as_str(),
                                    Some("skills" | "organizations")
                                ));
                        self.subscriptions.push(cx.subscribe_in(
                            &input,
                            window,
                            move |this, _, e, w, cx| {
                                if matches!(e, gpui_kit::component::input::InputEvent::Change) {
                                    if reset_secret
                                        && let Some(key) = this.fields.get("key")
                                        && !key.value(cx).is_empty()
                                    {
                                        key.set_value(String::new(), w, cx);
                                        this.status =
                                            "服务地址已改变，请重新输入该服务的密钥。".into();
                                    }
                                    if invalidate_models {
                                        this.office.model_catalog.clear();
                                    }
                                    if recycle_filter {
                                        this.office.reset_trash_filter();
                                    }
                                    if reset_list {
                                        this.office.side = gpui_kit::ScrollHandle::new();
                                    }
                                    cx.notify()
                                }
                            },
                        ));
                    }
                    if block.key == "query" || block.key == "blankTitle" {
                        let label = if block.key == "blankTitle" {
                            "新建空白文稿"
                        } else {
                            "搜索"
                        };
                        let action = screen
                            .blocks
                            .iter()
                            .find(|b| b.kind == "action" && b.label == label)
                            .map(|b| b.key.clone());
                        if let Some(action) = action {
                            self.subscriptions.push(cx.subscribe_in(&input, window, move |this, _, event, w, cx| {
                                if this.ready && this.recording.is_none()
                                    && matches!(event, gpui_kit::component::input::InputEvent::PressEnter { .. }) {
                                    let values = this.values(w, cx);
                                    this.request(json!({"action":action,"screen":this.screen.id,"values":values}), cx);
                                    cx.notify();
                                }
                            }));
                        }
                    }
                    FormField::Single(input)
                };
                self.fields.insert(block.key.clone(), input);
            }
        }
        self.root_focus.focus(window, cx);
        let title = if screen.title.is_empty() {
            self.titles
                .get(&screen.page)
                .map_or("公文助手", |v| v[0].as_str())
        } else {
            &screen.title
        };
        window.set_window_title(title);
        self.screen = screen;
        if self.screen.desk["kind"] == "editor" {
            self.prepare_editor(old_choices, window, cx);
        } else {
            self.manuscript = Default::default();
        }
    }
    fn navigate(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.ready && self.recording.is_none() {
            self.leave(Some(json!({"page":id})), window, cx);
        }
    }
    fn record(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ready {
            return;
        }
        if let Some(audio) = self.pending_recording.take() {
            let values = self.values(window, cx);
            self.request(
                json!({"screen":self.screen.id,"audio":audio,"values":values}),
                cx,
            );
            cx.notify();
            return;
        }
        let result = if let Some(capture) = self.recording.take() {
            capture.finish().map(|audio| {
                let values = self.values(window, cx);
                self.request(
                    json!({"screen":self.screen.id,"audio":audio,"values":values}),
                    cx,
                );
            })
        } else {
            Recording::start().map(|capture| {
                self.recording = Some(capture);
                self.error = false;
                self.status = "每段最长 10 分钟。云端转写前需确认原声发送。".into();
                self.start_timer(cx);
            })
        };
        if let Err(e) = result {
            self.progress = feedback::Progress::default();
            self.status = e;
            self.error = true;
        }
        cx.notify();
    }
    fn block(&self, b: &Block, cx: &Context<Self>) -> gpui_kit::AnyElement {
        let label = b.label.clone();
        let key = b.key.clone();
        match b.kind.as_str() {
            "audit" | "keystroke" => {
                let p = palette(cx);
                let audit = b.kind == "audit";
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(p.line))
                    .text_size(px(14.))
                    .when(audit, |d| {
                        d.child(div().text_color(rgb(p.muted)).child(b.value.clone()))
                    })
                    .child(div().min_w(px(80.)).flex_1().child(label))
                    .when(audit, |d| {
                        d.child(
                            div()
                                .min_w(px(120.))
                                .flex_1()
                                .text_color(rgb(p.muted))
                                .child(b.detail.clone()),
                        )
                    })
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(p.tint))
                            .text_color(rgb(p.accent))
                            .child(if audit {
                                b.presentation.clone()
                            } else {
                                b.detail.clone()
                            }),
                    )
                    .into_any_element()
            }
            "excerpt" => div()
                .text_size(px(17.))
                .line_height(px(30.))
                .max_w(px(850.))
                .mx_auto()
                .child(label)
                .into_any_element(),
            "heading" => div()
                .mt_3()
                .text_lg()
                .when(b.presentation == "warning", |d| {
                    d.text_color(rgb(0x9a3429))
                        .bg(rgb(0xfff2ee))
                        .rounded_md()
                        .px_3()
                        .py_2()
                })
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child(label)
                .into_any_element(),
            "text" => div()
                .text_size(px(15.))
                .line_height(px(24.))
                .text_color(rgb(palette(cx).muted))
                .when(b.presentation == "before", |d| {
                    d.text_color(rgb(0x8d3327))
                        .bg(rgb(0xfff2ee))
                        .rounded_md()
                        .p_3()
                })
                .when(b.presentation == "after", |d| {
                    d.text_color(rgb(0x1a5945))
                        .bg(rgb(0xe8f5ef))
                        .rounded_md()
                        .p_3()
                })
                .child(label)
                .into_any_element(),
            "choice" => self.picker(b, cx),
            "record" => button(
                "microphone".into(),
                if self.recording.is_some() {
                    "结束录音并转写"
                } else {
                    "开始录音"
                }
                .into(),
                self.recording.is_some(),
            )
            .on_click(cx.listener(|this, _, w, cx| this.record(w, cx)))
            .into_any_element(),
            "action" => self.action_view(b, cx),
            _ => {
                let Some(field) = self.fields.get(&key) else {
                    return div().into_any_element();
                };
                let input = match field {
                    FormField::Single(state) => Input::new(state)
                        .aria_label(label.clone())
                        .h(px(37.))
                        .disabled(!self.ready)
                        .into_any_element(),
                    FormField::Multi(state) => {
                        let input = Textarea::new(state)
                            .aria_label(label.clone())
                            .disabled(!self.ready);
                        match (b.kind.as_str(), key.as_str()) {
                            ("paper", "message") => input.h(px(360.)).text_size(px(16.)),
                            ("paper", _) => input
                                .appearance(false)
                                .h(px(570.))
                                .p_5()
                                .text_size(px(19.))
                                .line_height(px(32.))
                                .font_family(if cfg!(target_os = "macos") {
                                    "Songti SC"
                                } else {
                                    "SimSun"
                                }),
                            (_, "outline") => input.h(px(174.)).text_size(px(16.)),
                            (_, "message") => input.h(px(136.)).text_size(px(16.)),
                            _ => input.h(px(116.)),
                        }
                        .into_any_element()
                    }
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .when(b.kind != "paper" || key == "message", |d| {
                        d.child(
                            div()
                                .text_size(px(14.))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .child(label),
                        )
                    })
                    .child(input)
                    .into_any_element()
            }
        }
    }
}
impl Render for Desktop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.outgoing.is_some() {
            return self.outgoing_view(cx);
        }
        let editing = self.screen.desk["kind"] == "editor";
        let compact = self
            .compact
            .unwrap_or(editing || window.viewport_size().width < px(1060.));
        let mut page = div()
            .id(SharedString::from(format!(
                "page-{}",
                self.screen.scroll_key.as_ref().unwrap_or(&self.screen.id)
            )))
            .flex_1()
            .min_h_0()
            .when(!editing, |page| page.overflow_y_scroll().p(px(24.)))
            .when(editing, |page| page.overflow_hidden().flex().flex_col());
        let available = f32::from(window.viewport_size().width)
            - layout::sidebar_width(compact)
            - if editing { 0. } else { 48. };
        let height = f32::from(window.viewport_size().height)
            - if editing { 54. } else { 112. }
            - if self.status.is_empty() { 0. } else { 50. };
        let body = match self.screen.desk["kind"].as_str() {
            Some("accounts") => self.accounts_view(available, height, cx),
            Some("help") => self.help_view(available, height, cx),
            Some("tools") => self.tools_view(available, height, cx),
            Some("privacy") => self.privacy_view(available, height, cx),
            Some("dispatch") => self.dispatch_view(available, height, cx),
            Some("brief") => self.brief_view(available, height, cx),
            Some("conference") => self.conference_view(available, height, cx),
            Some("library" | "skills" | "organizations") => {
                self.directory_view(available, height, cx)
            }
            Some("trash") => self.trash_view(available, height, cx),
            Some("shelf") => self.shelf_view(available, cx),
            Some("revision-center" | "review-record") => self.revisions_view(available, height, cx),
            Some("editor") => self.editor_view(available, height, cx),
            Some("proof") => self.proof_view(available, height, cx),
            Some("compare") => self.compare_view(available, height, cx),
            _ => self.page_contents(available, cx),
        };
        page = page.track_scroll(&self.scroll).child(body);
        div()
            .size_full()
            .track_focus(&self.root_focus)
            .when(
                matches!(
                    self.screen.desk["kind"].as_str(),
                    Some("library" | "skills" | "organizations" | "trash")
                ),
                |d| {
                    d.key_context("Directory")
                        .on_action(cx.listener(|this, _: &crate::FindEntry, w, cx| {
                            this.focus_directory(w, cx)
                        }))
                        .when(
                            self.fields.contains_key("rule")
                                || self.screen.desk["kind"] == "organizations",
                            |d| {
                                d.on_action(cx.listener(|this, _: &crate::SaveEntry, w, cx| {
                                    this.save_entry(w, cx)
                                }))
                            },
                        )
                },
            )
            .when(self.screen.desk["kind"] == "conference", |d| {
                d.key_context("Conference").on_action(
                    cx.listener(|this, _: &crate::SaveMeeting, w, cx| this.save_meeting(w, cx)),
                )
            })
            .when(self.screen.desk["kind"] == "editor", |d| {
                d.key_context("Manuscript")
                    .capture_action(cx.listener(
                        |this, _: &gpui_kit::component::input::Undo, w, cx| {
                            this.undo_in_body(false, w, cx)
                        },
                    ))
                    .capture_action(cx.listener(
                        |this, _: &gpui_kit::component::input::Redo, w, cx| {
                            this.undo_in_body(true, w, cx)
                        },
                    ))
                    .on_action(cx.listener(|this, _: &crate::ToggleBold, w, cx| {
                        this.apply_font("bold", w, cx)
                    }))
                    .on_action(cx.listener(|this, _: &crate::ToggleItalic, w, cx| {
                        this.apply_font("italic", w, cx)
                    }))
                    .on_action(cx.listener(|this, _: &crate::ToggleUnderline, w, cx| {
                        this.apply_font("underline", w, cx)
                    }))
                    .on_action(
                        cx.listener(|this, _: &crate::FindManuscript, w, cx| this.open_find(w, cx)),
                    )
                    .on_action(cx.listener(|this, _: &crate::NewAnnotation, w, cx| {
                        this.open_comments(w, cx)
                    }))
                    .on_action(
                        cx.listener(|this, _: &crate::SaveVersion, w, cx| this.save_version(w, cx)),
                    )
            })
            .flex()
            .bg(rgb(palette(cx).canvas))
            .text_color(rgb(palette(cx).ink))
            .text_size(px(15.))
            .on_action(cx.listener(|this, _: &crate::Quit, w, cx| {
                if this.leave(None, w, cx) {
                    cx.quit();
                }
            }))
            .on_action(cx.listener(|this, _: &crate::ShowHome, w, cx| this.navigate("home", w, cx)))
            .on_action(
                cx.listener(|this, _: &crate::OpenSettings, w, cx| {
                    this.navigate("settings", w, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &crate::NewDocument, w, cx| this.navigate("new", w, cx)),
            )
            .on_action(
                cx.listener(|this, _: &crate::WriteBrief, w, cx| {
                    this.navigate("assignment", w, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &crate::OpenLibrary, w, cx| {
                    this.navigate("knowledge", w, cx)
                }),
            )
            .when(
                matches!(self.backend, crate::runtime::Backend::Native(..)),
                |d| {
                    d.on_action(cx.listener(|this, _: &crate::OpenTrash, w, cx| {
                        this.navigate("trash", w, cx)
                    }))
                },
            )
            .on_action(cx.listener(|this, _: &crate::SystemAppearance, w, cx| {
                this.set_appearance("system", w, cx)
            }))
            .on_action(cx.listener(|this, _: &crate::LightAppearance, w, cx| {
                this.set_appearance("light", w, cx)
            }))
            .on_action(cx.listener(|this, _: &crate::DarkAppearance, w, cx| {
                this.set_appearance("dark", w, cx)
            }))
            .on_action(cx.listener(move |this, _: &crate::ToggleSidebar, _, cx| {
                this.compact = Some(!compact);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &crate::FocusSearch, w, cx| {
                if this.screen.desk["kind"] == "editor" {
                    this.open_find(w, cx);
                } else if matches!(this.screen.desk["kind"].as_str(), Some("library" | "trash"))
                    && let Some(input) = this.fields.get("query")
                {
                    input.focus(w, cx);
                } else {
                    this.search.update(cx, |s, cx| s.focus(w, cx))
                }
            }))
            .child(self.sidebar_view(compact, f32::from(window.viewport_size().height), cx))
            .child(
                div()
                    .h_full()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(self.toolbar(compact, available, cx))
                    .child(
                        div()
                            .relative()
                            .min_h_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .child(page)
                            .vertical_scrollbar(&self.scroll),
                    )
                    .when(
                        !self.status.is_empty()
                            || self.playback.is_some()
                            || self.pending_recording.is_some(),
                        |d| d.child(self.status_view(cx)),
                    ),
            )
    }
}
