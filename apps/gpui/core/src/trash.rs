//! One trash view. The view contains labels and one-time selection keys only.
//! A selection is resolved against the deletion timestamps that produced it.
use super::*;
use rusqlite::{Transaction, TransactionBehavior};
use std::collections::HashSet;

#[cfg(test)]
mod tests;

const ENTRIES: &str = "
WITH entries(kind,entry,title,detail,removed) AS (
    SELECT 'draft',t.id,t.title,t.doc_type,t.deleted_at
    FROM tasks t WHERE t.deleted_at IS NOT NULL
    UNION ALL
    SELECT 'meeting',m.id,m.title,'会议整理',b.deleted_at
    FROM native_meeting_trash b JOIN native_meetings m ON m.id=b.meeting
    UNION ALL
    SELECT b.kind,n.id,n.title,n.path,b.deleted_at
    FROM native_directory_trash b JOIN native_sources n ON n.id=b.entry WHERE b.kind='source'
    UNION ALL
    SELECT b.kind,o.id,o.full_name,o.region,b.deleted_at
    FROM native_directory_trash b JOIN organizations o ON o.id=b.entry
    WHERE b.kind='org' AND o.id!='rust-personal'
    UNION ALL
    SELECT b.kind,r.id,r.label,'技能中心',b.deleted_at
    FROM native_directory_trash b JOIN native_rules r ON r.id=b.entry WHERE b.kind='rule'
)";

fn org_in_use(db: &Connection, id: &str) -> Result<bool> {
    Ok(db
        .prepare_cached(
            "SELECT 1 FROM tasks WHERE organization_id=?1
         UNION ALL SELECT 1 FROM assignment_sessions WHERE organization_id=?1
         UNION ALL SELECT 1 FROM reviewer_profiles WHERE organization_id=?1 LIMIT 1",
        )?
        .exists([id])?)
}

fn change_one(tx: &Transaction<'_>, kind: &str, id: &str, mark: &str, purge: bool) -> Result<()> {
    const STALE: &str = "回收站已变更，请重新打开后再操作。本次未更改任何条目。";
    let changed = match kind {
        "draft" if purge => return writing::purge_document(tx, id, mark),
        "draft" => tx.execute(
            "UPDATE tasks SET deleted_at=NULL WHERE id=? AND deleted_at=?",
            [id, mark],
        )?,
        "meeting" if purge => tx.execute(
            "DELETE FROM native_meetings WHERE id=?1 AND EXISTS
             (SELECT 1 FROM native_meeting_trash WHERE meeting=?1 AND deleted_at=?2)",
            [id, mark],
        )?,
        "meeting" => tx.execute(
            "DELETE FROM native_meeting_trash WHERE meeting=? AND deleted_at=?",
            [id, mark],
        )?,
        "org" | "source" | "rule" => {
            ensure!(id != "rust-personal", "不能删除内置单位");
            let n = tx.execute(
                "DELETE FROM native_directory_trash WHERE kind=? AND entry=? AND deleted_at=?",
                [kind, id, mark],
            )?;
            ensure!(n == 1, STALE);
            match (kind, purge) {
                ("org", true) => {
                    ensure!(
                        !org_in_use(tx, id)?,
                        "所选单位仍被文稿、交办或审稿档案引用。本次未删除任何条目。"
                    );
                    tx.execute("DELETE FROM organizations WHERE id=?", [id])?
                }
                ("source", true) => {
                    tx.execute("DELETE FROM native_index WHERE doc=?", [id])?;
                    tx.execute("DELETE FROM native_sources WHERE id=?", [id])?
                }
                ("rule", true) => tx.execute("DELETE FROM native_rules WHERE id=?", [id])?,
                _ => n,
            }
        }
        _ => bail!("无法识别回收站内容"),
    };
    ensure!(changed == 1, STALE);
    Ok(())
}

