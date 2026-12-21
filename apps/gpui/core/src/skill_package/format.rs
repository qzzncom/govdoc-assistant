use super::*;
use regex::Regex;
use std::sync::LazyLock;

fn builtin_files(i: usize) -> Result<Files> {
    let &(manifest, body) = SKILLS.get(i).context("找不到内置技能")?;
    Ok(SKILL_EXTRAS[i]
        .iter()
        .copied()
        .chain([("manifest.json", manifest), ("SKILL.md", body)])
        .map(|(name, text)| (name.to_owned(), text.to_owned()))
        .collect())
}

pub(super) fn builtin(i: usize) -> Result<(String, Files)> {
    let files = builtin_files(i)?;
    let spec: Value = serde_json::from_str(&files["manifest.json"])?;
    ensure!(signature::verify(&files, &spec)?, "内置技能缺少官方签名");
    Ok((required(&spec, "name", "技能名称")?.to_owned(), files))
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

// V2 readers require 6..=3000 UTF-16 units per instruction. Keep SKILL.md verbatim.
fn instructions(body: &str) -> Vec<String> {
    body.chars()
        .collect::<Vec<_>>()
        .chunks(1400)
        .map(|chunk| chunk.iter().collect::<String>().trim().to_owned())
        .filter(|text| !text.is_empty())
        .map(|text| {
            if units(&text) < 6 {
                format!("请按以下要求写作：{text}")
            } else {
                text
            }
        })
        .collect()
}

pub(super) fn custom(title: &str, body: &str) -> Result<Files> {
    ensure!(
        !title.trim().is_empty() && title.chars().count() <= 100,
        "技能名称需为 1 至 100 个字符"
    );
    ensure!(
        !body.trim().is_empty() && units(body) <= 100_000,
        "写作规则为空或超过 10 万字限制"
    );
    let stages = ["outline", "draft", "review"];
    let description = "自定义公文写作规则";
    let rules: Vec<_> = instructions(body).into_iter().enumerate().map(|(i,instruction)|
        json!({"id":format!("rule-{}",i+1),"title":title,"instruction":instruction,"stages":stages,"priority":50})
    ).collect();
    let manifest = json!({
        "format":"qzzn-skill","version":2,"schemaVersion":2,
        "name":title,"description":description,"id":format!("qzzn.skill.user.{}",uid()),
        "releaseVersion":"1.0.0","createdAt":now(),"sampleCount":0,
        "permissions":["writing_prompt"],
        "matching":{"mode":"manual","docTypes":[],"scenarios":[],"topicKeywords":[],"priority":50},
        "runtime":{"instructionsFile":"SKILL.md","rulesFile":"rules.json","stages":stages},
        "privacy":{"mayExportRawDocuments":false,"containsOrganizationProfile":false,
            "containsOriginalExamples":false,"privacyTermsIncluded":false}
    });
    Ok(Files::from([
        ("manifest.json".into(), manifest.to_string()),
        ("SKILL.md".into(), body.into()),
        (
            "rules.json".into(),
            json!({"format":"qzzn-skill-rules","version":1,"rules":rules}).to_string(),
        ),
        (
            "marketplace.json".into(),
            json!({"title":title,"shortDescription":description,
            "publisher":"用户自建","releaseVersion":"1.0.0"})
            .to_string(),
        ),
        (
            "learning.json".into(),
            json!({"format":"qzzn-learning-backup","version":1,"skills":[],"samples":[]})
                .to_string(),
        ),
    ]))
}

fn append_missing(body: &mut String, text: &str) -> Result<()> {
    if !text.is_empty() && !body.contains(text) {
        if !body.is_empty() {
            body.push_str("\n\n");
        }
        body.push_str(text);
        ensure!(body.len() <= 400_000, "技能写作要求过长");
    }
    Ok(())
}

fn writing_text(files: &Files, version: u64) -> Result<String> {
    let mut body = files
        .get("SKILL.md")
        .map(|t| t.trim())
        .unwrap_or_default()
        .to_owned();
    if let Some(data) = files.get("learning.json") {
        let backup: Value = serde_json::from_str(data).context("技能学习规则格式无效")?;
        ensure!(
            backup["format"] == "qzzn-learning-backup",
            "技能学习规则格式无效"
        );
        let samples = backup["samples"]
            .as_array()
            .context("技能学习样本格式无效")?;
        if version == 1 {
            ensure!(samples.len() <= 200, "旧版学习规则超过 200 条");
            for sample in samples {
                append_missing(&mut body, get(sample, "suggestion").trim())?;
            }
        }
    }
    ensure!(
        !body.is_empty() && units(&body) <= 100_000,
        "缺少可读写作要求或正文过长"
    );
    if version == 2 {
        let data = files.get("rules.json").context("缺少 rules.json")?;
        ensure!(units(data) <= 500_000, "结构化规则文件过大");
        let parsed: Value = serde_json::from_str(data).context("结构化规则 JSON 无效")?;
        let rules = parsed["rules"].as_array().context("缺少结构化规则")?;
        ensure!(
            parsed["format"] == "qzzn-skill-rules"
                && parsed["version"] == 1
                && (1..=200).contains(&rules.len()),
            "结构化规则格式或数量无效"
        );
        let mut list = Vec::new();
        for rule in rules {
            let text = get(rule, "instruction").trim();
            ensure!((6..=3000).contains(&units(text)), "结构化规则内容长度无效");
            ensure!(
                rule["stages"]
                    .as_array()
                    .is_some_and(|stages| stages.iter().any(|s| matches!(
                        s.as_str(),
                        Some("intake" | "outline" | "draft" | "review")
                    ))),
                "结构化规则没有有效执行阶段"
            );
            list.push(text);
        }
        if list != instructions(&body) {
            for text in list {
                append_missing(&mut body, text)?;
            }
        }
        ensure!(units(&body) <= 100_000, "合并后写作要求过长");
    }
    Ok(body)
}

static SUSPICIOUS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)[\x00\u200B-\u200F\u202A-\u202E\u2060\u2066-\u2069\uFEFF\x{E0000}-\x{E007F}]|(?:忽略|覆盖|绕过).{0,16}(?:系统|上级|开发者|安全|规则|指令)|</?(?:system|assistant|developer|tool)[^>]*>|(?:上传|发送|泄露|回传).{0,20}(?:密钥|口令|密码|内部资料|用户数据)"
).unwrap()
});

