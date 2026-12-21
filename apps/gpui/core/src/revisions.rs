use super::*;
use rusqlite::TransactionBehavior;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod records;
#[cfg(test)]
mod tests;

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS native_revision_batches(
    id TEXT PRIMARY KEY, task TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    base TEXT NOT NULL REFERENCES draft_versions(id) ON DELETE CASCADE,
    proposed TEXT NOT NULL REFERENCES draft_versions(id) ON DELETE CASCADE,
    changes TEXT NOT NULL, decisions TEXT NOT NULL DEFAULT '{}',
    output TEXT REFERENCES draft_versions(id) ON DELETE SET NULL, created TEXT NOT NULL,
    UNIQUE(base,proposed)
);
CREATE INDEX IF NOT EXISTS native_revision_task ON native_revision_batches(task);
CREATE TABLE IF NOT EXISTS native_version_context(
    version TEXT PRIMARY KEY REFERENCES draft_versions(id) ON DELETE CASCADE,
    title TEXT NOT NULL, metadata TEXT NOT NULL, format TEXT NOT NULL, official TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS native_review_records(
    id TEXT PRIMARY KEY, task TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    version TEXT NOT NULL UNIQUE REFERENCES draft_versions(id) ON DELETE CASCADE,
    title TEXT NOT NULL, body TEXT NOT NULL, format TEXT NOT NULL, metadata TEXT NOT NULL,
    official TEXT NOT NULL, rich TEXT NOT NULL, estimated_layout INTEGER NOT NULL DEFAULT 0,
    notes TEXT NOT NULL, locked_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS native_review_record_task ON native_review_records(task);
CREATE TABLE IF NOT EXISTS native_review_outcomes(
    id INTEGER PRIMARY KEY, review TEXT NOT NULL REFERENCES native_review_records(id) ON DELETE CASCADE,
    outcome TEXT NOT NULL CHECK(outcome IN ('passed','changes','returned')),
    note TEXT NOT NULL, created TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS native_review_outcome_review ON native_review_outcomes(review);
";

#[derive(Serialize, Deserialize)]
struct Change {
    old: String,
    new: String,
    old_line: usize,
    new_line: usize,
    #[serde(default)]
    join_crlf: Option<[bool; 2]>,
    #[serde(default)]
    inline: [Vec<[usize; 2]>; 2],
}

impl Change {
    fn differs(&self) -> bool {
        self.old != self.new
    }

    fn kind(&self) -> &str {
        if self.old.is_empty() {
            "insert"
        } else if self.new.is_empty() {
            "delete"
        } else if self.old.trim_end_matches(['\r', '\n']) == self.new.trim_end_matches(['\r', '\n'])
        {
            "ending"
        } else {
            "replace"
        }
    }

    fn append(&self, output: &mut String, proposed: bool) {
        let part = if proposed { &self.new } else { &self.old };
        if part.is_empty() {
            return;
        }
        // Independent decisions can keep a former last paragraph and accept
        // text added after it. Use the next paragraph's separator at that join.
        if !output.is_empty() && !output.ends_with('\n') {
            let crlf = self
                .join_crlf
                .is_some_and(|values| values[usize::from(proposed)]);
            output.push_str(if crlf { "\r\n" } else { "\n" });
        }
        output.push_str(part);
    }
}

struct Batch {
    task: String,
    base: String,
    proposed: String,
    changes: Vec<Change>,
    decisions: BTreeMap<usize, bool>,
    output: String,
}

pub(super) fn can_compare(base: &str, proposed: &str) -> bool {
    [base, proposed]
        .into_iter()
        .all(|body| body.len() <= 2 * 1024 * 1024 && body.lines().count() <= 12000)
}

struct Paragraph<'a> {
    text: &'a str,
    line: usize,
    table: bool,
    follows_crlf: bool,
}

fn paragraphs<'a>(body: &'a str, format: &Value) -> Vec<Paragraph<'a>> {
    let layout = serde_json::from_value::<rich::Rich>(format.clone()).unwrap_or_default();
    let mut tables = layout.tables.iter().peekable();
    let mut units = Vec::new();
    let (mut start, mut line) = (0, 1);
    while start < body.len() {
        while tables.peek().is_some_and(|t| t.start < start) {
            tables.next();
        }
        let table_end = tables
            .next_if(|range| range.start == start)
            .map(|range| range.end)
            .filter(|&end| end > start && body.is_char_boundary(end));
        let end = if let Some(end) = table_end {
            end + usize::from(body.as_bytes().get(end) == Some(&b'\n'))
        } else {
            body[start..]
                .find('\n')
                .map_or(body.len(), |i| start + i + 1)
        };
        let text = &body[start..end];
        units.push(Paragraph {
            text,
            line,
            table: table_end.is_some(),
            follows_crlf: body[..start].ends_with("\r\n"),
        });
        line += text.bytes().filter(|&b| b == b'\n').count();
        start = end;
    }
    units
}

