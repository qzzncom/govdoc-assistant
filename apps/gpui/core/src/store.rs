use super::*;
use rusqlite::{OpenFlags, backup::Backup};
include!(concat!(env!("OUT_DIR"), "/MIGRATIONS"));

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS native_settings(k TEXT PRIMARY KEY,v TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS native_changes(draft TEXT PRIMARY KEY,reason TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS native_recovery(task TEXT PRIMARY KEY,base TEXT NOT NULL,body TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS native_rules(id TEXT PRIMARY KEY,label TEXT NOT NULL,body TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS native_sources(id TEXT PRIMARY KEY,path TEXT UNIQUE NOT NULL,title TEXT NOT NULL,hash TEXT NOT NULL);
CREATE VIRTUAL TABLE IF NOT EXISTS native_index USING fts5(doc UNINDEXED,pos UNINDEXED,title UNINDEXED,body UNINDEXED,terms);
CREATE TABLE IF NOT EXISTS native_meetings(id TEXT PRIMARY KEY,title TEXT NOT NULL,body TEXT NOT NULL,updated TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS native_meeting_details(meeting TEXT PRIMARY KEY REFERENCES native_meetings(id) ON DELETE CASCADE,info TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS native_meeting_trash(meeting TEXT PRIMARY KEY NOT NULL REFERENCES native_meetings(id) ON DELETE CASCADE,deleted_at TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS native_deleted_tasks ON tasks(deleted_at) WHERE deleted_at IS NOT NULL;
CREATE TABLE IF NOT EXISTS native_directory_trash(kind TEXT NOT NULL,entry TEXT NOT NULL,deleted_at TEXT NOT NULL,PRIMARY KEY(kind,entry));
CREATE TABLE IF NOT EXISTS native_comments(id TEXT PRIMARY KEY,version TEXT NOT NULL,excerpt TEXT NOT NULL,comment TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS native_comments_version ON native_comments(version);
CREATE TABLE IF NOT EXISTS native_audit(id INTEGER PRIMARY KEY,created TEXT,model TEXT,action TEXT,status TEXT);
"#;

fn initialize(db: &mut Connection) -> Result<()> {
    db.busy_timeout(std::time::Duration::from_secs(5))?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA temp_store=MEMORY;")?;
    let tx = db.transaction()?;
    tx.execute_batch("CREATE TABLE IF NOT EXISTS schema_migrations(version TEXT PRIMARY KEY, applied_at TEXT NOT NULL)")?;
    for (name, sql) in MIGRATIONS {
        if !tx
            .prepare("SELECT 1 FROM schema_migrations WHERE version=?")?
            .exists([name])?
        {
            tx.execute_batch(sql)
                .with_context(|| format!("数据库升级失败 {name}"))?;
            tx.execute(
                "INSERT INTO schema_migrations VALUES(?,?)",
                params![name, now()],
            )?;
        }
    }
    tx.execute_batch(SCHEMA)?;
    tx.execute_batch(revisions::SCHEMA)?;
    tx.execute_batch(rich::SCHEMA)?;
    tx.commit()?;
    Ok(())
}

pub(super) fn open(profile: &Path) -> Result<(Connection, fs::File)> {
    let dir = profile.join("data");
    fs::create_dir_all(&dir)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("rust.lock"))?;
    lock.try_lock()
        .context("该用户目录已有一个 Rust 窗口正在运行")?;
    let dest = dir.join("rust.sqlite");
    if !dest.exists() {
        let tmp = tempfile::NamedTempFile::new_in(&dir)?;
        let mut db = Connection::open(tmp.path())?;
        let old = dir.join("qzzn.sqlite");
        if old.try_exists()? {
            let src = Connection::open_with_flags(&old, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            let backup = Backup::new(&src, &mut db)?;
            backup.run_to_completion(512, std::time::Duration::from_millis(5), None)?;
        }
        initialize(&mut db)?;
        let check: String = db.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        ensure!(check == "ok", "数据库快照未通过完整性检查");
        db.close().map_err(|(_, e)| e)?;
        tmp.persist_noclobber(&dest)?;
    }
    let mut db = Connection::open(&dest)?;
    initialize(&mut db)?;
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;")?;
    Ok((db, lock))
}

impl Service {
    pub(super) fn setting(&self, k: &str) -> Result<String> {
        Ok(self
            .db
            .query_row("SELECT v FROM native_settings WHERE k=?", [k], |r| r.get(0))
            .optional()?
            .unwrap_or_default())
    }
    pub(super) fn set(&self, k: &str, v: &str) -> Result<()> {
        self.db
            .execute("INSERT OR REPLACE INTO native_settings VALUES(?,?)", [k, v])?;
        Ok(())
    }
    pub(super) fn rows<const N: usize>(
        &self,
        sql: &str,
        args: impl rusqlite::Params,
    ) -> Result<Vec<[String; N]>> {
        let mut stmt = self.db.prepare(sql)?;
        let it = stmt.query_map(args, |r| {
            let mut fields = std::array::from_fn(|_| String::new());
            for (i, v) in fields.iter_mut().enumerate() {
                *v = r.get::<_, Option<String>>(i)?.unwrap_or_default();
            }
            Ok(fields)
        })?;
        Ok(it.collect::<rusqlite::Result<_>>()?)
    }
    pub(super) fn task(&self, id: &str) -> Result<Value> {
        let raw: String =
            self.db
                .query_row("SELECT task_brief_json FROM tasks WHERE id=?", [id], |r| {
                    r.get(0)
                })?;
        Ok(serde_json::from_str(&raw)?)
    }
    pub(super) fn save_version(
        &mut self,
        task: &str,
        body: &str,
        reason: &str,
        model: &str,
    ) -> Result<()> {
        self.save_version_with_format(task, body, reason, model, None, None, None)
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn save_version_with_format(
        &mut self,
        task: &str,
        body: &str,
        reason: &str,
        model: &str,
        format: Option<&str>,
        styles: Option<&Value>,
        official: Option<&Value>,
    ) -> Result<()> {
        ensure!(!body.trim().is_empty(), "正文不能为空");
        let meta = self.task(task)?;
        let data = if let Some(styles) = styles {
            rich::checked(styles, body)?
        } else {
            let [_, old, base, _] = self.latest(task)?;
            rich::remap(&self.rich_at(&base)?, &old, body)
        };
        let tx = self.db.transaction()?;
        revisions::freeze_version_context(&tx, task)?;
        let prev=tx.query_row("SELECT id,version_no FROM draft_versions WHERE task_id=? ORDER BY version_no DESC LIMIT 1",[task],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?))).optional()?;
        let id = uid();
        let origin = if model.is_empty() { "user" } else { "ai" };
        tx.execute("INSERT INTO draft_versions(id,task_id,version_no,origin,parent_version_id,outline_json,content,evidence_pack_json,model_ref,created_at) VALUES(?,?,?,?,?,?,?,?,?,?)",params![id,task,prev.as_ref().map_or(1,|p|p.1+1),origin,prev.map(|p|p.0),json!([get(&meta,"outline")]).to_string(),body,trace::pack(&meta).to_string(),model,now()])?;
        rich::save(&tx, &id, &data)?;
        tx.execute("INSERT INTO native_changes VALUES(?,?)", [&id, reason])?;
        tx.execute("DELETE FROM native_recovery WHERE task=?", [task])?;
        if let Some(official) = official {
            tx.execute(
                "INSERT OR REPLACE INTO native_settings VALUES(?,?)",
                params![format!("official/{task}"), official.to_string()],
            )?;
        }
        if let Some(format) = format {
            tx.execute(
                "INSERT OR REPLACE INTO native_settings VALUES(?,?)",
                params![format!("format/{task}"), format],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn checkpoint(&self, input: &Value) -> Result<()> {
        if get(input, "screen") != self.active.id {
            return Ok(());
        }
        if let Some((task, base)) = &self.active.draft {
            let text = input["checkpoint"].as_str().context("草稿格式错误")?;
            let tx = self.db.unchecked_transaction()?;
            rich::checkpoint(&tx, task, base, text, input)?;
            tx.commit()?;
        }
        Ok(())
    }
}
