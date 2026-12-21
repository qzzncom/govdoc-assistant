use super::*;

const PAGE: usize = 32;
const LEGACY_CHARS: usize = 8000;

// Keep task attachments and private legacy documents out of the shared catalog.
const DOCUMENTS: &str = "
    SELECT id,title,path,1 AS local,rowid AS stamp FROM native_sources
      WHERE NOT EXISTS (SELECT 1 FROM native_directory_trash t WHERE t.kind='source' AND t.entry=native_sources.id)
    UNION ALL
    SELECT 'old/'||id,title,source_path,0,created_at FROM documents d
      WHERE security_level IN ('public','internal')
      AND json_extract(metadata_json,'$.taskMaterialSessionId') IS NULL
      AND NOT EXISTS(SELECT 1 FROM task_material_items m WHERE m.document_id=d.id)
      AND NOT EXISTS(SELECT 1 FROM native_sources n WHERE n.path=d.source_path)";

fn number(v: &Value, key: &str) -> usize {
    v[key].as_u64().unwrap_or(0) as usize
}

impl Service {
    pub(super) fn knowledge(&mut self, query: &str) -> Result<Value> {
        self.library_listing(query.trim(), 0, false)
    }

    pub(super) fn library_listing(
        &mut self,
        query: &str,
        offset: usize,
        alphabetical: bool,
    ) -> Result<Value> {
        let mut rows = vec![];
        let total;
        let mut start = offset;
        if !query.is_empty() {
            for mut hit in self.trace_hits(query)? {
                hit["excerpt"] = hit["text"].clone();
                rows.push(hit);
            }
            total = rows.len();
            start = 0;
        } else {
            total = self
                .db
                .query_row(&format!("SELECT count(*) FROM ({DOCUMENTS})"), [], |r| {
                    r.get::<_, usize>(0)
                })?;
            start = start.min(total.saturating_sub(1) / PAGE * PAGE);
            let order = if alphabetical {
                "title COLLATE NOCASE, id"
            } else {
                "local DESC, stamp DESC, id"
            };
            for [id, title, path] in self.rows(
                &format!(
                    "SELECT id,title,path FROM ({DOCUMENTS}) ORDER BY {order} LIMIT ? OFFSET ?"
                ),
                params![PAGE, start],
            )? {
                rows.push(json!({"id":id,"title":title,"path":path}));
            }
        }
        self.show_library(json!({"rows":rows,"start":start,"total":total,"query":query,"alphabetical":alphabetical}),0,0,false)
    }