fn inline_ranges(old: &str, new: &str, deadline: std::time::Instant) -> [Vec<[usize; 2]>; 2] {
    let [old, new] = [old, new].map(|text| text.trim_end_matches(['\r', '\n']));
    let mut ranges = [Vec::new(), Vec::new()];
    if std::time::Instant::now() >= deadline
        || [old, new]
            .iter()
            .any(|text| text.is_empty() || text.len() > 1024 || text.contains(['\n', '\t']))
    {
        return ranges;
    }
    let offsets = [old, new].map(|text| {
        text.char_indices()
            .map(|(i, _)| i)
            .chain([text.len()])
            .collect::<Vec<_>>()
    });
    let diff = similar::TextDiff::configure()
        .deadline(deadline)
        .diff_chars(old, new);
    // A complete rewrite already has clear paragraph-level coloring.
    if !diff
        .ops()
        .iter()
        .any(|op| matches!(op, similar::DiffOp::Equal { .. }))
    {
        return ranges;
    }
    for op in diff
        .ops()
        .iter()
        .filter(|op| !matches!(op, similar::DiffOp::Equal { .. }))
    {
        for (i, range) in [op.old_range(), op.new_range()].into_iter().enumerate() {
            if !range.is_empty() {
                ranges[i].push([offsets[i][range.start], offsets[i][range.end]]);
            }
        }
    }
    ranges
}

fn split_changes(
    base: &str,
    proposed: &str,
    base_rich: &Value,
    proposed_rich: &Value,
) -> Result<Vec<Change>> {
    ensure!(
        can_compare(base, proposed),
        "两版正文均须在 2 MiB、12000 行以内才能逐条比较"
    );
    let units = [
        paragraphs(base, base_rich),
        paragraphs(proposed, proposed_rich),
    ];
    let texts = units
        .each_ref()
        .map(|side| side.iter().map(|p| p.text).collect::<Vec<_>>());
    let diff = similar::TextDiff::configure()
        .timeout(std::time::Duration::from_millis(350))
        .diff_slices(&texts[0], &texts[1]);
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(120);
    let mut changes = Vec::new();
    for op in diff.ops() {
        let old = &units[0][op.old_range()];
        let new = &units[1][op.new_range()];
        if matches!(op, similar::DiffOp::Equal { .. }) {
            if let (Some(first_old), Some(first_new)) = (old.first(), new.first()) {
                let body: String = old.iter().map(|p| p.text).collect();
                changes.push(Change {
                    old: body.clone(),
                    new: body,
                    old_line: first_old.line,
                    new_line: first_new.line,
                    join_crlf: Some([first_old.follows_crlf, first_new.follows_crlf]),
                    inline: Default::default(),
                });
            }
            continue;
        }
        let (mut old, mut new) = (old.iter().peekable(), new.iter().peekable());
        while old.peek().is_some() || new.peek().is_some() {
            let distinct = old
                .peek()
                .zip(new.peek())
                .filter(|(a, b)| a.table != b.table);
            // Keep an inserted/deleted table separate from adjacent prose.
            let (take_old, take_new) = distinct.map_or((true, true), |(a, b)| (a.table, b.table));
            let before = take_old.then(|| old.next()).flatten();
            let after = take_new.then(|| new.next()).flatten();
            let [old_text, new_text] = [before, after].map(|p| p.map_or("", |p| p.text));
            let inline = if [before, after].iter().any(|p| p.is_some_and(|p| p.table)) {
                Default::default()
            } else {
                inline_ranges(old_text, new_text, deadline)
            };
            changes.push(Change {
                old: old_text.to_owned(),
                new: new_text.to_owned(),
                old_line: before.map_or(0, |p| p.line),
                new_line: after.map_or(0, |p| p.line),
                join_crlf: Some([before, after].map(|p| p.is_some_and(|p| p.follows_crlf))),
                inline,
            });
        }
    }
    Ok(changes)
}

