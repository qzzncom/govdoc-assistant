//! Byte ranges refer to the plain UTF-8 manuscript. No layout codes enter prompts,
//! citations, comment offsets, or exported plain text.
use super::*;
use serde::{Deserialize, Serialize};
use std::ops::Range;

pub(super) const SCHEMA:&str="
CREATE TABLE IF NOT EXISTS native_rich(version TEXT PRIMARY KEY REFERENCES draft_versions(id) ON DELETE CASCADE,data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS native_rich_recovery(task TEXT PRIMARY KEY REFERENCES native_recovery(task) ON DELETE CASCADE,data TEXT NOT NULL);";

pub const BOLD: u8 = 1;
pub const ITALIC: u8 = 2;
pub const UNDERLINE: u8 = 4;
pub const MARK: u8 = 8;

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Rich {
    pub spans: Vec<(Range<usize>, u8)>,
    pub tables: Vec<Range<usize>>,
    pub breaks: Vec<usize>,
}

impl Rich {
    pub fn value(&self) -> Value {
        if self.spans.is_empty() && self.tables.is_empty() && self.breaks.is_empty() {
            Value::Null
        } else {
            json!(self)
        }
    }
    pub fn style(&self, p: usize) -> u8 {
        self.spans
            .get(self.spans.partition_point(|(r, _)| r.end <= p))
            .filter(|(r, _)| r.contains(&p))
            .map_or(0, |x| x.1)
    }
    fn normalize(&mut self) {
        let mut merged: Vec<(Range<usize>, u8)> = vec![];
        for (r, s) in self.spans.drain(..) {
            if s == 0 || r.is_empty() {
                continue;
            }
            if let Some((prev, st)) = merged.last_mut()
                && prev.end == r.start
                && *st == s
            {
                prev.end = r.end;
            } else {
                merged.push((r, s))
            }
        }
        self.spans = merged;
    }
    /// Replace a selection's style or toggle one attribute, keeping the others.
    pub fn apply(&mut self, range: Range<usize>, style: u8, toggle: bool) {
        if range.is_empty() {
            return;
        }
        let clear = toggle && self.style(range.start) & style != 0;
        let mut spans = vec![];
        let mut cursor = range.start;
        let change = |s: u8| {
            if !toggle {
                style
            } else if clear {
                s & !style
            } else {
                s | style
            }
        };
        for (r, s) in self.spans.drain(..) {
            if r.end <= range.start || r.start >= range.end {
                spans.push((r, s));
                continue;
            }
            if r.start < range.start {
                spans.push((r.start..range.start, s))
            }
            if r.start > cursor {
                spans.push((cursor..r.start, change(0)))
            }
            cursor = r.end.min(range.end);
            spans.push((range.start.max(r.start)..cursor, change(s)));
            if r.end > range.end {
                spans.push((range.end..r.end, s))
            }
        }
        if cursor < range.end {
            spans.push((cursor..range.end, change(0)))
        }
        spans.sort_by_key(|x| x.0.start);
        self.spans = spans;
        self.normalize()
    }
    fn line_start(body: &str, n: usize) -> bool {
        n <= body.len() && (n == 0 || body.as_bytes()[n - 1] == b'\n')
    }
    fn valid_table(body: &str, r: &Range<usize>) -> bool {
        let Some(t) = body.get(r.clone()) else {
            return false;
        };
        if t.is_empty()
            || !Self::line_start(body, r.start)
            || (r.end != body.len() && body.as_bytes()[r.end] != b'\n')
        {
            return false;
        }
        let cols = t.split('\n').next().unwrap_or("").split('\t').count();
        (1..=64).contains(&cols) && t.split('\n').all(|line| line.split('\t').count() == cols)
    }
    fn valid(&self, body: &str) -> bool {
        self.spans.windows(2).all(|w| w[0].0.end <= w[1].0.start)
            && self
                .spans
                .iter()
                .all(|(r, s)| !r.is_empty() && *s <= 15 && body.get(r.clone()).is_some())
            && self.tables.windows(2).all(|w| w[0].end <= w[1].start)
            && self.tables.iter().all(|r| Self::valid_table(body, r))
            && self.breaks.windows(2).all(|w| w[0] < w[1])
            && self
                .breaks
                .iter()
                .all(|&n| n > 0 && Self::line_start(body, n))
    }
    // Shift ranges around a single edit. Insertions at run boundaries follow the
    // preceding character, except new paragraphs, which begin in normal type.
    fn shift(&mut self, a: usize, b: usize, c: usize, extend: bool) {
        let left = |p| {
            if p < a {
                p
            } else if p >= b {
                p - b + c
            } else {
                a
            }
        };
        let right = |p| {
            if p <= a {
                p
            } else if p >= b {
                p - b + c
            } else {
                c
            }
        };
        let mut mapped = Vec::with_capacity(self.spans.len() + 1);
        for (r, flags) in self.spans.drain(..) {
            let inherited = if a == b {
                r.start < a && a <= r.end && (a < r.end || extend)
            } else {
                r.contains(&a) && extend
            };
            if r.start < a {
                mapped.push((r.start..r.end.min(a), flags));
            }
            if inherited && c > a {
                mapped.push((a..c, flags));
            }
            if r.end > b {
                mapped.push((r.start.max(b) - b + c..r.end - b + c, flags));
            }
        }
        self.spans = mapped;
        self.normalize();
        for t in &mut self.tables {
            t.start = if t.start == a && extend {
                a
            } else {
                left(t.start)
            };
            t.end = if a == t.end && extend {
                c
            } else {
                right(t.end)
            };
        }
        for n in &mut self.breaks {
            if *n != a || !extend {
                *n = left(*n)
            }
        }
    }
    fn clean(&mut self, body: &str) {
        self.tables.retain(|r| Self::valid_table(body, r));
        self.breaks.retain(|&n| n > 0 && Self::line_start(body, n));
        self.breaks.dedup();
    }
    pub fn replace_all(&mut self, old: &str, new: &str, from: &str, to: &str) {
        if self == &Self::default() || from.is_empty() {
            return;
        }
        let entries = old.match_indices(from).map(|(i, _)| i).collect::<Vec<_>>();
        for at in entries.into_iter().rev() {
            self.shift(at, at + from.len(), at + to.len(), !to.contains('\n'));
        }
        self.clean(new);
    }
    pub fn edit(&mut self, old: &str, new: &str) {
        if old == new || *self == Self::default() {
            return;
        }
        let mut a = old
            .bytes()
            .zip(new.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        while !old.is_char_boundary(a) || !new.is_char_boundary(a) {
            a -= 1
        }
        let mut tail = old[a..]
            .bytes()
            .rev()
            .zip(new[a..].bytes().rev())
            .take_while(|(a, b)| a == b)
            .count();
        while !old.is_char_boundary(old.len() - tail) || !new.is_char_boundary(new.len() - tail) {
            tail -= 1
        }
        let end = new.len() - tail;
        self.shift(a, old.len() - tail, end, !new[a..end].contains('\n'));
        self.clean(new);
    }
}

pub(super) fn remap(data: &Value, old: &str, new: &str) -> Value {
    let Ok(mut rich) = serde_json::from_value::<Rich>(data.clone()) else {
        return Value::Null;
    };
    if old == new {
        return rich.value();
    }
    if old.len().max(new.len()) > 256 * 1024 {
        rich.edit(old, new);
        return rich.value();
    }
    // A review may accept multiple independent patches. Work backwards so all
    // old offsets refer to the original version.
    let diff = similar::TextDiff::configure()
        .timeout(std::time::Duration::from_millis(160))
        .diff_chars(old, new);
    let positions = |s: &str| {
        s.char_indices()
            .map(|(n, _)| n)
            .chain([s.len()])
            .collect::<Vec<_>>()
    };
    let (x, y) = (positions(old), positions(new));
    for op in diff.ops().iter().rev() {
        let (tag, before, after) = op.as_tag_tuple();
        if tag == similar::DiffTag::Equal {
            continue;
        }
        let a = x[before.start];
        let replacement = &new[y[after.start]..y[after.end]];
        rich.shift(
            a,
            x[before.end],
            a + replacement.len(),
            !replacement.contains('\n'),
        );
    }
    rich.clean(new);
    rich.value()
}

pub(super) fn checked(v: &Value, body: &str) -> Result<Value> {
    let parsed = if let Some(raw) = v.as_str() {
        serde_json::from_str(raw)?
    } else {
        v.clone()
    };
    if parsed.is_null() {
        return Ok(Value::Null);
    }
    let r: Rich = serde_json::from_value(parsed)?;
    ensure!(r.valid(body), "正文与格式位置不一致，请核对后保存");
    Ok(r.value())
}
pub(super) fn save(tx: &Connection, id: &str, data: &Value) -> Result<()> {
    if !data.is_null() {
        tx.execute(
            "INSERT INTO native_rich VALUES(?,?)",
            params![id, data.to_string()],
        )?;
    }
    Ok(())
}
pub(super) fn checkpoint(
    tx: &Connection,
    task: &str,
    base: &str,
    body: &str,
    input: &Value,
) -> Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO native_recovery VALUES(?,?,?)",
        params![task, base, body],
    )?;
    if let Some(styles) = input.get("rich") {
        let data = checked(styles, body)?;
        tx.execute(
            "INSERT INTO native_rich_recovery VALUES(?,?)",
            params![task, data.to_string()],
        )?;
    }
    Ok(())
}
impl Service {
    pub(super) fn rich_at(&self, id: &str) -> Result<Value> {
        let raw: Option<String> = self
            .db
            .query_row("SELECT data FROM native_rich WHERE version=?", [id], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(serde_json::from_str(raw.as_deref().unwrap_or("null"))?)
    }
    pub(super) fn recovery_rich(&self, task: &str) -> Result<Option<Value>> {
        let raw: Option<String> = self
            .db
            .query_row(
                "SELECT data FROM native_rich_recovery WHERE task=?",
                [task],
                |r| r.get(0),
            )
            .optional()?;
        Ok(raw.map(|v| serde_json::from_str(&v)).transpose()?)
    }
    pub(super) fn rich_for(&self, task: &str, v: &Value) -> Result<Value> {
        if let Some(data) = v.get("rich") {
            return checked(data, get(v, "content"));
        }
        let [_, old, id, _] = self.latest(task)?;
        let saved = self.rich_at(&id)?;
        Ok(if let Some(body) = v["content"].as_str() {
            remap(&saved, &old, body)
        } else {
            saved
        })
    }
}
mod xml;
pub(super) use xml::render_line;
#[cfg(test)]
mod tests;
