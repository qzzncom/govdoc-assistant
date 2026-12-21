//! Fill Word master parts in place and keep every other ZIP entry intact.
use super::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Write},
    ops::Range,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const MAIN: &str = "word/document.xml";
const MAX_PART: u64 = 16 * 1024 * 1024;
const MAX_PACKAGE: u64 = 64 * 1024 * 1024;

struct Fragment<'a> {
    raw: Range<usize>,
    offset: Range<usize>,
    text: &'a str,
}

fn rewrite(
    xml: &str,
    paragraph: Range<usize>,
    fragments: &[Fragment<'_>],
    replacements: &[(Range<usize>, String)],
) -> String {
    let mut output = String::new();
    let mut cursor = paragraph.start;
    for fragment in fragments {
        let mut text = String::new();
        let mut used = 0;
        for (range, replacement) in replacements.iter().filter(|(range, _)| {
            range.start < fragment.offset.end && range.end > fragment.offset.start
        }) {
            let start = range.start.max(fragment.offset.start) - fragment.offset.start;
            let end = range.end.min(fragment.offset.end) - fragment.offset.start;
            text.push_str(&fragment.text[used..start]);
            if range.start >= fragment.offset.start {
                text.push_str(replacement);
            }
            used = end;
        }
        if used == 0 {
            continue;
        }
        text.push_str(&fragment.text[used..]);
        output.push_str(&xml[cursor..fragment.raw.start]);
        output.push_str(&documents::escape(&text));
        cursor = fragment.raw.end;
    }
    output.push_str(&xml[cursor..paragraph.end]);
    output
}

fn fill(
    xml: &str,
    values: &[(&str, &str)],
    main: bool,
    missing: &mut BTreeSet<String>,
    rich: &Value,
) -> Result<String> {
    let doc = roxmltree::Document::parse(xml)?;
    let placeholder = regex::Regex::new(r"\{\{[A-Z][A-Z_0-9]*\}\}")?;
    let mut result = String::new();
    let mut cursor = 0;
    let mut has_body = false;
    for p in doc.descendants().filter(|n| n.has_tag_name((W, "p"))) {
        let range = p.range();
        if range.start < cursor {
            continue;
        }
        let mut line = String::new();
        let mut fragments = Vec::new();
        for run in p.descendants().filter(|n| {
            n.has_tag_name((W, "t")) && n.ancestors().find(|n| n.has_tag_name((W, "p"))) == Some(p)
        }) {
            if let Some(node) = run.first_child().filter(|n| n.is_text()) {
                let text = node.text().unwrap_or_default();
                let start = line.len();
                line.push_str(text);
                fragments.push(Fragment {
                    raw: node.range(),
                    offset: start..line.len(),
                    text,
                });
            }
        }
        let tokens: Vec<_> = placeholder.find_iter(&line).collect();
        if tokens.is_empty() {
            continue;
        }
        let value = |token| {
            values
                .iter()
                .find(|(key, _)| *key == token)
                .map(|(_, value)| *value)
        };
        result.push_str(&xml[cursor..range.start]);
        if let Some(body) = tokens.iter().find(|token| token.as_str() == "{{BODY}}") {
            ensure!(
                main && !has_body && line.trim() == "{{BODY}}",
                "请将 {{{{BODY}}}} 正文占位符在正文中单独放一段"
            );
            has_body = true;
            let text = value(body.as_str()).context("未提供母版正文")?;
            for paragraph in text.split('\n') {
                let paragraph = paragraph.trim_end_matches('\r');
                if let Some(styled) = styled_body(xml, p, text, paragraph, rich)? {
                    result.push_str(&styled);
                    continue;
                }
                result.push_str(&rewrite(
                    xml,
                    range.clone(),
                    &fragments,
                    &[(body.range(), paragraph.to_owned())],
                ));
            }
        } else if tokens.len() == 1 && line.trim() == tokens[0].as_str() {
            let token = tokens[0];
            let text = value(token.as_str());
            if text.is_none_or(|text| text.trim().is_empty()) {
                missing.insert(token.as_str().to_owned());
            }
            for line in text.unwrap_or_else(|| token.as_str()).split('\n') {
                result.push_str(&rewrite(
                    xml,
                    range.clone(),
                    &fragments,
                    &[(token.range(), line.trim_end_matches('\r').to_owned())],
                ));
            }
        } else {
            let replacements = tokens
                .iter()
                .filter_map(|token| {
                    let text = value(token.as_str());
                    if text.is_none_or(|text| text.trim().is_empty()) {
                        missing.insert(token.as_str().to_owned());
                    }
                    text.map(|text| (token.range(), text.lines().collect::<Vec<_>>().join(" ")))
                })
                .collect::<Vec<_>>();
            result.push_str(&rewrite(xml, range.clone(), &fragments, &replacements));
        }
        cursor = range.end;
    }
    ensure!(
        !main || has_body,
        "模板需包含独立的 {{{{BODY}}}} 正文占位符"
    );
    result.push_str(&xml[cursor..]);
    roxmltree::Document::parse(&result).context("生成的模板文档格式无效")?;
    Ok(result)
}

fn styled_body(
    xml: &str,
    master: roxmltree::Node<'_, '_>,
    body: &str,
    line: &str,
    rich: &Value,
) -> Result<Option<String>> {
    let get = |tag, attr| {
        master
            .descendants()
            .find(|n| n.has_tag_name((W, tag)))
            .and_then(|n| n.attribute((W, attr)))
    };
    let font =
        documents::escape(get("rFonts", "eastAsia").unwrap_or("仿宋")).replace('"', "&quot;");
    let points = |tag, attr, divisor: u16, default: u16| {
        get(tag, attr)
            .and_then(|value| value.parse::<u16>().ok())
            .map_or(default, |n| (n / divisor).clamp(8, 72))
    };
    let mut generated = String::new();
    if !super::rich::render_line(
        &mut generated,
        body,
        line,
        rich,
        &font,
        points("sz", "val", 2, 16),
        points("spacing", "line", 20, 28),
        0,
        "left",
    ) {
        return Ok(None);
    }
    let wrapper = format!(r#"<w:body xmlns:w="{W}">{generated}</w:body>"#);
    let doc = roxmltree::Document::parse(&wrapper).context("生成的富文本母版正文无效")?;
    let mut output = String::new();
    let props = master.children().find(|n| n.has_tag_name((W, "pPr")));
    let run_props = master.descendants().find(|n| {
        n.has_tag_name((W, "rPr"))
            && n.parent()
                .is_some_and(|parent| parent.has_tag_name((W, "r")))
    });
    for element in doc
        .root_element()
        .children()
        .filter(roxmltree::Node::is_element)
    {
        if element.has_tag_name((W, "tbl"))
            || element
                .descendants()
                .any(|n| n.has_tag_name((W, "br")) && n.attribute((W, "type")) == Some("page"))
        {
            let raw = &wrapper[element.range()];
            let end = raw.find('>').context("生成的 Word 部件无效")?;
            output.push_str(&format!(r#"{} xmlns:w="{W}"{}"#, &raw[..end], &raw[end..]));
            continue;
        }
        output.push_str(&format!(r#"<w:p xmlns:w="{W}">"#));
        let page_break = element
            .descendants()
            .any(|n| n.has_tag_name((W, "pageBreakBefore")));
        if let Some(props) = props {
            if !page_break {
                output.push_str(&xml[props.range()]);
            } else {
                output.push_str("<w:pPr>");
                let mut children = props
                    .children()
                    .filter(roxmltree::Node::is_element)
                    .peekable();
                while children.peek().is_some_and(|n| {
                    ["pStyle", "keepNext", "keepLines"]
                        .iter()
                        .any(|tag| n.has_tag_name((W, *tag)))
                }) {
                    output.push_str(&xml[children.next().unwrap().range()]);
                }
                output.push_str("<w:pageBreakBefore/>");
                for child in children.filter(|n| !n.has_tag_name((W, "pageBreakBefore"))) {
                    output.push_str(&xml[child.range()]);
                }
                output.push_str("</w:pPr>");
            }
        } else if page_break {
            output.push_str("<w:pPr><w:pageBreakBefore/></w:pPr>");
        }
        for run in element.children().filter(|n| n.has_tag_name((W, "r"))) {
            let generated_props = run.children().find(|n| n.has_tag_name((W, "rPr")));
            let overrides: Vec<_> = generated_props
                .into_iter()
                .flat_map(|n| n.children())
                .filter(|n| {
                    n.is_element() && !n.has_tag_name((W, "rFonts")) && !n.has_tag_name((W, "sz"))
                })
                .collect();
            output.push_str("<w:r><w:rPr>");
            if let Some(props) = run_props {
                for attr in props.children().filter(roxmltree::Node::is_element) {
                    if !overrides.iter().any(|n| n.tag_name() == attr.tag_name()) {
                        output.push_str(&xml[attr.range()]);
                    }
                }
            }
            for child in overrides {
                output.push_str(&wrapper[child.range()]);
            }
            output.push_str("</w:rPr>");
            for child in run
                .children()
                .filter(|n| n.is_element() && !n.has_tag_name((W, "rPr")))
            {
                output.push_str(&wrapper[child.range()]);
            }
            output.push_str("</w:r>");
        }
        output.push_str("</w:p>");
    }
    Ok(Some(output))
}

pub(super) struct Master {
    files: ZipArchive<fs::File>,
    changes: BTreeMap<String, String>,
    decor: BTreeMap<String, String>,
    styles: String,
    missing: BTreeSet<String>,
}

impl Master {
    pub(super) fn open(source: &Path, values: &[(&str, &str)], rich: &Value) -> Result<Self> {
        ensure!(
            documents::ext(source) == "docx" && source.metadata()?.len() <= MAX_PACKAGE,
            "请选择 64 MiB 以内的 DOCX 母版"
        );
        let mut files = ZipArchive::new(fs::File::open(source)?)?;
        let mut names = BTreeSet::new();
        for index in 0..files.len() {
            let entry = files.by_index(index)?;
            ensure!(
                entry.enclosed_name().is_some() && names.insert(entry.name().to_owned()),
                "母版含无效路径或重名部件"
            );
        }
        let mut missing = BTreeSet::new();
        let raw = read_part(&mut files, MAIN)?;
        let document = fill(&raw, values, true, &mut missing, rich)?;
        let mut changes = BTreeMap::from([(MAIN.to_owned(), document)]);
        let mut decor = BTreeMap::new();
        let doc = roxmltree::Document::parse(&raw)?;
        let relationships = "word/_rels/document.xml.rels";
        let references = || {
            doc.descendants().filter(|node| {
                node.has_tag_name((W, "headerReference"))
                    || node.has_tag_name((W, "footerReference"))
            })
        };
        ensure!(
            names.contains(relationships) || references().next().is_none(),
            "母版缺少页眉页脚部件关系"
        );
        let enabled = |node: roxmltree::Node<'_, '_>| {
            !matches!(node.attribute((W, "val")), Some("0" | "false" | "off"))
        };
        let first_page = doc
            .descendants()
            .find(|node| node.has_tag_name((W, "sectPr")))
            .and_then(|section| {
                section
                    .children()
                    .find(|node| node.has_tag_name((W, "titlePg")))
            })
            .is_some_and(enabled);
        let settings = if names.contains("word/settings.xml") {
            read_part(&mut files, "word/settings.xml")?
        } else {
            String::new()
        };
        let even_pages = roxmltree::Document::parse(&settings)
            .ok()
            .is_some_and(|doc| {
                doc.descendants()
                    .find(|node| node.has_tag_name((W, "evenAndOddHeaders")))
                    .is_some_and(enabled)
            });
        if names.contains(relationships) {
            let raw_rel = read_part(&mut files, relationships)?;
            let rel = roxmltree::Document::parse(&raw_rel)?;
            let mut part_bytes = 0;
            for reference in references() {
                let kind = if reference.has_tag_name((W, "headerReference")) {
                    "header"
                } else {
                    "footer"
                };
                let variant = reference.attribute((W, "type")).unwrap_or("default");
                ensure!(
                    matches!(variant, "default" | "first" | "even"),
                    "页眉页脚类型不受支持"
                );
                let id = reference
                    .attribute((R, "id"))
                    .context("母版缺少页眉页脚关系标识")?;
                let relationship = rel
                    .descendants()
                    .find(|n| n.has_tag_name("Relationship") && n.attribute("Id") == Some(id))
                    .context("母版的页眉页脚部件关系不存在")?;
                ensure!(
                    relationship.attribute("TargetMode") != Some("External")
                        && relationship
                            .attribute("Type")
                            .is_some_and(|t| t.ends_with(&format!("/{kind}"))),
                    "母版的页眉页脚关系无效"
                );
                let target = part_path(
                    relationship
                        .attribute("Target")
                        .context("页眉页脚缺少文件路径")?,
                )?;
                if !changes.contains_key(&target) {
                    let raw_part = read_part(&mut files, &target)?;
                    part_bytes += raw_part.len();
                    ensure!(part_bytes <= MAX_PART as usize, "母版页眉页脚内容过大");
                    changes.insert(
                        target.clone(),
                        fill(&raw_part, values, false, &mut missing, &Value::Null)?,
                    );
                }
                // Preview the first defined variant, matching the opening section.
                if variant == "default"
                    || (variant == "first" && first_page)
                    || (variant == "even" && even_pages)
                {
                    decor.entry(format!("{kind}/{variant}")).or_insert(target);
                }
            }
        }
        let styles = if names.contains("word/styles.xml") {
            read_part(&mut files, "word/styles.xml")?
        } else {
            String::new()
        };
        Ok(Self {
            files,
            changes,
            decor,
            styles,
            missing,
        })
    }

    pub(super) fn preview(&self) -> String {
        let decor: BTreeMap<_, _> = self
            .decor
            .iter()
            .map(|(kind, path)| (kind, &self.changes[path]))
            .collect();
        json!({"document":self.changes[MAIN],"decor":decor,"styles":self.styles}).to_string()
    }

    pub(super) fn warning(&self) -> String {
        if self.missing.is_empty() {
            return String::new();
        }
        format!(
            "母版有未填占位符：{}",
            self.missing
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join("、")
        )
    }

    pub(super) fn export(mut self, dir: &Path) -> Result<PathBuf> {
        let mut dest = tempfile::NamedTempFile::new_in(dir)?;
        let mut writer = ZipWriter::new(&mut dest);
        for index in 0..self.files.len() {
            let entry = self.files.by_index(index)?;
            if let Some(xml) = self.changes.get(entry.name()) {
                writer.start_file(entry.name(), SimpleFileOptions::default())?;
                writer.write_all(xml.as_bytes())?;
            } else {
                writer.raw_copy_file(entry)?;
            }
        }
        writer.finish()?;
        let path = dir.join(format!("套版公文-{}.docx", &uid()[..8]));
        dest.persist_noclobber(&path)?;
        Ok(path)
    }
}

fn read_part(files: &mut ZipArchive<fs::File>, name: &str) -> Result<String> {
    let entry = files
        .by_name(name)
        .with_context(|| format!("无效的 Word 母版，缺少部件 {name}"))?;
    ensure!(entry.size() <= MAX_PART, "母版部件过大");
    let mut xml = String::new();
    entry.take(MAX_PART + 1).read_to_string(&mut xml)?;
    ensure!(xml.len() <= MAX_PART as usize, "母版部件解压后过大");
    Ok(xml)
}

fn part_path(target: &str) -> Result<String> {
    ensure!(
        !target.is_empty() && !target.contains(['\\', ':', '?', '#']),
        "母版部件路径无效"
    );
    let mut parts = if target.starts_with('/') {
        vec![]
    } else {
        vec!["word"]
    };
    for part in target
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
    {
        if part == ".." {
            ensure!(parts.pop().is_some(), "母版部件路径超出文档范围");
        } else {
            parts.push(part);
        }
    }
    ensure!(!parts.is_empty(), "母版部件路径无效");
    Ok(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_runs_and_xml_escaping() -> Result<()> {
        let raw = documents::xml("{{TITLE}}", "{{BO**DY**}}");
        let out = fill(
            &raw,
            &[("{{TITLE}}", "A & B"), ("{{BODY}}", "第一段\n<第二段>")],
            true,
            &mut BTreeSet::new(),
            &Value::Null,
        )?;
        assert!(out.contains("A &amp; B"));
        assert!(out.contains("&lt;第二段&gt;"));
        assert_eq!(out.matches("<w:p>").count(), 3);
        Ok(())
    }

    #[test]
    fn master_preview_and_export_share_filled_parts_and_report_missing_fields() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let source = tmp.path().join("母版.docx");
        let mut zip = ZipWriter::new(fs::File::create(&source)?);
        let main = format!(
            r#"<w:document xmlns:w="{W}" xmlns:r="{R}"><w:body>
            <w:p><w:pPr><w:pStyle w:val="BodyStyle"/></w:pPr><w:r><w:t>{{{{BODY}}}}</w:t></w:r></w:p>
            <w:sectPr><w:headerReference w:type="default" r:id="h"/><w:footerReference w:type="default" r:id="f"/></w:sectPr>
            </w:body></w:document>"#
        );
        let relationships = format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
            <Relationship Id="h" Type="{R}/header" Target="header1.xml"/>
            <Relationship Id="f" Type="{R}/footer" Target="footer1.xml"/></Relationships>"#
        );
        let header = format!(
            r#"<w:hdr xmlns:w="{W}"><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>机关：</w:t></w:r><w:r><w:t>{{{{HEAD</w:t></w:r><w:r><w:t>ER}}}}</w:t></w:r></w:p></w:hdr>"#
        );
        let footer = format!(
            r#"<w:ftr xmlns:w="{W}"><w:p><w:r><w:t>签发人 {{{{SIGNER}}}}</w:t></w:r></w:p></w:ftr>"#
        );
        let styles =
            format!(r#"<w:styles xmlns:w="{W}"><w:style w:styleId="BodyStyle"/></w:styles>"#);
        for (path, content) in [
            (MAIN, main.as_str()),
            ("word/_rels/document.xml.rels", &relationships),
            ("word/header1.xml", &header),
            ("word/footer1.xml", &footer),
            ("word/styles.xml", &styles),
            ("unchanged.bin", "preserved"),
        ] {
            zip.start_file(path, SimpleFileOptions::default())?;
            zip.write_all(content.as_bytes())?;
        }
        zip.finish()?;
        let original = fs::read(&source)?;
        let master = Master::open(
            &source,
            &[
                ("{{BODY}}", "甲段\n乙段"),
                ("{{HEADER}}", "测试 & 单位"),
                ("{{SIGNER}}", ""),
            ],
            &Value::Null,
        )?;
        assert!(master.warning().contains("{{SIGNER}}"));
        let preview: Value = serde_json::from_str(&master.preview())?;
        assert_eq!(preview["styles"], styles);
        let preview_header = get(&preview["decor"], "header/default");
        assert!(preview_header.contains("<w:b/></w:rPr><w:t>机关："));
        assert!(preview_header.contains("测试 &amp; 单位"));
        let exported = master.export(tmp.path())?;
        let mut zip = ZipArchive::new(fs::File::open(exported)?)?;
        for (part, expected) in [
            (MAIN, get(&preview, "document")),
            ("word/header1.xml", preview_header),
            ("word/footer1.xml", get(&preview["decor"], "footer/default")),
            ("word/styles.xml", &styles),
            ("unchanged.bin", "preserved"),
        ] {
            assert_eq!(read_part(&mut zip, part)?, expected);
        }
        assert_eq!(fs::read(&source)?, original);
        Ok(())
    }

    #[test]
    fn rich_body_keeps_the_master_style_and_word_structures() -> Result<()> {
        let xml = format!(
            r#"<w:document xmlns:w="{W}"><w:body>
            <w:p><w:pPr><w:pStyle w:val="BodyStyle"/></w:pPr>
            <w:r><w:rPr><w:rFonts w:eastAsia="宋体"/><w:sz w:val="36"/></w:rPr><w:t>{{{{BODY}}}}</w:t></w:r></w:p>
            </w:body></w:document>"#
        );
        let text = "加粗甲\n甲\t乙\n丙\t丁\n次页";
        let table_start = "加粗甲\n".len();
        let table_end = "加粗甲\n甲\t乙\n丙\t丁".len();
        let rich = json!({"spans":[[{"start":0,"end":"加粗".len()},1]],
            "tables":[{"start":table_start,"end":table_end}],"breaks":[table_end+1]});
        let document = fill(
            &xml,
            &[("{{BODY}}", text)],
            true,
            &mut BTreeSet::new(),
            &rich,
        )?;
        assert!(document.contains("w:val=\"BodyStyle\""));
        assert!(document.contains("w:eastAsia=\"宋体\""));
        assert!(document.contains("<w:b/>"));
        assert!(document.contains("<w:tbl"));
        assert!(document.contains("<w:pageBreakBefore/>"));
        assert_eq!(document.matches("丙").count(), 1);
        Ok(())
    }
}