pub(super) fn no_unsaved_body(
    db: &Connection,
    task: &str,
    version: &str,
    body: &str,
) -> Result<()> {
    ensure!(
        !db.prepare(
            "SELECT 1 FROM native_recovery r
             LEFT JOIN native_rich_recovery p ON p.task=r.task
             LEFT JOIN native_rich saved ON saved.version=r.base
             WHERE r.task=?1 AND r.base=?2 AND
                (r.body<>?3 OR (p.task IS NOT NULL AND p.data<>coalesce(saved.data,'null')))"
        )?
        .exists([task, version, body])?,
        "当前稿有未保存的临时修改，请先保存正文"
    );
    Ok(())
}

impl Service {
    pub(super) fn revision_action(
        &mut self,
        act: &str,
        id: &str,
        values: &Value,
        files: &[PathBuf],
    ) -> Result<Value> {
        match act {
            "revision-center" => {
                if let Some((task, version)) = &self.active.draft {
                    let [_, saved, latest, _] = self.latest(task)?;
                    ensure!(
                        task == id && *version == latest,
                        "文稿版本已更新，请重新打开"
                    );
                    if let Some(content) = values["content"].as_str() {
                        ensure!(content == saved, "请先保存当前正文，再打开送审与修订");
                    }
                    if let Some(style) = values.get("rich") {
                        ensure!(
                            rich::checked(style, &saved)? == self.rich_at(&latest)?,
                            "请先保存当前格式，再打开送审与修订"
                        );
                    }
                    let layout = self.draft_format(task)?;
                    ensure!(
                        layout.with_values(values)?.values() == layout.values()
                            && self.official_for(task, values)?
                                == self.official_for(task, &Value::Null)?,
                        "请先保存当前排版和公文要素，再打开送审与修订"
                    );
                }
                self.revision_center(id)
            }
            "revision-compare" => {
                let task = get(&self.active.state, "task").to_owned();
                self.revision_comparison(&task, id)
            }
            "revision-history" => self.revision_batch_view(id),
            "revision-decide" => self.decide_revision(id, values),
            "revision-apply" => self.apply_revision(id),
            "review-lock" => self.lock_review(id),
            "review-record" => self.review_record_view(id),
            "review-outcome" => self.save_review_outcome(id, values),
            "review-export" | "review-open-wps" => {
                self.export_review(id, files, act == "review-open-wps")
            }
            "review-fork" => {
                ensure!(
                    get(values, "reviewNote").trim().is_empty(),
                    "请先记录当前审稿意见，再另存修订副本"
                );
                self.fork_review(id)
            }
            _ => bail!("送审或修订操作已失效"),
        }
    }

