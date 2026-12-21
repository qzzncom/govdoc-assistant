use super::*;
use calamine::Reader;
use std::io::{Read, Write};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const LIMIT: u64 = 64 * 1024 * 1024;

#[derive(Clone, Copy)]
pub(super) struct Format {
    body_font: &'static str,
    body_size: u16,
    line_pt: u16,
    indent_chars: u16,
}

impl Default for Format {
    fn default() -> Self {
        Self {
            body_font: "仿宋",
            body_size: 16,
            line_pt: 28,
            indent_chars: 2,
        }
    }
}

impl Format {
    pub(super) fn is_present(values: &Value) -> bool {
        ["bodyFont", "bodySize", "linePt", "indentChars"]
            .into_iter()
            .any(|key| values.get(key).is_some())
    }

    pub(super) fn with_values(self, values: &Value) -> Result<Self> {
        let body_font = match values.get("bodyFont") {
            None => self.body_font,
            Some(value) => ["仿宋", "宋体", "楷体", "黑体"]
                .into_iter()
                .find(|font| value.as_str() == Some(*font))
                .context("正文使用仿宋、宋体、楷体或黑体")?,
        };
        let number = |key, label, choices: &[u16], default| match values.get(key) {
            None => Ok(default),
            Some(value) => value
                .as_str()
                .and_then(|text| text.parse::<u16>().ok())
                .filter(|number| choices.contains(number))
                .with_context(|| format!("{label}不受支持")),
        };
        Ok(Self {
            body_font,
            body_size: number(
                "bodySize",
                "正文字号",
                &[14, 15, 16, 18, 22],
                self.body_size,
            )?,
            line_pt: number("linePt", "行距", &[24, 28, 32, 36], self.line_pt)?,
            indent_chars: number("indentChars", "首行缩进", &[0, 2], self.indent_chars)?,
        })
    }

    pub(super) fn values(self) -> Value {
        json!({"bodyFont":self.body_font,"bodySize":self.body_size.to_string(),
            "linePt":self.line_pt.to_string(),"indentChars":self.indent_chars.to_string()})
    }
}

pub fn ext(p: &Path) -> String {
    p.extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}
