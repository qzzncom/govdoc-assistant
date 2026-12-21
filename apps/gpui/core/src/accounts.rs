use super::*;
use crate::cloud_speech::speech_model;

const CLIENTS: [(&str, &str); 2] = [("dsh", "DSH CLI"), ("codex", "Codex CLI")];
const DS: &str = "https://api.deepseek.com";
const ALI: &str = "https://dashscope.aliyuncs.com/compatible-mode/v1";
// An empty reviewer means "follow writer". A removed explicit choice must not do that.
const PENDING: &str = "pending";

pub(super) static WRITING_MODELS: std::sync::LazyLock<Value> = std::sync::LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../desktop/src/shared/writing-models.json"
    ))
    .expect("正式写作预设格式无效")
});

fn preset_by_url(url: &str) -> &'static str {
    match speech_model(url) {
        Some("deepseek-asr") => "deepseek",
        Some("qwen3-asr-flash") => "aliyun",
        _ => "edit",
    }
}
impl Service {
    fn available_providers(&self) -> Result<Vec<[String; 2]>> {
        let mut available = self.rows(
            "SELECT id,name||' · '||default_model FROM provider_configs
             WHERE enabled=1 AND COALESCE(default_model,'')!=''
               AND (credential_ref GLOB 'rust/*' OR auth_mode='none')
             ORDER BY CASE
                WHEN endpoint IN ('https://api.deepseek.com','https://api.deepseek.com/v1') THEN 0
                WHEN endpoint='https://dashscope.aliyuncs.com/compatible-mode/v1'
                  OR endpoint LIKE 'https://%.cn-beijing.maas.aliyuncs.com/compatible-mode/v1' THEN 1
                WHEN network_scope='device' THEN 2 ELSE 3 END,updated_at DESC",
            [],
        )?;
        for (kind, name) in CLIENTS {
            let id = format!("cli/{kind}");
            if self.setting(&id)? == "on" && cli::supported(kind) {
                available.push([id, format!("{name} · 已有登录")]);
            }
        }
        Ok(available)
    }
    pub(super) fn providers(&self) -> Result<Vec<[String; 2]>> {
        let mut options = self.available_providers()?;
        // Screen::choice falls back to its first item for a stale id. Never let
        // that pick an unrelated destination. Keep the manual-only state empty.
        if !options.is_empty() {
            options.insert(0, [PENDING.into(), "请选择写作模型".into()]);
        }
        Ok(options)
    }
    pub(super) fn config(&self, id: &str) -> Result<[String; 5]> {
        ensure!(
            id != PENDING,
            "请先在模型与设置中重新选择写作或会审模型，保存分工后再试"
        );
        if let Some(kind) = id.strip_prefix("cli/") {
            ensure!(
                self.setting(id)? == "on" && cli::supported(kind),
                "请在模型与设置中启用已安装的客户端"
            );
            let (_, name) = CLIENTS
                .iter()
                .find(|(k, _)| *k == kind)
                .context("客户端不受支持")?;
            let dest = if kind == "dsh" {
                "DeepSeek 官方账号 · V4.1 Flash"
            } else {
                "Codex 账号 · 客户端默认模型，可能跨境传输"
            };
            return Ok([
                dest.into(),
                name.to_string(),
                "cli".into(),
                "none".into(),
                String::new(),
            ]);
        }
        self.rows("SELECT endpoint,default_model,network_scope,auth_mode,COALESCE(credential_ref,'') FROM provider_configs WHERE id=? AND enabled=1",[id])?.pop().context("请先在模型与设置中配置写作模型")
    }
    pub(super) fn models(&mut self, id: &str) -> Result<Value> {
        let mut s = Screen::new("settings", "模型与设置");
        let mut options = self.available_providers()?;
        let writer = self.setting("writer")?;
        let reviewer = self.setting("reviewer")?;
        let voice = self.setting("speech.account")?;
        let mut services = vec![];
        let mut speech = vec![
            ["auto".into(), "跟随默认写作服务（不支持时用本机）".into()],
            ["local".into(), "始终在本机转写".into()],
        ];
        for [key, name, model, scope, base, auth] in self.rows(
            "SELECT id,name,COALESCE(default_model,''),network_scope,COALESCE(endpoint,''),auth_mode
             FROM provider_configs ORDER BY updated_at DESC",
            [],
        )? {
            let site = match scope.as_str() {
                "device" => "本机",
                "intranet" => "内网",
                "cloud" => "云端",
                _ => "外部服务",
            };
            let host = url::Url::parse(&base)
                .ok()
                .map(|u| u[url::Position::BeforeHost..url::Position::AfterPort].to_owned());
            let active = options.iter().any(|[k, _]| k == &key);
            let asr = speech_model(&base)
                .filter(|_| auth == "bearer")
                .unwrap_or("");
            if active && !asr.is_empty() {
                speech.push([key.clone(), format!("{name} · {asr}")]);
            }
            services.push(json!({
                "name":name,"model":model,"site":site,"host":host,"asr":asr,"active":active,
                "writer":writer==key,"reviewer":reviewer==key,"voice":voice==key,
                "key":s.bind(&format!("model:stored/{key}")),
                "remove":s.bind(&format!("remove-model:{key}"))
            }));
        }
        let mut clients = vec![];
        for (kind, name) in CLIENTS {
            let key = format!("cli/{kind}");
            let enabled = self.setting(&key)? == "on";
            let remove = enabled.then(|| s.bind(&format!("remove-model:{key}")));
            clients.push(json!({
                "name":name,"installed":cli::installed(kind),"supported":cli::supported(kind),
                "enabled":enabled,"writer":writer==key,"reviewer":reviewer==key,
                "key":s.bind(&format!("activate-cli:{kind}")),"remove":remove
            }));
        }
        for (label, code) in [
            ("DeepSeek 官方", "deepseek"),
            ("阿里云百炼", "aliyun"),
            ("本地模型", "local"),
            ("自定义接入", "custom"),
        ] {
            s.action(label, &format!("preset:{code}"));
        }
        let back = !id.is_empty();
        let mut preset = "";
        let mut editing = false;
        if id.is_empty() && !(services.is_empty() && options.is_empty()) {
            if !options.is_empty() {
                let mut reviewers = vec![[String::new(), "跟随本次写作模型".into()]];
                reviewers.extend(options.clone());
                if !options.iter().any(|[key, _]| *key == writer) {
                    options.insert(0, [PENDING.into(), "请重新选择写作模型".into()]);
                }
                if !reviewers.iter().any(|[key, _]| *key == reviewer) {
                    reviewers.insert(0, [PENDING.into(), "请重新选择会审模型".into()]);
                }
                let selected = if voice.is_empty() {
                    "auto"
                } else if speech.iter().any(|[key, _]| *key == voice) {
                    &voice
                } else {
                    "local"
                };
                s.choice("writer", "正式写作", options, &writer);
                s.choice("reviewer", "独立会审模型", reviewers, &reviewer);
                s.choice("speech", "语音转写", speech, selected);
                s.primary("保存分工", "use-model");
            }
        } else {
            let fresh = matches!(id, "" | "new" | "deepseek" | "aliyun" | "local" | "custom");
            editing = !fresh;
            let id = id.strip_prefix("stored/").unwrap_or(id);
            let [name, base, model, scope, auth] = if fresh {
                preset = match id {
                    "aliyun" => "aliyun",
                    "local" => "local",
                    "custom" => "custom",
                    _ => "deepseek",
                };
                let writer = get(&WRITING_MODELS[preset], "id");
                match preset {
                    "aliyun" => ["阿里云百炼", ALI, writer, "cloud", "bearer"],
                    "local" => [
                        "本地模型",
                        "http://127.0.0.1:11434/v1",
                        "",
                        "device",
                        "none",
                    ],
                    "custom" => ["", "", "", "intranet", "bearer"],
                    _ => ["DeepSeek 官方", DS, writer, "cloud", "bearer"],
                }
                .map(str::to_owned)
            } else {
                let row=self.rows::<5>("SELECT name,COALESCE(endpoint,''),COALESCE(default_model,''),network_scope,auth_mode FROM provider_configs WHERE id=?",[id])?.pop().context("模型不存在")?;
                preset = if row[4] == "bearer" && row[3] == "cloud" {
                    preset_by_url(&row[1])
                } else {
                    "edit"
                };
                row
            };
            let key = if fresh { "new" } else { id };
            s.field("name", "服务名称", &name, "field");
            s.field("endpoint", "服务根地址（含版本路径）", &base, "field");
            s.choice(
                "scope",
                "服务位置",
                vec![
                    ["device".into(), "本机".into()],
                    ["intranet".into(), "内网".into()],
                    ["cloud".into(), "云端".into()],
                ],
                &scope,
            );
            s.choice(
                "auth",
                "认证方式",
                vec![
                    ["none".into(), "无需认证".into()],
                    ["bearer".into(), "API 密钥".into()],
                ],
                &auth,
            );
            s.field(
                "key",
                if fresh {
                    "API 密钥"
                } else {
                    "API 密钥（地址未变可留空）"
                },
                "",
                "secret",
            );
            s.field("model", "正式写作模型 ID", &model, "field");
            s.primary("保存服务", &format!("save-model:{key}"));
            s.action("查询模型列表", &format!("test-model:{key}"));
            if back {
                s.action("返回", "models");
            }
        }
        s.desk = json!({"kind":"accounts","preset":preset,"editing":editing,"recommended":WRITING_MODELS[preset],"external":self.setting("external")?=="on","services":services,"clients":clients,"back":back});
        s.action("隐私保护", "go:privacy");
        s.button("导出数据库快照", "backup", "export-folder", "", "");
        s.action("关于与许可", "go:help");
        Ok(self.show(s))
    }
    pub(super) fn save_roles(&mut self, v: &Value) -> Result<Value> {
        let options = self.available_providers()?;
        let available = |id: &str| id != PENDING && options.iter().any(|[key, _]| key == id);
        let writer = get(v, "writer");
        let reviewer = v["reviewer"].as_str().context("请指定会审方式")?;
        let voice = get(v, "speech");
        ensure!(available(writer), "请重新选择可用的写作模型");
        ensure!(
            reviewer.is_empty() || available(reviewer),
            "请选择可用的会审模型，或明确选择跟随写作模型"
        );
        if !matches!(voice, "auto" | "local") {
            ensure!(available(voice), "请重新选择转写服务");
            let [base, _, _, auth, reference] = self.config(voice)?;
            ensure!(
                auth == "bearer" && reference.starts_with("rust/") && speech_model(&base).is_some(),
                "该服务不支持语音转写，请重新选择"
            );
        }
        let tx = self.db.transaction()?;
        for (role, value) in [
            ("writer", writer),
            ("reviewer", reviewer),
            ("speech.account", voice),
        ] {
            tx.execute(
                "INSERT OR REPLACE INTO native_settings(k,v) VALUES(?,?)",
                [role, value],
            )?;
        }
        tx.commit()?;
        let mut out = self.models("")?;
        out["message"] = json!("已保存写作、会审和语音转写分工。");
        Ok(out)
    }
    // Only the native client owns rust/<uuid> entries. Count all references,
    // including disabled configurations, after the database change commits.
    pub(super) fn remove_unused_key(&self, reference: &str) -> Result<()> {
        let Some(token) = reference.strip_prefix("rust/") else {
            return Ok(());
        };
        if uuid::Uuid::parse_str(token).is_err() {
            return Ok(());
        }
        let in_use: bool = self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM provider_configs WHERE credential_ref=?)",
            [reference],
            |r| r.get(0),
        )?;
        if !in_use {
            match model::key(reference)?.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => {}
                Err(_) => bail!("服务配置已更新，系统安全存储中的旧密钥清理失败"),
            }
        }
        Ok(())
    }
    pub(super) fn remove_model(&mut self, id: &str) -> Result<Value> {
        let client = id.strip_prefix("cli/");
        let remaining = self.available_providers()?.iter().any(|[key, _]| key != id);
        let tx = self.db.transaction()?;
        let reference = if let Some(kind) = client {
            ensure!(
                CLIENTS.iter().any(|(key, _)| *key == kind),
                "不支持的客户端"
            );
            ensure!(
                tx.execute("DELETE FROM native_settings WHERE k=? AND v='on'", [id])? == 1,
                "该客户端已停用"
            );
            None
        } else {
            let reference: Option<String> = tx
                .query_row(
                    "SELECT credential_ref FROM provider_configs WHERE id=?",
                    [id],
                    |r| r.get(0),
                )
                .optional()?
                .context("该服务已移除")?;
            ensure!(
                tx.execute("DELETE FROM provider_configs WHERE id=?", [id])? == 1,
                "无法移除该服务"
            );
            reference
        };
        // Empty writer allows the first service explicitly added later to become
        // the default. As long as another option exists, require a new choice.
        if remaining {
            tx.execute(
                "UPDATE native_settings SET v=? WHERE k='writer' AND v=?",
                [PENDING, id],
            )?;
        } else {
            tx.execute("DELETE FROM native_settings WHERE k='writer'", [])?;
        }
        tx.execute(
            "UPDATE native_settings SET v=? WHERE k='reviewer' AND v=?",
            [PENDING, id],
        )?;
        tx.execute(
            "UPDATE native_settings SET v='local' WHERE k='speech.account' AND v=?",
            [id],
        )?;
        tx.commit()?;
        let cleanup_failed = reference
            .as_deref()
            .is_some_and(|key| self.remove_unused_key(key).is_err());
        let mut out = if let Some(mut form) = self.active.state.get("returnToForm").cloned() {
            if get(&form, "model") == id {
                form["model"] = json!(PENDING);
            }
            let result = self.models("new")?;
            self.active.state = json!({"returnToForm":form});
            result
        } else {
            self.models("")?
        };
        out["message"] = json!(if cleanup_failed {
            "服务已删除，但系统安全存储中的旧密钥清理失败。请检查本机凭据。"
        } else if client.is_some() {
            "已停用客户端并移除本机接入配置。历史稿件和外部账号均已保留。"
        } else {
            "已删除服务配置，历史稿件已保留。"
        });
        Ok(out)
    }
    pub(super) fn activate_cli(&mut self, kind: &str) -> Result<Value> {
        ensure!(cli::supported(kind), "未找到可用客户端，请先安装并登录");
        let id = format!("cli/{kind}");
        self.db.execute(
            "INSERT OR REPLACE INTO native_settings(k,v) VALUES(?1,'on'),('writer',?1)",
            [&id],
        )?;
        if let Some(mut form) = self.active.state.get("returnToForm").cloned() {
            form["model"] = json!(id);
            return self.form(form);
        }
        let mut out = self.models("")?;
        out["message"] = json!("已设为默认写作客户端。发送前请确认登录账号和传输范围。");
        Ok(out)
    }
    pub(super) fn route_audio(&self, files: &[PathBuf], v: &Value) -> Result<Value> {
        ensure!(!files.is_empty(), "请选择音视频文件");
        let choice = self.setting("speech.account")?;
        if choice == "local"
            || self.setting("external")? != "on"
            || model::restricted(get(v, "message"))
        {
            return self.audio_files(files, v);
        }
        let auto = choice.is_empty() || choice == "auto";
        let id = if auto {
            self.setting("writer")?
        } else {
            choice
        };
        if id.is_empty() || id == PENDING || id.starts_with("cli/") {
            return self.audio_files(files, v);
        }
        let [base, _, _, auth, reference] = self.config(&id)?;
        let Some(asr) =
            speech_model(&base).filter(|_| auth == "bearer" && reference.starts_with("rust/"))
        else {
            ensure!(auto, "当前账号无法使用云端语音，请重新选择转写服务");
            return self.audio_files(files, v);
        };
        let items=files.iter().map(|path|ReviewItem{
            original:path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            substitute:"本机转写".into(),category:"录音",occurrences:1,
            effect:"原声无法按文字规则脱敏。选择本机转写需已安装本地语音模型，识别效果可能不同。"
        }).collect();
        let choices = self.decisions(Outgoing {
            stage: "语音转写".into(),
            destination: format!("{asr} · {base}"),
            audio: true,
            items,
            preview: String::new(),
        })?;
        if !choices.iter().any(|&allowed| allowed) {
            return self.audio_files(files, v);
        }
        let secret = model::key(&reference)?
            .get_password()
            .context("请重新填写语音服务密钥")?;
        let mut values = v.clone();
        for (file, cloud) in files.iter().zip(choices) {
            self.check()?;
            let one = std::slice::from_ref(file);
            let result = if cloud {
                self.audited(asr, "原声转写", || {
                    self.cloud_audio(one, &values, &base, asr, &secret)
                })?
            } else {
                self.audio_files(one, &values)?
            };
            values["message"] = result["fields"]["message"].clone();
        }
        Ok(
            json!({"fields":{"message":values["message"]},"message":"已按选择完成转写，请核对人名、日期与数字。"}),
        )
    }
    pub(super) fn audited<T>(
        &self,
        model: &str,
        stage: &str,
        send: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        self.check()?;
        self.db.execute(
            "INSERT INTO native_audit(created,model,action,status) VALUES(?,?,?,'进行中')",
            params![now(), model, stage],
        )?;
        let row = self.db.last_insert_rowid();
        let result = send();
        self.db.execute(
            "UPDATE native_audit SET status=? WHERE id=?",
            params![
                if result.is_ok() {
                    "完成"
                } else {
                    "未完成"
                },
                row
            ],
        )?;
        result
    }
}