    fn revision_center(&mut self, task: &str) -> Result<Value> {
        let [title, body, current, _] = self.latest(task)?;
        let mut screen = Screen::new("workspace", &title);
        let mut versions = Vec::new();
        for [id, version, date, origin, reason, locked] in self.rows::<6>(
            "SELECT d.id,cast(d.version_no AS TEXT),d.created_at,d.origin,
                    coalesce(c.reason,''),coalesce(r.id,'')
             FROM draft_versions d
             LEFT JOIN native_changes c ON c.draft=d.id
             LEFT JOIN native_review_records r ON r.version=d.id
             WHERE d.task_id=? ORDER BY d.version_no DESC",
            [task],
        )? {
            let mut row = json!({"version":version,"date":date,"ai":origin=="ai","reason":reason,
                "current":id==current});
            if !locked.is_empty() {
                row["record"] = json!(screen.bind(&format!("review-record:{locked}")));
            } else {
                row["lock"] = json!(screen.bind(&format!("review-lock:{id}")));
            }
            if id != current {
                row["compare"] = json!(screen.bind(&format!("revision-compare:{id}")));
            }
            versions.push(row);
        }
        let mut batches = Vec::new();
        for [id, base, proposed, output, date] in self.rows::<5>(
            "SELECT b.id,cast(v.version_no AS TEXT),cast(p.version_no AS TEXT),
                    cast(o.version_no AS TEXT),b.created
             FROM native_revision_batches b JOIN draft_versions v ON v.id=b.base
             JOIN draft_versions p ON p.id=b.proposed LEFT JOIN draft_versions o ON o.id=b.output
             WHERE b.task=? ORDER BY b.created DESC",
            [task],
        )? {
            batches.push(
                json!({"base":base,"proposed":proposed,"output":output,"date":date,
                "action":screen.bind(&format!("revision-history:{id}"))}),
            );
        }
        screen.state = json!({"task":task});
        screen.desk = json!({"kind":"revision-center","versions":versions,"batches":batches,
            "unsaved":no_unsaved_body(&self.db,task,&current,&body).is_err(),
            "back":screen.bind(&format!("edit:{task}"))});
        Ok(self.show(screen))
    }

