//! In-process service for the GPUI client. All SQLite writes run on one worker.
use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
mod accounts;
mod cli;
mod cli_turn;
mod cloud_speech;
mod disclosure;
pub use disclosure::{Decisions, Outgoing, ReviewItem};
mod catalog;
mod desk;
mod directory;
mod documents;
mod harness;
mod library;
mod meetings;
mod model;
mod official;
mod rename;
mod resources;
mod revisions;
pub mod rich;
mod skill_package;
mod speech;
mod store;
mod template;
#[cfg(test)]
mod tests;
mod trace;
mod trash;
mod wps;
mod writing;
include!(concat!(env!("OUT_DIR"), "/SKILLS"));

fn now() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap()
}
fn uid() -> String {
    uuid::Uuid::new_v4().to_string()
}
fn get<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}
fn required<'a>(v: &'a Value, key: &str, label: &str) -> Result<&'a str> {
    let x = get(v, key).trim();
    ensure!(!x.is_empty(), "请填写{label}");
    Ok(x)
}
fn cut(x: &str, n: usize) -> String {
    x.chars().take(n).collect()
}

#[derive(Default)]
struct Screen {
    id: String,
    page: String,
    title: String,
    blocks: Vec<Value>,
    desk: Value,
    actions: HashMap<String, String>,
    draft: Option<(String, String)>,
    state: Value,
}
impl Screen {
    fn new(page: &str, title: &str) -> Self {
        Self {
            id: uid(),
            page: page.into(),
            title: title.into(),
            ..Default::default()
        }
    }
    fn block(&mut self, kind: &str, label: &str) {
        self.blocks.push(json!({"kind":kind,"label":label}));
    }
    fn panel(&mut self, label: &str) {
        self.block("panel", label)
    }
    fn group(&mut self, label: &str, row: &str, style: &str) {
        self.blocks
            .push(json!({"kind":"panel","label":label,"row":row,"presentation":style}));
    }
    fn text(&mut self, label: &str) {
        if !label.is_empty() {
            self.block("text", label)
        }
    }
    fn field(&mut self, key: &str, label: &str, value: &str, kind: &str) {
        self.blocks
            .push(json!({"kind":kind,"key":key,"value":value,"label":label}));
    }
    fn choice(&mut self, key: &str, label: &str, items: Vec<[String; 2]>, value: &str) {
        let choices = items
            .into_iter()
            .map(|[v, l]| json!({"value":v,"label":l}))
            .collect::<Vec<_>>();
        let value = if choices.iter().any(|c| c["value"] == value) {
            value
        } else {
            choices
                .first()
                .and_then(|v| v["value"].as_str())
                .unwrap_or("")
        };
        self.blocks
            .push(json!({"kind":"choice","key":key,"value":value,"label":label,"choices":choices}));
    }
    fn bind(&mut self, cmd: &str) -> String {
        let key = uid();
        self.actions.insert(key.clone(), cmd.to_owned());
        key
    }
    fn button(&mut self, label: &str, cmd: &str, style: &str, detail: &str, icon: &str) {
        let key = self.bind(cmd);
        self.blocks.push(json!({"kind":"action","label":label,"key":key,"primary":style=="primary"||cmd=="go:assignment","presentation":style,"detail":detail,"icon":icon}));
    }
    fn action(&mut self, label: &str, cmd: &str) {
        self.button(label, cmd, "", "", "")
    }
    fn primary(&mut self, label: &str, cmd: &str) {
        self.button(label, cmd, "primary", "", "")
    }
    fn item(&mut self, label: &str, cmd: &str, description: &str) {
        self.button(label, cmd, "list", description, "document")
    }
}
type Approval = Box<dyn Fn(String, std::sync::mpsc::Sender<bool>) + Send>;
struct ProfileLock(fs::File);
impl Drop for ProfileLock {
    fn drop(&mut self) {
        // Closing our descriptor alone can leave the lock held by a duplicate
        // during a concurrent fork/exec. Release it after SQLite has closed.
        let _ = self.0.unlock();
    }
}