    fn show_library(
        &mut self,
        mut data: Value,
        selected: usize,
        part: usize,
        focus: bool,
    ) -> Result<Value> {
        let mut s = Screen::new("knowledge", "知识库");
        let query = get(&data, "query");
        s.field("query", "搜索文件名、正文或文号", query, "field");
        s.primary("搜索", "search");
        s.action("清除搜索", "go:knowledge");
        s.button("导入文件", "index", "select-files", "", "filein");
        s.button(
            "扫描文件夹",
            "scan-folder",
            "select-library-directory",
            "",
            "folder",
        );
        let folder = self.setting("library")?;
        if !folder.is_empty() {
            s.action("检查更新", "scan");
            s.button("取消关联", "forget-library", "confirm", "", "");
        }
        let start = number(&data, "start");
        let total = number(&data, "total");
        let stored = data["rows"].as_array().context("缺少资料列表")?;
        let mut rows = vec![];
        for (i, row) in stored.iter().enumerate() {
            let id = get(row, "id");
            rows.push(json!({"title":row["title"],"pos":row["pos"],"path":row["path"],
                "excerpt":cut(get(row,"excerpt"),115),"old":id.starts_with("old/"),"active":i==selected,
                "key":s.bind(&format!("source:{i}"))}));
        }
        let mut desk = json!({"kind":"library","rows":rows,"total":total,"start":start,"folder":folder,
            "focus":focus,"query":query,"alphabetical":data["alphabetical"],"scope":format!("{query}/{start}/{}",data["alphabetical"])});
        if query.is_empty() {
            desk["sort"] = json!(s.bind("library-page:sort"));
            if start > 0 {
                desk["prev"] = json!(s.bind("library-page:prev"));
            }
            if start + stored.len() < total {
                desk["next"] = json!(s.bind("library-page:next"));
            }
        }
        if let Some(row) = stored.get(selected) {
            let id = get(row, "id");
            let mut parts = vec![];
            let (path, more) = if let Some(old) = id.strip_prefix("old/") {
                let [path, body] = self
                    .rows(
                        "SELECT source_path,substr(content,?,?) FROM documents WHERE id=?",
                        params![part * LEGACY_CHARS + 1, LEGACY_CHARS + 1, old],
                    )?
                    .pop()
                    .context("未找到旧版资料")?;
                let extra = body.chars().count() > LEGACY_CHARS;
                if !body.is_empty() {
                    parts.push(json!({"body":cut(&body,LEGACY_CHARS)}));
                }
                (path, extra)
            } else {
                let path: String =
                    self.db
                        .query_row("SELECT path FROM native_sources WHERE id=?", [id], |r| {
                            r.get(0)
                        })?;
                let chunks=self.rows::<2>("SELECT cast(pos AS text),body FROM native_index WHERE doc=? ORDER BY rowid LIMIT ? OFFSET ?",params![id,PAGE+1,part*PAGE])?;
                let extra = chunks.len() > PAGE;
                for [pos, body] in chunks.into_iter().take(PAGE) {
                    parts.push(json!({"pos":pos,"body":body}));
                }
                desk["trash"] = json!(s.bind(&format!("trash-entry:source/{id}")));
                (path, extra)
            };
            desk["detail"] = json!({"title":row["title"],"path":path,"old":id.starts_with("old/"),
                "pos":row["pos"],"excerpt":row["excerpt"],"parts":parts,"part":part});
            if !get(row, "excerpt").is_empty() {
                desk["quote"] = json!(s.bind("quote-source"));
            }
            if part > 0 {
                desk["earlier"] = json!(s.bind(&format!("preview-part:{}", part - 1)));
            }
            if more {
                desk["later"] = json!(s.bind(&format!("preview-part:{}", part + 1)));
            }
        }
        data["selected"] = json!(selected);
        s.desk = desk;
        s.state = data;
        Ok(self.show(s))
    }

    pub(super) fn catalog_action(&mut self, act: &str, id: &str) -> Result<Value> {
        let state = &self.active.state;
        let index = number(state, "selected");
        match act {
            "forget-library" => {
                self.db
                    .execute("DELETE FROM native_settings WHERE k='library'", [])?;
                let query = get(state, "query").to_owned();
                let mut out = self.library_listing(
                    &query,
                    number(state, "start"),
                    state["alphabetical"] == true,
                )?;
                out["message"] = json!("已取消扫描目录关联。现有索引和原文件均保留。");
                Ok(out)
            }
            "library-page" => {
                let offset = number(state, "start");
                let alpha = state["alphabetical"] == true;
                let (offset, sort) = match id {
                    "prev" => (offset.saturating_sub(PAGE), alpha),
                    "next" => (offset + PAGE, alpha),
                    _ => (0, !alpha),
                };
                self.library_listing("", offset, sort)
            }
            "source" => self.show_library(state.clone(), id.parse()?, 0, true),
            "preview-part" => self.show_library(state.clone(), index, id.parse()?, true),
            "quote-source" => {
                let row = &state["rows"][index];
                required(row, "text", "引用片段")?;
                let mut data = json!({"materials":trace::entry(row),"_tab":1});
                trace::append(&mut data, row.clone());
                self.form(data)
            }
            _ => bail!("资料操作不可用"),
        }
    }
}
