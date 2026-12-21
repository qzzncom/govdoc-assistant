use super::*;
use std::collections::BTreeSet;

/// Use overlapping pairs for unsegmented Chinese, keep Latin identifiers intact.
fn terms(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        if word.is_ascii() {
            out.push(word.to_ascii_lowercase());
            continue;
        }
        for (a, b) in word.chars().zip(word.chars().skip(1)) {
            out.push(format!("{a}{b}"));
        }
    }
    out
}
fn collect(p: &Path, files: &mut Vec<PathBuf>, level: usize) -> Result<()> {
    ensure!(
        level <= 32 && files.len() < 20000,
        "目录过大，请选择更小的范围"
    );
    if p.is_symlink()
        || p.file_name()
            .is_some_and(|s| s.to_string_lossy().starts_with(['.', '~']))
    {
        return Ok(());
    }
    if p.is_dir() {
        for e in fs::read_dir(p)? {
            collect(&e?.path(), files, level + 1)?;
        }
    } else if documents::supported(p) {
        files.push(p.into())
    }
    Ok(())
}
impl Service {
    pub(super) fn index_file(&mut self, path: &Path) -> Result<bool> {
        let path = path.canonicalize()?;
        let source = path.to_str().context("路径编码不受支持")?;
        ensure!(
            path.metadata()?.len() <= 64 * 1024 * 1024,
            "文件超过 64 MiB"
        );
        // A rescan must not re-import or silently replace a trashed copy.
        if self.db.prepare("SELECT 1 FROM native_sources n JOIN native_directory_trash d ON d.entry=n.id WHERE d.kind='source' AND n.path=?")?.exists([source])? {
            return Ok(false);
        }
        let mut hash = Sha256::new();
        std::io::copy(&mut fs::File::open(&path)?, &mut hash)?;
        let hash = format!("{:x}", hash.finalize());
        if self
            .db
            .prepare("SELECT 1 FROM native_sources WHERE path=? AND hash=?")?
            .exists([source, &hash])?
        {
            return Ok(false);
        }
        let text = documents::extract(&path)?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let tx = self.db.transaction()?;
        let id = tx
            .query_row(
                "SELECT id FROM native_sources WHERE path=?",
                [source],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .unwrap_or_else(uid);
        tx.execute("DELETE FROM native_index WHERE doc=?", [&id])?;
        tx.execute(
            "INSERT OR REPLACE INTO native_sources VALUES(?,?,?,?)",
            params![id, source, name, hash],
        )?;
        {
            let mut stmt = tx.prepare("INSERT INTO native_index VALUES(?,?,?,?,?)")?;
            let mut section = String::new();
            for (n, line) in text.lines().enumerate() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                if line.chars().count() < 60
                    && (line.starts_with(['#', '第']) || line.chars().take(4).any(|c| c == '、'))
                {
                    section = line.to_string()
                }
                let chars: Vec<_> = line.chars().collect();
                for part in chars.chunks(700) {
                    ensure!(!self.cancel.load(Ordering::Relaxed), "已取消索引");
                    let body = part.iter().collect::<String>();
                    let tokens = terms(&format!("{name} {section} {body}")).join(" ");
                    stmt.execute(params![id, n + 1, name, body, tokens])?;
                }
            }
        }
        tx.commit()?;
        Ok(true)
    }
    #[cfg(test)]
    pub(super) fn hits(&self, query: &str) -> Result<Vec<[String; 4]>> {
        Ok(self
            .trace_hits(query)?
            .into_iter()
            .map(|hit| ["doc", "pos", "title", "body"].map(|field| get(&hit, field).to_owned()))
            .collect())
    }
    pub(super) fn trace_hits(&self, query: &str) -> Result<Vec<Value>> {
        let words = terms(query)
            .into_iter()
            .take(48)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|s| format!("\"{s}\""))
            .collect::<Vec<_>>();
        let native_query = "SELECT doc,cast(pos as text),i.title,i.body,s.path,s.hash,cast(i.rowid as text),
            coalesce((SELECT d.security_level FROM documents d WHERE d.source_path=s.path
                ORDER BY CASE d.security_level WHEN 'confidential' THEN 0 WHEN 'internal' THEN 1 ELSE 2 END LIMIT 1),'')
            FROM native_index i JOIN native_sources s ON s.id=i.doc
            WHERE doc NOT IN (SELECT entry FROM native_directory_trash WHERE kind='source')";
        let native = if words.is_empty() {
            self.rows::<8>(
                &format!(
                    "{native_query}
                AND (instr(i.body,?1)>0 OR instr(i.title,?1)>0) LIMIT 24"
                ),
                [query],
            )?
        } else {
            self.rows::<8>(
                &format!("{native_query} AND native_index MATCH ? ORDER BY rank LIMIT 24"),
                [words.join(" OR ")],
            )?
        };
        let mut hits = Vec::new();
        for [id, pos, title, body, path, hash, rowid, level] in native {
            let part: usize = self.db.query_row(
                "SELECT count(*) FROM native_index WHERE doc=? AND cast(pos as text)=? AND rowid < cast(? as integer)",
                params![id,pos,rowid],
                |row| row.get(0),
            )?;
            let first = part * 700 + 1;
            let last = first + body.chars().count().saturating_sub(1);
            let location = format!("提取文本第 {pos} 行，第 {first}–{last} 字");
            hits.push(json!({"id":id,"doc":id,"pos":pos,"title":title,"text":body,"body":body,
                "path":path,"hash":hash,"source":format!("{title} · {location}"),"location":location,
                "fragment":format!("{pos}/{}",part+1),"firstColumn":first,"line":pos.parse::<usize>().ok(),
                "kind":"library","securityLevel":level}));
        }
        // Legacy task attachments are never a shared search corpus.
        if !query.trim().is_empty() {
            let key = query.split_whitespace().next().unwrap_or(query);
            for [id,pos,title,body,path,hash,fragment,location,level] in self.rows::<9>(
                "SELECT 'old/'||d.id,cast(c.paragraph_index+1 as text),d.title,c.text,d.source_path,d.content_hash,c.id,c.source_location,d.security_level
                FROM chunks c JOIN documents d ON c.document_id=d.id
                WHERE (instr(c.text,?1)>0 OR instr(d.title,?1)>0) AND d.security_level IN ('public','internal')
                AND json_extract(d.metadata_json,'$.taskMaterialSessionId') IS NULL
                AND NOT EXISTS(SELECT 1 FROM task_material_items m WHERE m.document_id=d.id)
                AND NOT EXISTS(SELECT 1 FROM native_sources n WHERE n.path=d.source_path) LIMIT 10",
                [key],
            )? {
                let location = if location.trim().is_empty() { format!("第 {pos} 段") } else { location };
                hits.push(json!({"id":id,"doc":id,"pos":pos,"title":title,"text":body,"body":body,
                    "path":path,"hash":hash,"source":format!("{title} · {location}"),"location":location,
                    "fragment":fragment,"kind":"library","securityLevel":level}));
            }
        }
        Ok(hits)
    }
    pub(super) fn library_action(
        &mut self,
        act: &str,
        v: &Value,
        files: &[PathBuf],
    ) -> Result<Value> {
        match act {
            "attach" | "read-file" => {
                let mut materials = get(v, "materials").to_owned();
                let mut sources = Vec::new();
                for p in files {
                    let path = p.canonicalize()?;
                    let body = documents::extract(&path)?;
                    let mut source = trace::attachment(&path, &body);
                    let known = self.db.prepare("SELECT 1 FROM documents WHERE source_path=? AND security_level IN ('internal','confidential')")?
                        .exists([path.to_string_lossy().as_ref()])?;
                    if known {
                        source["securityLevel"] = json!("internal");
                    }
                    if !materials.trim().is_empty() {
                        materials.push_str("\n\n");
                    }
                    materials.push_str(&trace::entry(&source));
                    ensure!(
                        materials.chars().count() <= 60000,
                        "素材超过 6 万字，请先从知识库选取相关段落"
                    );
                    sources.push(source);
                }
                for source in sources {
                    trace::append(&mut self.active.state, source);
                }
                Ok(
                    json!({"fields":{"materials":materials},"message":"已读入本次材料，请核对后使用"}),
                )
            }
            _ => {
                let mut paths = Vec::new();
                if act == "index" {
                    paths.extend_from_slice(files)
                } else {
                    let root = if act == "scan-folder" {
                        files.first().context("未选择目录")?.clone()
                    } else {
                        PathBuf::from(self.setting("library")?)
                    };
                    ensure!(root.is_dir(), "目录不存在");
                    collect(&root, &mut paths, 0)?;
                    self.set("library", root.to_str().context("路径不受支持")?)?;
                }
                let mut changed = 0;
                let mut errors = Vec::new();
                for (i, p) in paths.iter().enumerate() {
                    self.check()?;
                    (self.progress)(&format!("正在索引资料 {}/{}", i + 1, paths.len()));
                    match self.index_file(p) {
                        Ok(true) => changed += 1,
                        Ok(false) => {}
                        Err(e) => errors.push(format!("{} · {e}", p.display())),
                    }
                }
                let mut out = self.knowledge("")?;
                out["message"] = json!(format!(
                    "检查 {} 份，更新 {changed} 份，失败 {} 份。{}",
                    paths.len(),
                    errors.len(),
                    errors
                        .iter()
                        .take(3)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("；")
                ));
                Ok(out)
            }
        }
    }
}
