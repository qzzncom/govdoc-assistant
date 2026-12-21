use super::*;
use std::collections::HashSet;

#[cfg(test)]
mod tests;

const PAGE: usize = 20;
const MAX_MARKS: usize = 250;
const UNTITLED: &str = "未命名文稿";

impl Service {
    pub(super) fn shelf(
        &mut self,
        page: &str,
        tab: &str,
        query: &str,
        sort: &str,
        offset: usize,
        quick: &str,
    ) -> Result<Value> {
        let review = page == "review";
        let mut s = Screen::new(
            page,
            if review {
                "公文审稿"
            } else {
                "文稿工作区"
            },
        );
        let query = query.trim();
        let docs=self.rows::<9>(
            "SELECT t.id,t.title,t.doc_type,cast(coalesce(d.version_no,0) AS text),
            strftime('%Y-%m-%d %H:%M',coalesce(d.created_at,t.created_at),'localtime'),
            f.v,cast((SELECT count(*) FROM native_comments c WHERE c.version=d.id) AS text),
            r.task,cast(length(coalesce(d.content,'')) AS text)
            FROM tasks t
            LEFT JOIN draft_versions d ON d.id=(SELECT v.id FROM draft_versions v WHERE v.task_id=t.id ORDER BY version_no DESC LIMIT 1)
            LEFT JOIN native_settings f ON f.k='star/'||t.id
            LEFT JOIN native_recovery r ON r.task=t.id AND r.base=coalesce(d.id,'') AND (r.body<>coalesce(d.content,'') OR EXISTS(SELECT 1 FROM native_rich_recovery rr WHERE rr.task=t.id AND rr.data<>coalesce((SELECT data FROM native_rich WHERE version=d.id),'null')))
            WHERE t.deleted_at IS NULL AND (instr(lower(t.title),lower(?1))>0 OR instr(t.doc_type,?1)>0)
            ORDER BY CASE WHEN ?2='title' THEN t.title END COLLATE NOCASE,
            coalesce(d.created_at,t.created_at) DESC,t.id",params![query,sort])?;
        let matches = |d: &[String; 9], filter: &str| match filter {
            "star" => d[5] == "on",
            "notes" => d[6] != "0",
            "temp" => !d[7].is_empty(),
            _ => true,
        };
        let count = docs.iter().filter(|d| matches(d, tab)).count();
        let offset = offset.min(count.saturating_sub(1) / PAGE * PAGE);
        let mut tabs = Vec::new();
        for (code, label) in [
            ("all", "全部"),
            ("star", "星标"),
            ("notes", "有批注"),
            ("temp", "临时稿"),
        ] {
            tabs.push(json!({"label":label,"code":code,"count":docs.iter().filter(|d|matches(d,code)).count(),
                "key":s.bind(&format!("shelf:{code}/{sort}/0"))}));
        }
        let mut rows = Vec::new();
        for [
            id,
            title,
            kind,
            version,
            date,
            star,
            notes,
            recovery,
            length,
        ] in docs
            .iter()
            .filter(|d| matches(d, tab))
            .skip(offset)
            .take(PAGE)
        {
            let mut row = json!({"title":title,"docType":kind,"version":version,"date":date,"star":star=="on",
                "notes":notes,"recovery":!recovery.is_empty(),"length":length});
            row["toggle"] = json!(s.bind(&format!("star:{id}")));
            row["open"] = json!(s.bind(&format!("edit:{id}")));
            row["proof"] = json!(s.bind(&format!("check:{id}")));
            if !review {
                row["delete"] = json!(s.bind(&format!("delete:{id}")));
            }
            rows.push(row);
        }
        s.field("query", "搜索标题或文种", query, "field");
        s.action("搜索", &format!("shelf:{tab}/{sort}/0"));
        let other = if sort == "recent" { "title" } else { "recent" };
        s.desk = json!({"kind":"shelf","tab":tab,"tabs":tabs,"rows":rows,"total":count,"offset":offset,"pageSize":PAGE,
            "sort":sort,"order":s.bind(&format!("shelf:{tab}/{other}/0")),
            "prev":s.bind(&format!("shelf:{tab}/{sort}/{}",offset.saturating_sub(PAGE))),
            "next":s.bind(&format!("shelf:{tab}/{sort}/{}",offset+PAGE))});
        if review {
            s.field("quick", "待审正文", quick, "long");
            s.desk["start"] = json!(s.bind("review-text"));
            s.desk["import"] = json!(s.bind("read-draft"));
        } else {
            s.desk["import"] = json!(s.bind("import-draft"));
            s.desk["allKinds"] = json!(s.bind("go:new"));
            s.field("blankTitle", "文稿标题（可选）", "", "field");
            s.primary("新建空白文稿", "blank-draft");
            for kind in ["通知", "请示", "报告", "函", "纪要", "工作总结"] {
                s.button(
                    kind,
                    &format!("start-kind:{kind}"),
                    "doc-kind",
                    "",
                    "document",
                )
            }
        }
        s.state = json!({"tab":tab,"sort":sort,"offset":offset});
        if review && !quick.is_empty() {
            s.state["quickTitle"] = self.active.state["quickTitle"].clone();
        }
        Ok(self.show(s))
    }

    pub(super) fn desk_action(
        &mut self,
        act: &str,
        id: &str,
        v: &Value,
        files: &[PathBuf],
    ) -> Result<Value> {
        let page = self.active.page.clone();
        match act {
            "blank-draft" => {
                ensure!(
                    page == "workspace" && self.active.desk["kind"] == "shelf",
                    "请在文稿工作区新建空白文稿"
                );
                self.blank_draft(get(v, "blankTitle").trim())
            }
            "shelf" | "star" => {
                let state = self.active.state.clone();
                let (tab, sort, offset) = if act == "star" {
                    let key = format!("star/{id}");
                    self.set(
                        &key,
                        if self.setting(&key)? == "on" {
                            ""
                        } else {
                            "on"
                        },
                    )?;
                    (
                        get(&state, "tab"),
                        get(&state, "sort"),
                        state["offset"].as_u64().unwrap_or(0) as usize,
                    )
                } else {
                    let mut parts = id.split('/');
                    (
                        parts.next().unwrap_or("all"),
                        parts.next().unwrap_or("recent"),
                        parts.next().unwrap_or("0").parse()?,
                    )
                };
                let mut reply =
                    self.shelf(&page, tab, get(v, "query"), sort, offset, get(v, "quick"))?;
                if page == "workspace" {
                    reply["fields"] = json!({"blankTitle":get(v, "blankTitle")});
                }
                Ok(reply)
            }
            "import-draft" | "read-draft" => {
                ensure!(
                    get(v, "quick").trim().is_empty(),
                    "请先核查或清空已输入的正文，再打开其他文件"
                );
                ensure!(
                    files.len() == 1
                        && matches!(
                            documents::ext(&files[0]).as_str(),
                            "docx" | "txt" | "md" | "markdown" | "pdf"
                        ),
                    "请选择一份 Word (.docx)、TXT、Markdown 或 PDF 文稿"
                );
                let body = documents::extract(&files[0])?.replace("\r\n", "\n");
                let title = files[0]
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("导入文稿");
                self.quick_proof(title, &body)
            }
            "review-text" => {
                let body = get(v, "quick").replace("\r\n", "\n");
                let title = get(&self.active.state, "quickTitle").to_owned();
                self.quick_proof(
                    if title.is_empty() {
                        "未命名文稿"
                    } else {
                        &title
                    },
                    &body,
                )
            }
            "quick-back" => {
                let body = get(&self.active.desk, "body").to_string();
                let screen = self.shelf("review", "all", "", "recent", 0, &body)?;
                self.active.state["quickTitle"] = json!(get(v, "title"));
                Ok(screen)
            }
            "quick-save" => {
                let body = get(&self.active.desk, "body").to_string();
                self.create_task(
                    &json!({"title":required(v,"title","文稿标题")?,"docType":"其他","org":""}),
                    &body,
                    "",
                )
            }
            _ => bail!("不支持的工作区操作"),
        }
    }

    fn blank_draft(&mut self, title: &str) -> Result<Value> {
        let title = if title.is_empty() {
            let taken = self
                .rows::<1>(
                    "SELECT title FROM tasks WHERE title=?1 OR title LIKE ?1 || ' %'",
                    [UNTITLED],
                )?
                .into_iter()
                .map(|[title]| title)
                .collect::<HashSet<_>>();
            let mut title = UNTITLED.to_owned();
            let mut number = 2;
            while taken.contains(&title) {
                title = format!("{UNTITLED} {number}");
                number += 1;
            }
            title
        } else {
            title.to_owned()
        };
        self.create_task(&json!({"title":title,"docType":"其他","org":""}), "", "")
    }

    fn quick_proof(&mut self, title: &str, body: &str) -> Result<Value> {
        ensure!(
            !body.trim().is_empty(),
            "请先输入正文，或选择包含文字的文稿"
        );
        ensure!(
            body.len() <= 1024 * 1024 && body.lines().count() <= 6000,
            "文稿较长，请分段核查，每次不超过 1 MiB、6000 行"
        );
        let mut s = Screen::new("review", title);
        s.desk = proof(body, &Value::Null);
        s.desk["back"] = json!(s.bind("quick-back"));
        s.desk["save"] = json!(s.bind("quick-save"));
        s.field("title", "存入工作区的标题", title, "field");

        Ok(self.show(s))
    }

    pub(super) fn comparison(
        &mut self,
        task: &str,
        id: &str,
        _old: &str,
        _no: &str,
    ) -> Result<Value> {
        self.revision_comparison(task, id)
    }
    pub(super) fn review_page(&mut self, id: &str, advice: &str) -> Result<Value> {
        let [title, body, version, no] = self.latest(id)?;
        let meta = self.task(id)?;
        let raw: String = self.db.query_row(
            "SELECT evidence_pack_json FROM draft_versions WHERE id=?",
            [&version],
            |row| row.get(0),
        )?;
        let mut evidence: Value = serde_json::from_str(&raw).unwrap_or_default();
        if !evidence["references"].is_string() {
            evidence = json!({"references":get(&meta,"materials")});
        }
        let mut s = Screen::new("review", &title);
        s.desk = proof(&body, &evidence);
        s.desk["version"] = json!(no);
        s.desk["identity"] = json!(version);
        s.desk["back"] = json!(s.bind(&format!("edit:{id}")));
        s.desk["model"] = json!(s.bind(&format!("review:{id}")));
        s.desk["reviewCenter"] = json!(s.bind(&format!("revision-center:{id}")));
        s.desk["advice"] = json!(advice);
        s.desk["initial"] = json!(get(&meta, "review"));
        s.desk["materials"] = evidence["references"].clone();
        s.desk["notes"] = json!(self.rows::<2>(
            "SELECT excerpt,comment FROM native_comments WHERE version=? AND version<>'' ORDER BY rowid DESC",
            [&version]
        )?);
        s.field("suggestion", "审稿批注", "", "long");
        s.action("添加批注", &format!("comment:{id}"));
        s.state = json!({"task":id,"title":title});
        Ok(self.show(s))
    }
}

// Offsets belong to individual UTF-8 lines. A mark is a prompt to verify, never a verdict.
fn proof(body: &str, evidence: &Value) -> Value {
    trace::proof(body, evidence, MAX_MARKS)
}
