use super::*;
use regex::Regex;
use std::{collections::BTreeSet, ops::Range, sync::LazyLock};

static FACT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"[\p{Han}A-Za-z]{1,10}〔[0-9０-９]{4}〕[0-9０-９]+号|",
        r"待核实|待补充|待确认|待填写|[Xx×]{2,}|《[^》\n]{1,80}》|[\p{Han}]{2,6}(?:局长|书记|主任|市长|县长)|",
        r"“[^”\n]{1,80}\.(?i:docx?|wps|pdf|xlsx?|txt|md|pptx?|csv)”|",
        r"(?:[0-9０-９]{4}[\t 　]*年[\t 　]*)?[0-9０-９]{1,2}[\t 　]*月[\t 　]*[0-9０-９]{1,2}[\t 　]*日|",
        r"[0-9０-９]+(?:[.．][0-9０-９]+)?(?:[\t 　]*(?:平方公里|平方米|千米|公里|亿元|万元|人次|%|％|人|家|份|项|个|年|月|日|元|户|件|吨|套|批|条))?"
    )).expect("核查项表达式有效")
});
const MAX_CANDIDATES: usize = 8;
const CONTEXT: usize = 65;

pub(super) fn entry(source: &Value) -> String {
    format!("【{}】\n{}", get(source, "source"), get(source, "text"))
}

pub(super) fn excerpt(source: &Value, shown: &str) -> Value {
    let mut out = source.clone();
    let prefix = format!("【{}】\n", get(source, "source"));
    let body = shown.strip_prefix(&prefix).unwrap_or(shown);
    out["text"] = json!(body);
    out["body"] = out["text"].clone();
    out
}

pub(super) fn attachment(path: &Path, body: &str) -> Value {
    let title = path.file_name().unwrap_or_default().to_string_lossy();
    let hash = format!("{:x}", Sha256::digest(body.as_bytes()));
    json!({"kind":"attachment","title":title,"source":title,"path":path.to_string_lossy(),
        "location":"本次附件","fragment":hash,"hash":hash,"text":body})
}

pub(super) fn append(values: &mut Value, mut source: Value) {
    if let Some(fields) = source.as_object_mut() {
        for field in ["doc", "pos", "body", "excerpt"] {
            fields.remove(field);
        }
    }
    if !values["evidenceSources"].is_array() {
        values["evidenceSources"] = json!([]);
    }
    let sources = values["evidenceSources"].as_array_mut().unwrap();
    if !sources.contains(&source) {
        sources.push(source);
    }
}