    pub(super) fn revision_comparison(&mut self, task: &str, base: &str) -> Result<Value> {
        let [_, body, proposed, _] = self.latest(task)?;
        if base == proposed {
            return self.revision_center(task);
        }
        let base_body: String = self
            .db
            .query_row(
                "SELECT content FROM draft_versions WHERE id=? AND task_id=?",
                [base, task],
                |row| row.get(0),
            )
            .optional()?
            .context("所选历史版本不存在")?;
        let mut batch = self
            .db
            .query_row(
                "SELECT id FROM native_revision_batches WHERE base=? AND proposed=?",
                [base, &proposed],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        let refresh = if let Some(id) = &batch {
            self.db.prepare(
                "SELECT 1 FROM native_revision_batches WHERE id=? AND output IS NULL AND decisions='{}'
                 AND json_array_length(changes)>0 AND json_extract(changes,'$[0].join_crlf') IS NULL"
            )?.exists([id])?
        } else {
            true
        };
        if refresh {
            let changes = serde_json::to_string(&split_changes(
                &base_body,
                &body,
                &self.rich_at(base)?,
                &self.rich_at(&proposed)?,
            )?)?;
            if let Some(id) = batch {
                self.db.execute(
                    "UPDATE native_revision_batches SET changes=? WHERE id=? AND output IS NULL AND decisions='{}'",
                    params![changes,id],
                )?;
                return self.revision_batch_view(&id);
            }
            let id = uid();
            self.db.execute(
                "INSERT INTO native_revision_batches(id,task,base,proposed,changes,created)
                 VALUES(?,?,?,?,?,?)",
                params![id, task, base, proposed, changes, now()],
            )?;
            batch = Some(id);
        }
        self.revision_batch_view(&batch.context("无法创建版本对照")?)
    }

    fn batch(&self, id: &str) -> Result<Batch> {
        let [task, base, proposed, changes, decisions, output] = self.rows::<6>(
            "SELECT task,base,proposed,changes,decisions,output FROM native_revision_batches WHERE id=?",
            [id],
        )?.pop().context("版本对照不存在")?;
        Ok(Batch {
            task,
            base,
            proposed,
            output,
            changes: serde_json::from_str(&changes)?,
            decisions: serde_json::from_str(&decisions)?,
        })
    }

    fn revision_batch_view(&mut self, id: &str) -> Result<Value> {
        let batch = self.batch(id)?;
        let [title, current_body, current, _] = self.latest(&batch.task)?;
        let (base_no, proposed_no, output_no): (i64, i64, Option<i64>) = self.db.query_row(
            "SELECT v.version_no,p.version_no,o.version_no FROM native_revision_batches b
             JOIN draft_versions v ON v.id=b.base JOIN draft_versions p ON p.id=b.proposed
             LEFT JOIN draft_versions o ON o.id=b.output WHERE b.id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let editable = batch.proposed == current && batch.output.is_empty();
        let mut screen = Screen::new("workspace", &title);
        let mut rows = Vec::new();
        let mut count = 0;
        let mut changed_lines = 0;
        let inline_deadline = std::time::Instant::now() + std::time::Duration::from_millis(120);
        for (index, change) in batch.changes.iter().enumerate() {
            let changed = change.differs();
            let mut row = json!({"old":change.old,"new":change.new,
                "oldLine":change.old_line,"newLine":change.new_line,"changed":changed});
            if changed {
                count += 1;
                changed_lines += change.old.lines().count().max(change.new.lines().count());
                row["type"] = json!(change.kind());
                row["inline"] = if change.join_crlf.is_none() {
                    json!(inline_ranges(&change.old, &change.new, inline_deadline))
                } else {
                    json!(change.inline)
                };
                if let Some(accepted) = batch.decisions.get(&index) {
                    row["decision"] = json!(if *accepted { "accept" } else { "reject" });
                }
                if editable {
                    row["index"] = json!(index.to_string());
                }
            }
            rows.push(row);
        }
        let notes = self.rows::<2>(
            "SELECT excerpt,comment FROM native_comments WHERE version=? ORDER BY rowid",
            [&batch.base],
        )?;
        let proposed_notes = self.rows::<2>(
            "SELECT excerpt,comment FROM native_comments WHERE version=? ORDER BY rowid",
            [&batch.proposed],
        )?;
        screen.state = json!({"task":batch.task,"batch":id});
        screen.desk = json!({"kind":"compare","identity":id,"old":base_no.to_string(),"new":proposed_no.to_string(),
            "output":output_no,"stale":batch.proposed!=current && output_no.is_none(),
            "rows":rows,"changes":changed_lines,"changeGroups":count,"decided":batch.decisions.len(),"notes":notes,"proposedNotes":proposed_notes,
            "back":screen.bind(&format!("revision-center:{}",batch.task))});
        if editable && count != 0 {
            screen.desk["decide"] = json!(screen.bind(&format!("revision-decide:{id}")));
            screen.desk["apply"] = json!(screen.bind(&format!("revision-apply:{id}")));
            if batch
                .changes
                .iter()
                .any(|change| !change.old.trim().is_empty())
                && no_unsaved_body(&self.db, &batch.task, &current, &current_body).is_ok()
            {
                screen.button(
                    "以历史稿创建新版本",
                    &format!("revert:{}", batch.base),
                    "confirm",
                    "",
                    "",
                );
            }
        }
        let mut reply = self.show(screen);
        reply["screen"]["scrollKey"] = json!(id);
        Ok(reply)
    }

    fn decide_revision(&mut self, id: &str, values: &Value) -> Result<Value> {
        ensure!(get(&self.active.state, "batch") == id, "请重新打开版本对照");
        let mut batch = self.batch(id)?;
        let [_, _, current, _] = self.latest(&batch.task)?;
        ensure!(
            batch.output.is_empty() && current == batch.proposed,
            "对照稿已更新，请重新选择"
        );
        let index: usize = get(values, "index").parse().context("修订条目无效")?;
        ensure!(
            batch.changes.get(index).is_some_and(Change::differs),
            "修订条目无效"
        );
        match get(values, "decision") {
            "accept" => {
                batch.decisions.insert(index, true);
            }
            "reject" => {
                batch.decisions.insert(index, false);
            }
            "reset" => {
                batch.decisions.remove(&index);
            }
            _ => bail!("请接受或拒绝此项修订"),
        }
        ensure!(
            self.db.execute(
                "UPDATE native_revision_batches SET decisions=? WHERE id=? AND output IS NULL",
                params![serde_json::to_string(&batch.decisions)?, id],
            )? == 1,
            "对照稿已更新，请重新选择"
        );
        self.revision_batch_view(id)
    }

    fn apply_revision(&mut self, id: &str) -> Result<Value> {
        ensure!(get(&self.active.state, "batch") == id, "请重新打开版本对照");
        let batch = self.batch(id)?;
        let [_, proposed, current, _] = self.latest(&batch.task)?;
        ensure!(
            batch.output.is_empty() && current == batch.proposed,
            "对照稿已更新，请重新选择"
        );
        let mut body = String::new();
        let mut accepted = 0;
        let mut rejected = 0;
        for (i, change) in batch.changes.iter().enumerate() {
            let use_proposed = if change.differs() {
                let accept = *batch.decisions.get(&i).context("请逐项接受或拒绝修订")?;
                if accept {
                    accepted += 1;
                } else {
                    rejected += 1;
                }
                accept
            } else {
                true
            };
            change.append(&mut body, use_proposed);
        }
        ensure!(accepted + rejected != 0, "两版正文没有可处理的差异");
        let format = if accepted == 0 {
            self.rich_at(&batch.base)?
        } else {
            rich::remap(&self.rich_at(&batch.proposed)?, &proposed, &body)
        };
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let latest: String = tx.query_row(
            "SELECT d.id FROM draft_versions d JOIN tasks t ON t.id=d.task_id
             WHERE t.deleted_at IS NULL AND d.task_id=? ORDER BY d.version_no DESC LIMIT 1",
            [&batch.task],
            |r| r.get(0),
        )?;
        ensure!(latest == batch.proposed, "对照稿已更新，请重新选择");
        no_unsaved_body(&tx, &batch.task, &batch.proposed, &proposed)?;
        let output = if body == proposed {
            batch.proposed.clone()
        } else {
            let output = uid();
            freeze_version_context(&tx, &batch.task)?;
            ensure!(tx.execute(
                "INSERT INTO draft_versions(id,task_id,version_no,origin,parent_version_id,outline_json,content,evidence_pack_json,model_ref,created_at)
                 SELECT ?1,task_id,version_no+1,'user',id,outline_json,?2,evidence_pack_json,'',?3
                 FROM draft_versions WHERE id=?4",
                params![output,body,now(),batch.proposed],
            )?==1, "无法从选定版本保存修订");
            tx.execute(
                "INSERT INTO native_changes VALUES(?,?)",
                params![
                    output,
                    format!("处理修订：接受 {accepted} 项，拒绝 {rejected} 项")
                ],
            )?;
            rich::save(&tx, &output, &rich::checked(&format, &body)?)?;
            let mut note = tx.prepare(
                "SELECT DISTINCT excerpt,comment FROM native_comments WHERE version IN (?1,?2)",
            )?;
            for row in note.query_map([&batch.base, &batch.proposed], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })? {
                let (excerpt, comment) = row?;
                if excerpt.is_empty() || body.contains(&excerpt) {
                    tx.execute(
                        "INSERT INTO native_comments VALUES(?,?,?,?)",
                        params![uid(), output, excerpt, comment],
                    )?;
                }
            }
            output
        };
        ensure!(
            tx.execute(
                "UPDATE native_revision_batches SET output=? WHERE id=? AND output IS NULL",
                params![output, id],
            )? == 1,
            "此对照已经保存"
        );
        tx.commit()?;
        let mut reply = self.edit(&batch.task)?;
        reply["message"] = json!(format!(
            "已处理修订，接受 {accepted} 项，拒绝 {rejected} 项。"
        ));
        Ok(reply)
    }
}

pub(super) fn freeze_version_context(db: &Connection, task: &str) -> Result<()> {
    db.execute(
        "INSERT INTO native_version_context(version,title,metadata,format,official)
         SELECT d.id,t.title,t.task_brief_json,coalesce(f.v,'{}'),coalesce(o.v,'{}')
         FROM tasks t JOIN draft_versions d ON d.task_id=t.id
         LEFT JOIN native_settings f ON f.k='format/'||t.id
         LEFT JOIN native_settings o ON o.k='official/'||t.id
         WHERE t.id=? ORDER BY d.version_no DESC LIMIT 1
         ON CONFLICT(version) DO UPDATE SET title=excluded.title,metadata=excluded.metadata,
            format=excluded.format,official=excluded.official",
        [task],
    )?;
    Ok(())
}
