//! Decisions are scoped to one outbound request, including each DSH turn.
//! Raw values live only in the worker and a transient, in-process review panel.
use super::*;
use regex::Regex;
use std::{
    sync::{LazyLock, mpsc},
    time::Duration,
};

pub struct ReviewItem {
    pub original: String,
    pub substitute: String,
    pub effect: &'static str,
    pub category: &'static str,
    pub occurrences: usize,
}
pub struct Outgoing {
    pub destination: String,
    pub stage: String,
    pub audio: bool,
    pub items: Vec<ReviewItem>,
    pub preview: String,
}
pub type Decisions = mpsc::Sender<Option<Vec<bool>>>;
pub(super) type Gate = Box<dyn Fn(Outgoing, Decisions) + Send>;

static PRIVATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[a-zA-Z0-9_.+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}|[0-9]{17}[0-9Xx]|1[3-9][0-9]{9}")
        .unwrap()
});
static TOKEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"【隐去-[0-9a-f]{8}】").unwrap());

fn token_for(text: &str, value: &str, pairs: &mut Vec<(String, String)>) -> String {
    if let Some((token, _)) = pairs.iter().find(|(_, v)| v == value) {
        return token.clone();
    }
    loop {
        let token = format!("【隐去-{}】", &uid()[..8]);
        if !text.contains(&token) && !pairs.iter().any(|(k, _)| k == &token) {
            pairs.push((token.clone(), value.into()));
            return token;
        }
    }
}

pub(super) fn sanitize(text: &str, words: &str, pairs: &mut Vec<(String, String)>) -> String {
    // Merge overlaps in the original text. Never run literal replacements on a
    // generated token or expose the tail of a phone number matched by two rules.
    let mut ranges = PRIVATE
        .find_iter(text)
        .map(|m| m.range())
        .collect::<Vec<_>>();
    for word in words.lines().map(str::trim).filter(|w| !w.is_empty()) {
        ranges.extend(text.match_indices(word).map(|(a, _)| a..a + word.len()));
    }
    if ranges.is_empty() {
        return text.into();
    }
    let protected = TOKEN
        .find_iter(text)
        .filter(|m| pairs.iter().any(|(k, _)| k == m.as_str()))
        .map(|m| m.range())
        .collect::<Vec<_>>();
    ranges.sort_unstable_by_key(|r| r.start);
    let mut merged: Vec<std::ops::Range<usize>> = Vec::new();
    let mut i = 0;
    for r in ranges {
        while i < protected.len() && protected[i].end <= r.start {
            i += 1;
        }
        if i < protected.len() && protected[i].start < r.end {
            continue;
        }
        if let Some(prev) = merged.last_mut().filter(|prev| prev.end > r.start) {
            prev.end = prev.end.max(r.end);
        } else {
            merged.push(r);
        }
    }
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for r in merged {
        out.push_str(&text[from..r.start]);
        from = r.end;
        out.push_str(&token_for(text, &text[r], pairs));
    }
    out.push_str(&text[from..]);
    out
}

fn classify(value: &str) -> (&'static str, &'static str) {
    if value.contains('@') {
        ("邮箱", "替换后无法检查邮箱拼写或域名，请核对回填地址。")
    } else if value.len() == 18 && PRIVATE.is_match(value) {
        ("疑似身份证号", "替换后无法核对证件号与人员信息是否一致。")
    } else if value.len() == 11 && PRIVATE.is_match(value) {
        ("疑似手机号", "替换后无法检查号码格式和归属，请复核联系人。")
    } else if [
        "公司",
        "局",
        "政府",
        "办公室",
        "委",
        "中心",
        "院",
        "厅",
        "单位",
        "学校",
        "部",
    ]
    .iter()
    .any(|end| value.ends_with(end))
    {
        (
            "单位或机构",
            "替换可能影响单位简称、主送关系、职责判断和落款。",
        )
    } else if value.chars().any(|c| c.is_ascii_digit()) {
        ("含数字的词条", "替换可能影响日期、金额、编号或数量的核对。")
    } else {
        (
            "脱敏词",
            "替换可能影响人名、职务、专有名词或上下文指代，请复核称谓和语义。",
        )
    }
}

