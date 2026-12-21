use super::*;

pub(super) const FIELDS: [(&str, &str, &str); 7] = [
    ("officialHeader", "红头机关标识", "field"),
    ("officialCode", "发文字号", "field"),
    ("officialSigner", "签发人", "field"),
    ("officialAttachments", "附件说明（每行一项）", "long"),
    ("issuer", "发文单位（落款）", "field"),
    ("date", "成文日期", "field"),
    ("officialImprint", "版记（每行一项）", "long"),
];

pub(super) fn merge(base: &Value, values: &Value) -> Result<Value> {
    let mut info = json!({});
    for (key, label, _) in FIELDS {
        let text = match values.get(key) {
            Some(value) => value.as_str().with_context(|| format!("{label}格式无效"))?,
            None => get(base, key),
        };
        info[key] = json!(text.trim());
    }
    Ok(info)
}

impl Service {
    pub(super) fn official_for(&self, task: &str, values: &Value) -> Result<Value> {
        let saved = self.setting(&format!("official/{task}"))?;
        let saved = serde_json::from_str(&saved).unwrap_or(Value::Null);
        merge(&saved, values)
    }
}

fn paragraph(
    out: &mut String,
    text: &str,
    align: &str,
    size: u16,
    color: &str,
    top: bool,
    bottom: bool,
) {
    let font = if color.is_empty() {
        "仿宋"
    } else {
        "方正小标宋简体"
    };
    let ink = if color.is_empty() { "202832" } else { color };
    let size = size * 2;
    let border_color = if color == "C7272D" { color } else { "242424" };
    let border = |side| {
        format!(r#"<w:{side} w:val="single" w:sz="8" w:space="5" w:color="{border_color}"/>"#)
    };
    let borders = if top || bottom {
        format!(
            "<w:pBdr>{}{}</w:pBdr>",
            if top { border("top") } else { String::new() },
            if bottom {
                border("bottom")
            } else {
                String::new()
            }
        )
    } else {
        String::new()
    };
    out.push_str(&format!(
        r#"<w:p><w:pPr>{borders}<w:spacing w:line="560" w:lineRule="exact"/><w:jc w:val="{align}"/></w:pPr><w:r><w:rPr><w:rFonts w:eastAsia="{font}"/><w:color w:val="{ink}"/><w:sz w:val="{size}"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        documents::escape(text)
    ));
}

pub(super) fn before_body(out: &mut String, info: &Value) {
    let header = get(info, "officialHeader");
    let code = get(info, "officialCode");
    let signer = get(info, "officialSigner");
    if !header.is_empty() {
        paragraph(out, header, "center", 24, "C7272D", false, false);
    }
    if !code.is_empty() {
        paragraph(out, code, "center", 16, "", false, false);
    }
    if !signer.is_empty() {
        paragraph(
            out,
            &format!("签发人：{signer}"),
            "right",
            16,
            "",
            false,
            false,
        );
    }
    if !header.is_empty() {
        paragraph(out, "", "left", 12, "C7272D", false, true);
    }
}

pub(super) fn after_body(out: &mut String, info: &Value) {
    let mut attachments = get(info, "officialAttachments")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .peekable();
    if let Some(first) = attachments.next() {
        if attachments.peek().is_some() {
            paragraph(
                out,
                &format!("附件：1. {first}"),
                "left",
                16,
                "",
                false,
                false,
            );
            for (i, text) in attachments.enumerate() {
                paragraph(
                    out,
                    &format!("　　　{}. {text}", i + 2),
                    "left",
                    16,
                    "",
                    false,
                    false,
                );
            }
        } else {
            paragraph(out, &format!("附件：{first}"), "left", 16, "", false, false);
        }
    }
    for key in ["issuer", "date"] {
        let text = get(info, key);
        if !text.is_empty() {
            paragraph(out, text, "right", 16, "", false, false);
        }
    }
    let mut imprint = get(info, "officialImprint")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .peekable();
    let mut first = true;
    while let Some(text) = imprint.next() {
        paragraph(out, text, "left", 14, "", first, imprint.peek().is_none());
        first = false;
    }
}
