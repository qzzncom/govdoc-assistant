use super::*;

impl Service {
    pub(super) fn rename_draft(&mut self, id: &str, v: &Value) -> Result<Value> {
        let (task, version) = self.active.draft.as_ref().context("请先打开文稿")?;
        ensure!(
            id == task && self.latest(id)?[2] == *version,
            "文稿已更新，请重新打开"
        );
        let title = required(v, "title", "文稿标题")?;
        ensure!(
            title.chars().count() <= 160 && !title.chars().any(char::is_control),
            "标题请使用不超过 160 字的单行文字"
        );
        let mut meta = self.task(task)?;
        meta.as_object_mut()
            .context("无法读取文稿简报")?
            .insert("title".into(), json!(title));
        let affected = self.db.execute(
            "UPDATE tasks SET title=?,task_brief_json=? WHERE id=? AND deleted_at IS NULL",
            params![title, meta.to_string(), id],
        )?;
        ensure!(affected == 1, "文稿已移入回收站");
        self.active.title = title.into();
        Ok(json!({"fields":{"_renamedTitle":title}}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{invoke, load};
    #[test]
    fn rename_updates_the_brief_and_preserves_unsaved_text() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut s = load(tmp.path())?;
        s.create_task(&json!({"title":"原题","docType":"通知"}), "已存正文", "")?;
        let (id, version) = s.active.draft.clone().unwrap();
        s.checkpoint(&json!({"screen":s.active.id,"checkpoint":"未保存的正文"}))?;
        let key = format!("rename-draft:{id}");
        assert!(invoke(&mut s, &key, json!({"title":"  "}), &[]).is_err());
        let reply = invoke(&mut s, &key, json!({"title":" 工作通知 "}), &[])?;
        assert_eq!(reply["fields"]["_renamedTitle"], "工作通知");
        assert_eq!(s.task(&id)?["title"], "工作通知");
        let [title, body, new_version, _] = s.latest(&id)?;
        assert_eq!(
            (title.as_str(), body.as_str(), new_version),
            ("工作通知", "已存正文", version)
        );
        assert_eq!(s.edit(&id)?["screen"]["desk"]["recovery"], true);
        Ok(())
    }
}