// Tool results and function arguments can themselves be JSON strings. Visit
// their values and re-encode with serde so an allowed quote cannot alter JSON.
fn visit(
    value: &mut Value,
    nested: bool,
    f: &mut impl FnMut(&str) -> Result<String>,
) -> Result<()> {
    match value {
        Value::String(s) => {
            if !nested
                && s.trim_start().starts_with(['{', '['])
                && let Ok(mut document @ (Value::Object(_) | Value::Array(_))) =
                    serde_json::from_str::<Value>(s)
            {
                visit(&mut document, true, f)?;
                *s = serde_json::to_string(&document)?;
            } else {
                *s = f(s)?;
            }
        }
        Value::Array(a) => {
            for x in a {
                visit(x, nested, f)?;
            }
        }
        Value::Object(o) => {
            for (k, x) in o {
                if nested || !matches!(k.as_str(), "id" | "type" | "role" | "tool_call_id" | "name")
                {
                    visit(x, nested, f)?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

impl Service {
    pub fn set_review(&mut self, callback: impl Fn(Outgoing, Decisions) + Send + 'static) {
        self.gate = Some(Box::new(callback));
    }
    pub(super) fn decisions(&self, review: Outgoing) -> Result<Vec<bool>> {
        self.check()?;
        let count = review.items.len();
        let callback = self.gate.as_ref().context("未能打开核对清单，已终止发送")?;
        let (tx, rx) = mpsc::channel();
        callback(review, tx);
        loop {
            self.check()?;
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(Some(v)) if v.len() == count => {
                    self.check()?;
                    return Ok(v);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                _ => bail!("已终止发送。本次请求未发出，后续步骤已停止。"),
            }
        }
    }
    pub(super) fn review_messages(
        &self,
        messages: &mut Value,
        destination: String,
        stage: &str,
        words: &str,
        pairs: &mut Vec<(String, String)>,
        external: bool,
    ) -> Result<()> {
        if external {
            ensure!(self.setting("external")? == "on", "当前仅允许本机处理");
        }
        let mut preview = String::new();
        let mut occurrences = HashMap::<String, usize>::new();
        visit(messages, false, &mut |text| {
            if external {
                ensure!(!model::restricted(text), "当前请求出现受限标记，已停止外发");
            }
            let safe = sanitize(text, words, pairs);
            for token in TOKEN.find_iter(&safe) {
                *occurrences.entry(token.as_str().to_owned()).or_default() += 1;
            }
            if !safe.is_empty() {
                preview.push_str(&safe);
                preview.push_str("\n\n");
            }
            Ok(safe)
        })?;
        let items = pairs
            .iter()
            .filter_map(|(token, original)| {
                let count = *occurrences.get(token)?;
                let (category, effect) = classify(original);
                Some(ReviewItem {
                    original: original.clone(),
                    substitute: token.clone(),
                    effect,
                    category,
                    occurrences: count,
                })
            })
            .collect::<Vec<_>>();
        // The initial non-agent call already has a full-page preview. Even an
        // empty subsequent agent turn requires explicit confirmation.
        if items.is_empty() && !stage.starts_with("DSH ") {
            return Ok(());
        }
        let active = items
            .iter()
            .map(|i| i.substitute.as_str())
            .map(String::from)
            .collect::<Vec<_>>();
        let answers = self.decisions(Outgoing {
            destination,
            stage: stage.into(),
            audio: false,
            items,
            preview,
        })?;
        let permitted = active
            .into_iter()
            .zip(answers)
            .filter_map(|(key, allow)| allow.then_some(key))
            .collect::<std::collections::HashSet<_>>();
        let restore = pairs
            .iter()
            .filter(|(key, _)| permitted.contains(key))
            .map(|(key, val)| (key.as_str(), val.as_str()))
            .collect::<HashMap<_, _>>();
        visit(messages, false, &mut |text| {
            let text = TOKEN
                .replace_all(text, |m: &regex::Captures| {
                    restore.get(&m[0]).copied().unwrap_or(&m[0]).to_owned()
                })
                .into_owned();
            if external {
                ensure!(
                    !model::restricted(&text),
                    "当前请求出现受限标记，已停止外发"
                );
            }
            Ok(text)
        })?;
        self.check()
    }
}

#[cfg(test)]
mod tests;