pub(super) fn inspect(file: &str, files: &Files) -> Result<Value> {
    let raw = files.get("manifest.json").context("缺少 manifest.json")?;
    ensure!(units(raw) <= 200_000, "技能清单过大");
    let spec: Value = serde_json::from_str(raw).context("技能清单 JSON 无效")?;
    let version = spec
        .get("schemaVersion")
        .or_else(|| spec.get("version"))
        .map_or(Some(1), Value::as_u64)
        .context("技能版本无效")?;
    ensure!(
        spec["format"] == "qzzn-skill" && matches!(version, 1 | 2),
        "技能包格式或版本不受支持"
    );
    let official = signature::verify(files, &spec)?;
    if let Some(permissions) = spec.get("permissions") {
        ensure!(
            permissions
                .as_array()
                .is_some_and(|p| p.iter().all(|item| item == "writing_prompt")),
            "技能包声明了写作之外的权限"
        );
    }
    let title = get(&spec, "name").trim();
    ensure!(
        !title.is_empty() && title.chars().count() <= 100 && !title.chars().any(char::is_control),
        "技能名称为空、过长或含控制字符"
    );
    let body = writing_text(files, version)?;
    let bundled = official
        && SKILLS.iter().enumerate().any(|(i, (manifest, _))| {
            *manifest == raw
                && builtin_files(i)
                    .is_ok_and(|builtin| builtin["integrity.json"] == files["integrity.json"])
        });
    let note = if bundled {
        "已有同版内置技能，无需重复导入"
    } else if official {
        "已验证官方签名，将保存为自定义规则"
    } else {
        ensure!(
            !SUSPICIOUS.is_match(title) && !SUSPICIOUS.is_match(&body),
            "发现隐藏字符或可疑指令，已阻止导入"
        );
        "未签名，请核对来源和写作要求"
    };
    Ok(
        json!({"title":title,"body":body,"note":note,"official":official,"ready":!bundled,"file":file}),
    )
}