impl Service {
    pub(super) fn trash_count(&self) -> Result<usize> {
        Ok(self
            .db
            .prepare_cached(&format!("{ENTRIES} SELECT count(*) FROM entries"))?
            .query_row([], |r| r.get(0))?)
    }
    pub(super) fn trash(&mut self, query: &str) -> Result<Value> {
        let mut s = Screen::new("trash", "回收站");
        s.field("query", "搜索回收站", query, "field");
        let mut entries = json!({});
        let mut rows = Vec::new();
        for [kind, id, title, detail, mark, date] in self.rows(
            &format!(
                "{ENTRIES} SELECT kind,entry,title,detail,removed,strftime('%Y-%m-%d %H:%M',removed,'localtime')
                 FROM entries ORDER BY julianday(removed) DESC,kind,entry"
            ),
            [],
        )? {
            let token = uid();
            let locked = kind == "org" && org_in_use(&self.db, &id)?;
            entries[&token] = json!({"kind":kind,"id":id,"mark":mark,"locked":locked});
            rows.push(json!({"token":token,"kind":kind,"title":title,"detail":detail,"date":date,"locked":locked}));
        }
        s.state = entries;
        s.desk = json!({"kind":"trash","rows":rows,
            "restore":s.bind("restore-trash"),"purge":s.bind("purge-trash")});
        Ok(self.show(s))
    }

    pub(super) fn change_trash(&mut self, act: &str, v: &Value) -> Result<Value> {
        let purge = act == "purge-trash";
        ensure!(
            self.active.page == "trash" && matches!(act, "restore-trash" | "purge-trash"),
            "请在回收站操作"
        );
        ensure!(
            self.active
                .actions
                .get(get(v, "confirmation"))
                .is_some_and(|a| a == act),
            "请在回收站确认所选操作"
        );
        let chosen = v["selection"].as_array().context("请选择要处理的条目")?;
        ensure!(!chosen.is_empty(), "请先选择条目");
        let mut seen = HashSet::new();
        let mut items = Vec::with_capacity(chosen.len());
        for token in chosen {
            let key = token.as_str().context("回收站选择无效")?;
            ensure!(seen.insert(key), "请勿重复选择同一条目");
            let row = self
                .active
                .state
                .get(key)
                .context("回收站页面已更新，请重新选择")?;
            ensure!(
                !purge || row["locked"] != true,
                "请先取消选择仍有关联的单位。本次未删除任何条目。"
            );
            items.push((get(row, "kind"), get(row, "id"), get(row, "mark")));
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        for (kind, id, mark) in items {
            change_one(&tx, kind, id, mark, purge)?;
        }
        tx.commit()?;
        let mut out = self.trash(get(v, "query"))?;
        let verb = if purge { "彻底删除" } else { "恢复" };
        out["message"] = json!(format!("已{verb} {} 项。", chosen.len()));
        Ok(out)
    }

    pub(super) fn trash_entry(&mut self, target: &str, v: &Value) -> Result<Value> {
        let (kind, id) = target.split_once('/').context("条目不存在")?;
        let table = match kind {
            "org" => "organizations",
            "rule" => "native_rules",
            "source" => "native_sources",
            _ => bail!("不能删除此条目"),
        };
        ensure!(!id.is_empty() && id != "rust-personal", "不能删除此条目");
        ensure!(
            self.active.actions.get(get(v, "_entryConfirmation"))
                == Some(&format!("trash-entry:{target}")),
            "请确认本次删除"
        );
        let changed = self.db.execute(
            &format!(
                "INSERT INTO native_directory_trash(kind,entry,deleted_at)
                 SELECT ?1,id,?3 FROM {table} WHERE id=?2
                 ON CONFLICT(kind,entry) DO NOTHING"
            ),
            params![kind, id, now()],
        )?;
        ensure!(changed == 1, "条目已更新，请重新打开页面");
        let mut out = match kind {
            "source" => {
                let state = &self.active.state;
                let query = get(state, "query").to_owned();
                self.library_listing(
                    &query,
                    state["start"].as_u64().unwrap_or_default() as usize,
                    state["alphabetical"] == true,
                )?
            }
            "org" => self.organizations("", "", false)?,
            _ => self.skills("custom", "", "", false)?,
        };
        out["message"] = json!(if kind == "source" {
            "索引已移入左侧回收站，暂停检索和扫描更新。原文件已保留。"
        } else {
            "已移入左侧回收站，可随时恢复。"
        });
        Ok(out)
    }
}