pub fn supported(p: &Path) -> bool {
    matches!(
        ext(p).as_str(),
        "txt" | "md" | "markdown" | "csv" | "docx" | "pptx" | "xlsx" | "xls" | "ods" | "pdf"
    )
}
pub fn extract(p: &Path) -> Result<String> {
    ensure!(
        p.is_file() && p.metadata()?.len() <= LIMIT,
        "请选择 64 MiB 以内的文档"
    );
    let text = match ext(p).as_str() {
        "txt" | "md" | "markdown" | "csv" => fs::read_to_string(p)?,
        "pdf" => pdf_extract::extract_text(p)
            .map_err(|_| anyhow::anyhow!("PDF 文字提取失败，请先 OCR"))?,
        "xls" | "xlsx" | "ods" => {
            let mut book = calamine::open_workbook_auto(p)?;
            let mut text = String::new();
            for name in book.sheet_names() {
                text.push_str(&format!("\n{name}\n"));
                for row in book.worksheet_range(&name)?.rows() {
                    for cell in row {
                        text.push_str(&cell.to_string());
                        text.push('\t');
                    }
                    text.push('\n');
                    ensure!(text.len() < LIMIT as usize, "表格内容过大");
                }
            }
            text
        }
        "docx" | "pptx" => {
            let mut zip = ZipArchive::new(fs::File::open(p)?)?;
            let mut names = zip
                .file_names()
                .filter(|s| {
                    *s == "word/document.xml"
                        || (s.starts_with("ppt/slides/slide") && s.ends_with(".xml"))
                })
                .map(String::from)
                .collect::<Vec<_>>();
            names.sort_by_key(|s| {
                s.trim_start_matches("ppt/slides/slide")
                    .trim_end_matches(".xml")
                    .parse::<usize>()
                    .unwrap_or_default()
            });
            let mut text = String::new();
            let mut remaining = LIMIT;
            for name in names {
                let mut xml = String::new();
                zip.by_name(&name)?
                    .take(remaining + 1)
                    .read_to_string(&mut xml)?;
                remaining = remaining
                    .checked_sub(xml.len() as u64)
                    .context("文档解压后过大")?;
                let doc = roxmltree::Document::parse(&xml)?;
                for para in doc
                    .descendants()
                    .filter(|n| n.is_element() && n.tag_name().name() == "p")
                {
                    for node in para.descendants().filter(|n| n.is_element()) {
                        match node.tag_name().name() {
                            "t" => text.push_str(node.text().unwrap_or_default()),
                            "br" => text.push('\n'),
                            "tab" => text.push('\t'),
                            _ => {}
                        }
                    }
                    text.push('\n');
                }
            }
            text
        }
        _ => bail!("暂不支持该格式，请另存为 DOCX 或 UTF-8 文本"),
    };
    let text = text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    ensure!(!text.is_empty(), "没有提取到文字，请先进行 OCR 识别");
    ensure!(text.len() <= LIMIT as usize, "正文过大");
    Ok(text.into())
}
pub(super) fn escape(v: &str) -> String {
    v.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
#[cfg(test)]
pub fn xml(title: &str, body: &str) -> String {
    xml_with_format(title, body, Format::default())
}

#[cfg(test)]
pub(super) fn xml_with_format(title: &str, body: &str, format: Format) -> String {
    xml_with_details(title, body, format, &Value::Null, &Value::Null)
}

pub(super) fn xml_with_details(
    title: &str,
    body: &str,
    format: Format,
    official: &Value,
    rich: &Value,
) -> String {
    let mut s = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#,
    );
    official::before_body(&mut s, official);
    let title = title.trim();
    for (i, line) in std::iter::once(title)
        .chain(body.lines().skip(usize::from(
            body.lines().next().is_some_and(|line| line.trim() == title),
        )))
        .enumerate()
    {
        let visible = line.trim_start();
        let (align, font, size, line_pt, indent_chars) = if i == 0 {
            ("center", "方正小标宋简体", 22, 28, 0)
        } else if visible.starts_with(['一', '二', '三', '四', '五', '六', '七', '八', '九', '十'])
            && visible.chars().take(4).any(|c| c == '、')
        {
            ("both", "黑体", 16, 28, format.indent_chars)
        } else if line.ends_with(['：', ':']) {
            (
                "left",
                format.body_font,
                format.body_size,
                format.line_pt,
                0,
            )
        } else {
            (
                "both",
                format.body_font,
                format.body_size,
                format.line_pt,
                format.indent_chars,
            )
        };
        let indent_chars = if visible.len() < line.len() || visible.is_empty() {
            0
        } else {
            indent_chars
        };
        if i > 0
            && super::rich::render_line(
                &mut s,
                body,
                line,
                rich,
                font,
                size,
                line_pt,
                indent_chars,
                align,
            )
        {
            continue;
        }
        let indent = size * 20 * indent_chars;
        let line_twips = line_pt * 20;
        let size_half_points = size * 2;
        s.push_str(&format!(r#"<w:p><w:pPr><w:spacing w:line="{line_twips}" w:lineRule="exact"/><w:ind w:firstLine="{indent}" w:firstLineChars="{}"/><w:jc w:val="{align}"/></w:pPr>"#, indent_chars * 100));
        for (n, t) in line.split("**").enumerate() {
            let bold = if n % 2 == 1 { "<w:b/>" } else { "" };
            let text = escape(t).replace('\t', "</w:t><w:tab/><w:t xml:space=\"preserve\">");
            s.push_str(&format!(r#"<w:r><w:rPr><w:rFonts w:ascii="Times New Roman" w:eastAsia="{font}"/>{bold}<w:sz w:val="{size_half_points}"/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#));
        }
        s.push_str("</w:p>");
    }
    official::after_body(&mut s, official);
    s.push_str(r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="2098" w:right="1474" w:bottom="1984" w:left="1587" w:header="851" w:footer="992" w:gutter="0"/></w:sectPr></w:body></w:document>"#);
    s
}
#[cfg(test)]
pub(super) fn export(
    dir: &Path,
    title: &str,
    body: &str,
    format: &str,
    layout: Format,
) -> Result<PathBuf> {
    let document = (format == "docx")
        .then(|| xml_with_details(title, body, layout, &Value::Null, &Value::Null));
    export_file(dir, title, body, document.as_deref())
}

pub(super) fn export_snapshot(
    dir: &Path,
    title: &str,
    body: &str,
    format: &Value,
    official: &Value,
    rich: &Value,
) -> Result<PathBuf> {
    let layout = Format::default().with_values(format)?;
    let document = xml_with_details(title, body, layout, official, rich);
    export_file(dir, title, body, Some(&document))
}

pub(super) fn export_file(
    dir: &Path,
    title: &str,
    body: &str,
    document: Option<&str>,
) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let safe = cut(
        &title.replace(
            ['/', '\\', ':', '*', '?', '"', '<', '>', '|', '\n', '\r'],
            "_",
        ),
        55,
    );
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    if let Some(document) = document {
        let mut z = ZipWriter::new(&mut file);
        for (path, data) in [
            (
                "[Content_Types].xml",
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#,
            ),
            (
                "_rels/.rels",
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
            ),
            ("word/document.xml", document),
        ] {
            z.start_file(path, SimpleFileOptions::default())?;
            z.write_all(data.as_bytes())?;
        }
        z.finish()?;
    } else {
        file.write_all(body.as_bytes())?;
    }
    let extension = if document.is_some() { "docx" } else { "txt" };
    let target = dir.join(format!("{safe}-{}.{extension}", &uid()[..8]));
    file.persist_noclobber(&target)?;
    Ok(target)
}
