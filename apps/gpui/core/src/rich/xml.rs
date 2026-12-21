use super::*;
use documents::escape;
use std::fmt::Write;

fn array<'a>(data: &'a Value, key: &str) -> &'a [Value] {
    data[key].as_array().map(Vec::as_slice).unwrap_or_default()
}
fn n(v: &Value) -> usize {
    v.as_u64().unwrap_or_default() as usize
}

fn runs(out: &mut String, spans: &[Value], text: &str, start: usize, font: &str, size: u16) {
    let end = start + text.len();
    let mut at = start;
    let write_run = |out: &mut String, from: usize, to: usize, style: u8| {
        let Some(t) = text.get(from - start..to - start) else {
            return;
        };
        if t.is_empty() {
            return;
        }
        let _ = write!(
            out,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Times New Roman" w:eastAsia="{font}"/>"#
        );
        if style & BOLD != 0 {
            out.push_str("<w:b/>")
        }
        if style & ITALIC != 0 {
            out.push_str("<w:i/>")
        }
        let _ = write!(out, r#"<w:sz w:val="{}"/>"#, size * 2);
        if style & MARK != 0 {
            out.push_str(r#"<w:highlight w:val="yellow"/>"#)
        }
        if style & UNDERLINE != 0 {
            out.push_str(r#"<w:u w:val="single"/>"#)
        }
        let t = escape(t).replace('\t', "</w:t><w:tab/><w:t xml:space=\"preserve\">");
        let _ = write!(out, r#"</w:rPr><w:t xml:space="preserve">{t}</w:t></w:r>"#);
    };
    for span in &spans[spans.partition_point(|s| n(&s[0]["end"]) <= start)..] {
        let a = n(&span[0]["start"]).max(at);
        if a >= end {
            break;
        }
        let b = n(&span[0]["end"]).min(end);
        write_run(out, at, a, 0);
        write_run(out, a, b, n(&span[1]) as u8);
        at = b;
    }
    write_run(out, at, end, 0);
}

fn table(s: &mut String, text: &str, start: usize, spans: &[Value], font: &str, size: u16) {
    let columns = text.split('\n').next().unwrap_or("").split('\t').count();
    let width = 8845 / columns;
    s.push_str(r#"<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="pct"/><w:tblBorders>"#);
    for edge in ["top", "left", "bottom", "right", "insideH", "insideV"] {
        let _ = write!(s, r#"<w:{edge} w:val="single" w:sz="6" w:color="444444"/>"#);
    }
    s.push_str("</w:tblBorders></w:tblPr><w:tblGrid>");
    for _ in 0..columns {
        let _ = write!(s, r#"<w:gridCol w:w="{width}"/>"#);
    }
    s.push_str("</w:tblGrid>");
    let mut offset = start;
    for row in text.split('\n') {
        s.push_str("<w:tr>");
        for cell in row.split('\t') {
            let _ = write!(
                s,
                r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/></w:tcPr><w:p><w:pPr><w:spacing w:before="60" w:after="60"/></w:pPr>"#
            );
            runs(s, spans, cell, offset, font, size);
            offset += cell.len() + 1;
            s.push_str("</w:p></w:tc>");
        }
        s.push_str("</w:tr>");
    }
    s.push_str("</w:tbl>");
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_line(
    s: &mut String,
    body: &str,
    line: &str,
    data: &Value,
    font: &str,
    size: u16,
    line_pt: u16,
    indent_chars: u16,
    align: &str,
) -> bool {
    if data.is_null() {
        return false;
    }
    // The iterators in documents and template yield subslices of this exact body.
    let Some(start) = (line.as_ptr() as usize)
        .checked_sub(body.as_ptr() as usize)
        .filter(|&n| n <= body.len())
    else {
        return false;
    };
    let spans = array(data, "spans");
    let tables = array(data, "tables");
    let page = array(data, "breaks")
        .binary_search_by_key(&start, n)
        .is_ok();
    if let Some(t) = tables.get(tables.partition_point(|t| n(&t["end"]) < start)) {
        let a = n(&t["start"]);
        let b = n(&t["end"]);
        if a <= start
            && let Some(text) = body.get(a..b)
        {
            if start == a {
                if page {
                    s.push_str(r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#)
                }
                table(s, text, a, spans, font, size);
            }
            return true;
        }
    }
    if !page
        && spans
            .get(spans.partition_point(|r| n(&r[0]["end"]) <= start))
            .is_none_or(|r| n(&r[0]["start"]) >= start + line.len())
    {
        return false;
    }
    s.push_str("<w:p><w:pPr>");
    if page {
        s.push_str("<w:pageBreakBefore/>")
    }
    let _ = write!(
        s,
        r#"<w:spacing w:line="{}" w:lineRule="exact"/><w:ind w:firstLine="{}" w:firstLineChars="{}"/><w:jc w:val="{align}"/></w:pPr>"#,
        line_pt * 20,
        size * 20 * indent_chars,
        indent_chars * 100
    );
    runs(s, spans, line, start, font, size);
    s.push_str("</w:p>");
    true
}