pub struct Service {
    gate: Option<disclosure::Gate>,
    approval: Option<Approval>,
    db: Connection,
    // Rust drops fields in declaration order. Keep this after db.
    _lock: ProfileLock,
    profile: PathBuf,
    resources: PathBuf,
    active: Screen,
    cancel: Arc<AtomicBool>,
    progress: Box<dyn Fn(&str) + Send>,
}
impl Service {
    pub fn open(
        profile: &Path,
        resources: &Path,
        cancel: Arc<AtomicBool>,
        progress: impl Fn(&str) + Send + 'static,
    ) -> Result<Self> {
        let (db, lock) = store::open(profile)?;
        Ok(Self {
            db,
            _lock: ProfileLock(lock),
            profile: profile.into(),
            resources: resources.into(),
            active: Screen::default(),
            cancel,
            gate: None,
            approval: None,
            progress: Box::new(progress),
        })
    }
    fn check(&self) -> Result<()> {
        ensure!(
            !self.cancel.load(Ordering::Relaxed),
            "已停止，已保存的内容保留在本机"
        );
        Ok(())
    }
    fn show(&mut self, s: Screen) -> Value {
        let result = json!({"screen":{"desk":s.desk,"trashCount":self.trash_count().ok(),"page":s.page,"title":s.title,"id":s.id,"blocks":s.blocks,"draftId":s.draft.as_ref().map(|d|&d.0)}});
        self.active = s;
        result
    }
    pub fn handle(&mut self, input: Value) -> Result<Value> {
        if let Some(page) = input["page"].as_str() {
            return self.open_page(page, get(&input, "search"));
        }
        ensure!(
            !self.active.id.is_empty() && get(&input, "screen") == self.active.id,
            "页面已更新，请重新操作"
        );
        let v = &input["values"];
        if let Some(audio) = input["audio"].as_str() {
            ensure!(
                matches!(
                    self.active.page.as_str(),
                    "assignment" | "meetings" | "home"
                ),
                "请打开交办或会议页面"
            );
            return self.transcribe(audio, v);
        }
        let cmd = self
            .active
            .actions
            .get(get(&input, "action"))
            .context("此操作已失效")?
            .clone();
        let (act, id) = cmd.split_once(':').unwrap_or((&cmd, ""));
        let files: Vec<PathBuf> = input["selectedFiles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(PathBuf::from)
            .collect();
        match act {
            "go" => self.open_page(id, ""),
            "rename-draft" => self.rename_draft(id, v),
            "blank-draft" | "shelf" | "star" | "review-text" | "import-draft" | "quick-back"
            | "quick-save" | "read-draft" => self.desk_action(act, id, v, &files),
            "search" => self.knowledge(get(v, "query")),
            "forget-library" | "source" | "library-page" | "preview-part" | "quote-source" => {
                self.catalog_action(act, id)
            }
            "index" | "scan" | "attach" | "read-file" | "scan-folder" => {
                self.library_action(act, v, &files)
            }
            "preset" | "activate-cli" | "save-model" | "models" | "model" | "send"
            | "use-model" | "remove-model" | "privacy" | "redact" | "back-prompt"
            | "test-model" => self.model_action(act, id, v),
            "trash-meeting" | "meeting" | "save-meeting" | "minutes" | "audio-files"
            | "import-minutes" => self.meeting_action(act, id, v, &files),
            "import-skills" | "export-skill" | "confirm-import" | "cancel-import" => {
                self.skill_package_action(act, id, v, &files)
            }
            "trash-entry" => self.trash_entry(id, v),
            "restore-trash" | "purge-trash" => self.change_trash(act, v),
            "save-org" | "org" | "add-org" | "use-org" | "rule" | "skill" | "save-rule"
            | "new-rule" | "change-note" | "skill-list" | "rule-from" | "use-skill" => {
                self.directory_action(act, id, v)
            }
            "backup" | "open-licenses" | "asr-download" | "asr-check" | "asr-clear" => {
                self.resources_action(act, id, &files)
            }
            "revision-center" | "revision-compare" | "revision-decide" | "revision-apply"
            | "revision-history" | "review-lock" | "review-record" | "review-outcome"
            | "review-export" | "review-fork" | "review-open-wps" => {
                self.revision_action(act, id, v, &files)
            }
            _ => self.write_action(act, id, v, &files),
        }
    }
    fn open_page(&mut self, page: &str, query: &str) -> Result<Value> {
        match page {
            "home" | "workspace" | "review" => self.tasks(page, ""),
            "trash" => self.trash(query),
            "assignment" => self.assignment(),
            "meetings" => self.meeting(""),
            "new" => self.form(json!({})),
            "knowledge" => self.knowledge(query),
            "settings" => self.models(""),
            "privacy" => self.privacy(),
            "organization" => self.organizations("", "", false),
            "learning" => self.skills("builtins", "", "", false),
            "capabilities" | "help" => self.resources_page(page),
            _ => bail!("未识别的栏目"),
        }
    }
}