pub(super) fn pack(v: &Value) -> Value {
    let references = get(v, "materials");
    let sources = v["evidenceSources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|source| !get(source, "text").is_empty() && references.contains(&entry(source)))
        .collect::<Vec<_>>();
    json!({"references":references,"sources":sources})
}

pub(super) fn source_ids(pack: &Value) -> Value {
    let ids = pack["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|source| get(source, "id"))
        .filter(|id| !id.is_empty())
        .collect::<BTreeSet<_>>();
    json!(ids)
}

pub(super) fn retain_selected(screen: &Value, data: &mut Value) {
    if let Some(sources) = screen["evidenceSources"].as_array() {
        data["evidenceSources"] = json!(sources);
    }
}

pub(super) fn internal(source: &Value) -> bool {
    matches!(get(source, "securityLevel"), "internal" | "confidential")
}

pub(super) fn contains_internal(data: &Value) -> bool {
    internal(data)
        || data["evidenceSources"]
            .as_array()
            .is_some_and(|sources| sources.iter().any(internal))
}

// Keep typed source snapshots separate from edited or legacy reference text.
fn sources(pack: &Value) -> Vec<Value> {
    let mut list = pack["sources"].as_array().cloned().unwrap_or_default();
    let mut inline = get(pack, "references").to_owned();
    for source in &list {
        // Preserve line offsets in the reference field for text without provenance.
        let saved = entry(source);
        let padding = "\n".repeat(saved.bytes().filter(|byte| *byte == b'\n').count());
        inline = inline.replacen(&saved, &padding, 1);
    }
    if !inline.trim().is_empty() {
        list.push(
            json!({"kind":"inline","title":"本次参考材料","location":"来源未记录","text":inline}),
        );
    }
    list
}

// Keep the issuing prefix, excluding common lead-in words (e.g. 根据国办发…).
fn fact_range(item: &regex::Match<'_>) -> Range<usize> {
    let mut range = item.range();
    if item.as_str().ends_with('号')
        && let Some((prefix, _)) = item.as_str().split_once('〔')
    {
        let lead = ["根据", "参照", "按照", "依据", "执行", "落实", "见", "按"]
            .iter()
            .filter_map(|word| prefix.rfind(word).map(|p| p + word.len()))
            .filter(|&p| p < prefix.len())
            .max()
            .unwrap_or(0);
        range.start += lead;
    }
    range
}

fn key(text: &str) -> String {
    let normalized: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| {
            if ('！'..='～').contains(&c) {
                char::from_u32(c as u32 - 0xfee0).unwrap()
            } else {
                c
            }
        })
        .collect();
    if let Some(name) = normalized
        .strip_prefix('“')
        .and_then(|name| name.strip_suffix('”'))
    {
        format!("《{name}》")
    } else if documents::supported(Path::new(&normalized)) {
        format!("《{normalized}》")
    } else {
        normalized
    }
}

fn title_keys(source: &Value) -> BTreeSet<String> {
    let title = get(source, "title");
    if title.is_empty() || source["kind"] == "inline" {
        return BTreeSet::new();
    }
    let stem = Path::new(title)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(title);
    [title, stem]
        .into_iter()
        .map(|title| key(&format!("《{}》", title.trim_matches(['《', '》']))))
        .collect()
}

#[derive(Default)]
struct Matches {
    total: usize,
    rows: Vec<Value>,
}

fn citation(source: &Value, line: &str, line_no: usize, range: Range<usize>, title: bool) -> Value {
    let left = line[..range.start]
        .char_indices()
        .rev()
        .nth(CONTEXT - 1)
        .map_or(0, |(i, _)| i);
    let right = range.end
        + line[range.end..]
            .char_indices()
            .nth(CONTEXT)
            .map_or(line.len() - range.end, |(i, _)| i);
    let column = line[..range.start].chars().count() + 1;
    let position = if title {
        format!("文件名称 · {}", get(source, "location"))
    } else if let (Some(first), Some(line)) =
        (source["firstColumn"].as_u64(), source["line"].as_u64())
    {
        format!(
            "提取文本第 {line} 行，第 {} 字",
            first as usize + column - 1
        )
    } else if source["kind"] == "inline" {
        format!("参考材料第 {line_no} 行，第 {column} 字")
    } else {
        format!(
            "{} · 摘录第 {line_no} 行，第 {column} 字",
            get(source, "location")
        )
    };
    json!({"title":source["title"],"path":source["path"],"sourceId":source["id"],
        "fragment":source["fragment"],"hash":source["hash"],"location":position,
        "excerpt":&line[left..right],"start":range.start-left,"end":range.end-left,
        "sourceExcerpt":if title { cut(get(source,"text"), 150) } else { String::new() },
        "prefix":left>0,"suffix":right<line.len(),"match":if title {"title"} else {"text"}})
}

fn match_sources(index: &mut HashMap<String, Matches>, sources: &[Value]) {
    for source in sources {
        for name in title_keys(source) {
            if let Some(group) = index.get_mut(&name) {
                group.total += 1;
                if group.rows.len() < MAX_CANDIDATES {
                    let title = get(source, "title");
                    group
                        .rows
                        .push(citation(source, title, 1, 0..title.len(), true));
                }
            }
        }
        for (number, line) in get(&source, "text").lines().enumerate() {
            for item in FACT.find_iter(line) {
                let range = fact_range(&item);
                let normalized = key(&line[range.clone()]);
                let numeric = normalized.trim_end_matches(|c: char| !c.is_ascii_digit());
                let mut terms = vec![normalized.as_str()];
                // A table cell can have its unit in the header. Match the whole
                // numeric token and show its unit in the excerpt, never substrings.
                if !normalized.ends_with(['年', '月', '日'])
                    && numeric.len() < normalized.len()
                    && !numeric.is_empty()
                    && numeric.chars().all(|c| c.is_ascii_digit() || c == '.')
                {
                    terms.push(numeric);
                }
                for expression in terms {
                    if let Some(group) = index.get_mut(expression) {
                        group.total += 1;
                        if group.rows.len() < MAX_CANDIDATES {
                            group.rows.push(citation(
                                source,
                                line,
                                number + 1,
                                range.clone(),
                                false,
                            ));
                        }
                    }
                }
            }
        }
    }
}

pub(super) fn proof(body: &str, pack: &Value, maximum: usize) -> Value {
    let sources = sources(pack);
    let mut names = sources
        .iter()
        .map(|source| get(source, "title"))
        .filter(|title| documents::supported(Path::new(title)))
        .map(regex::escape)
        .collect::<Vec<_>>();
    names.sort_by_key(|name| std::cmp::Reverse(name.len()));
    names.dedup();
    let facts = if names.is_empty() {
        None
    } else {
        Regex::new(&format!("{}|{}", names.join("|"), FACT.as_str())).ok()
    };
    let facts = facts.as_ref().unwrap_or(&FACT);
    let mut marks = Vec::new();
    let mut index = HashMap::<String, Matches>::new();
    let mut limited = false;
    'lines: for (line_no, line) in body.split('\n').enumerate() {
        for item in facts.find_iter(line) {
            if marks.len() >= maximum {
                limited = true;
                break 'lines;
            }
            let range = fact_range(&item);
            let text = &line[range.clone()];
            let category = match text.chars().next().unwrap() {
                '《' | '“' => "文件名称",
                _ if text.contains('〔') && text.ends_with('号') => "发文字号",
                _ if documents::supported(Path::new(text)) => "文件名称",
                '0'..='9' | '０'..='９' if text.ends_with(['年', '月', '日']) => "日期",
                '0'..='9' | '０'..='９' => "数值",
                '待' | 'X' | 'x' | '×' => "待补内容",
                _ => "姓名与职务",
            };
            if category != "待补内容" {
                index.entry(key(text)).or_default();
            }
            marks.push(json!({"label":text,"category":category,"line":line_no,"start":range.start,"end":range.end}));
        }
    }
    match_sources(&mut index, &sources);
    for mark in &mut marks {
        let group = index.get(&key(get(mark, "label")));
        let total = group.map_or(0, |group| group.total);
        mark["candidateCount"] = json!(total);
        mark["candidates"] = group.map_or_else(|| json!([]), |group| json!(group.rows));
        mark["hint"] = json!(if mark["category"] == "待补内容" {
            "请补充正式表述".to_owned()
        } else if total == 0 {
            "所附材料未找到对应依据".to_owned()
        } else {
            "材料中有相同表述，请核对上下文".to_owned()
        });
    }
    json!({"kind":"proof","body":body,"issues":marks,"limited":limited,"length":body.chars().count()})
}

#[cfg(test)]
mod tests;
