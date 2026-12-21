//! Exchange portable .qzznskill packages. Only the reviewed writing text enters native_rules.
use super::*;
use std::collections::{BTreeMap, HashSet};
mod archive;
mod format;
mod signature;
#[cfg(test)]
mod tests;

type Files = BTreeMap<String, String>;
use format::inspect;

#[derive(Default)]
struct Names {
    occupied: HashSet<String>,
    known: HashMap<(String, [u8; 32]), bool>,
}

impl Names {
    fn read(db: &Connection) -> Result<Self> {
        let mut result = Self::default();
        let mut stmt = db.prepare("SELECT label,body,d.entry IS NOT NULL FROM native_rules r LEFT JOIN native_directory_trash d ON d.kind='rule' AND d.entry=r.id")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let label: String = row.get(0)?;
            let hash: [u8; 32] = Sha256::digest(row.get_ref(1)?.as_str()?.as_bytes()).into();
            let deleted: bool = row.get(2)?;
            // Also recognise an earlier conflict resolution when re-importing the original file.
            if let Some((base, num)) = label
                .strip_suffix('）')
                .and_then(|x| x.rsplit_once("（导入 "))
            {
                if num.parse::<usize>().is_ok() {
                    result.known.insert((base.to_owned(), hash), deleted);
                }
            }
            result.known.insert((label.clone(), hash), deleted);
            result.occupied.insert(label);
        }
        Ok(result)
    }

    fn reserve(&mut self, row: &mut Value) {
        if row["ready"] != true {
            return;
        }
        let label = get(row, "title").to_owned();
        let hash = Sha256::digest(get(row, "body").as_bytes()).into();
        if let Some(deleted) = self.known.get(&(label.clone(), hash)) {
            row["ready"] = json!(false);
            row["note"] = json!(if *deleted {
                "相同规则在回收站中，请到回收站恢复"
            } else {
                "已有相同规则，本次跳过"
            });
            return;
        }
        let mut name = label.clone();
        let mut i = 1;
        while self.occupied.contains(&name) {
            i += 1;
            let suffix = format!("（导入 {i}）");
            name = format!("{}{suffix}", cut(&label, 100 - suffix.chars().count()));
        }
        if name != label {
            row["note"] = json!(format!(
                "{}。已有同名规则，将另存为“{name}”",
                get(row, "note")
            ));
            row["title"] = json!(name);
        }
        self.known.insert((label, hash), false);
        self.known.insert((name.clone(), hash), false);
        self.occupied.insert(name);
    }
}

impl Service {
    pub(super) fn skill_package_action(
        &mut self,
        act: &str,
        id: &str,
        v: &Value,
        paths: &[PathBuf],
    ) -> Result<Value> {
        match act {
            "export-skill" => {
                let [dir] = paths else {
                    bail!("请选择一个保存目录")
                };
                let (label, files) = if let Some(i) = id.strip_prefix("builtin/") {
                    format::builtin(i.parse()?)?
                } else {
                    let key = id.strip_prefix("rule/").context("未选择规则")?;
                    let (label, body): (String,String) = self.db.query_row(
                        "SELECT label,body FROM native_rules WHERE id=? AND NOT EXISTS (SELECT 1 FROM native_directory_trash WHERE kind='rule' AND entry=native_rules.id)",
                        [key], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.context("规则已删除，请先恢复")?;
                    let files = format::custom(&label, &body)?;
                    inspect("自定义规则", &files)?;
                    (label, files)
                };
                self.check()?;
                let path = archive::write(dir, &label, &files)?;
                Ok(json!({"message":format!("技能包已导出至 {}",path.display())}))
            }
            "import-skills" => {
                ensure!(
                    self.active.desk["detail"]["new"] != true,
                    "请先保存当前规则"
                );
                let mut rows = self.preview_packages(paths)?;
                let mut names = Names::read(&self.db)?;
                for item in &mut rows {
                    names.reserve(item);
                }
                let mut s = Screen::new("learning", "核对技能包");
                s.state = self.active.state.clone();
                if v["query"].is_string() {
                    s.state["query"] = v["query"].clone();
                }
                s.desk = json!({"kind":"skills","scope":"import","rows":rows,
                    "back":s.bind("cancel-import"),"commit":s.bind("confirm-import")});
                Ok(self.show(s))
            }
            "cancel-import" => {
                let prev = self.active.state.clone();
                self.skills(
                    get(&prev, "scope"),
                    get(&prev, "pick"),
                    get(&prev, "query"),
                    prev["focus"] == true,
                )
            }
            "confirm-import" => {
                self.check()?;
                let rows = self.active.desk["rows"]
                    .as_array()
                    .context("技能包预览已失效")?;
                let selected = v["selected"]
                    .as_array()
                    .filter(|s| !s.is_empty() && s.len() <= rows.len())
                    .context("请选择要导入的技能包")?;
                let mut seen = HashSet::new();
                let mut first = None;
                let tx = self.db.transaction()?;
                for index in selected {
                    let i = index.as_u64().context("请选择有效的技能包")? as usize;
                    let item = rows
                        .get(i)
                        .filter(|x| x["ready"] == true && seen.insert(i))
                        .context("技能包不可导入或重复选择")?;
                    let key = uid();
                    tx.execute(
                        "INSERT INTO native_rules(id,label,body) VALUES(?,?,?)",
                        params![
                            key,
                            required(item, "title", "规则名称")?,
                            required(item, "body", "写作规则")?
                        ],
                    )?;
                    first.get_or_insert(key);
                }
                tx.commit()?;
                let mut result =
                    self.skills("custom", first.as_deref().unwrap_or_default(), "", true)?;
                result["message"] = json!(format!(
                    "已导入 {} 条自定义规则，可在起草时手动选用",
                    seen.len()
                ));
                Ok(result)
            }
            _ => bail!("技能包操作已失效"),
        }
    }
}
