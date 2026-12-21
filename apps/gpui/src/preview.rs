use gpui_kit::{
    Div, FontStyle, FontWeight, HighlightStyle, StyledText, UnderlineStyle, div, prelude::*, px,
    rgb,
};
use roxmltree::Node;
use std::ops::Range;

// Map Word font names to installed screen fonts without changing the DOCX.
pub(crate) fn display_family(name: &str, cx: &gpui_kit::App) -> String {
    static FONTS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let fonts = FONTS.get_or_init(|| cx.text_system().all_font_names());
    let fallback = match name {
        "仿宋" => &[
            "FangSong",
            "FangSong_GB2312",
            "STFangsong",
            "STSong",
            "Songti SC",
            "Noto Serif CJK SC",
        ][..],
        "宋体" | "方正小标宋简体" => &["SimSun", "Songti SC", "Noto Serif CJK SC"][..],
        "黑体" => &["SimHei", "Heiti SC", "Noto Sans CJK SC"][..],
        "楷体" => &["KaiTi", "Kaiti SC", "STKaiti", "Noto Serif CJK SC"][..],
        _ => return name.to_owned(),
    };
    std::iter::once(name)
        .chain(fallback.iter().copied())
        .find(|candidate| fonts.iter().any(|f| f == candidate))
        .unwrap_or(name)
        .to_owned()
}
const WORD: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
fn property<'a>(n: Node<'a, 'a>, tag: &str, name: &str) -> Option<&'a str> {
    n.descendants()
        .find(|v| v.has_tag_name((WORD, tag)))?
        .attribute((WORD, name))
}
struct Paragraph {
    text: String,
    runs: Vec<(Range<usize>, HighlightStyle)>,
    family: String,
    size: f32,
    before: f32,
    after: f32,
    line: f32,
    indent: f32,
    align: String,
    top_rule: Option<u32>,
    bottom_rule: Option<u32>,
    page_before: bool,
}

impl Paragraph {
    fn lines(&self, width: f32) -> Vec<Range<usize>> {
        let mut lines = Vec::new();
        let mut start = 0;
        let mut used = 0.;
        let mut limit = (width - self.indent).max(1.);
        for (at, ch) in self.text.char_indices() {
            if matches!(ch, '\n' | '\u{000c}') {
                lines.push(start..at + 1);
                start = at + 1;
                used = 0.;
                limit = width;
                continue;
            }
            let glyph = self.size
                * match ch {
                    '\u{200c}' | '\u{200d}' | '\u{fe0e}' | '\u{fe0f}' | '\u{0300}'..='\u{036f}' => {
                        0.
                    }
                    ' ' | 'i' | 'l' | 'I' | '.' | ',' | '!' | '\'' => 0.35,
                    'm' | 'w' | 'M' | 'W' => 0.95,
                    ch if ch.is_ascii() => 0.65,
                    _ => 1.,
                };
            if at > start && glyph > 0. && used + glyph > limit {
                lines.push(start..at);
                start = at;
                used = 0.;
                limit = width;
            }
            used += glyph;
        }
        lines.push(start..self.text.len());
        lines
    }
}

struct Line<'a> {
    paragraph: &'a Paragraph,
    range: Range<usize>,
    first: bool,
    last: bool,
}

impl Line<'_> {
    fn render(&self, scale: f32, cx: &gpui_kit::App) -> Div {
        let p = self.paragraph;
        let text = p.text[self.range.clone()].trim_end_matches(['\n', '\u{000c}']);
        let end = self.range.start + text.len();
        let highlights = p
            .runs
            .iter()
            .filter_map(|(range, style)| {
                let start = range.start.max(self.range.start);
                let end = range.end.min(end);
                (start < end).then(|| {
                    (
                        (start - self.range.start)..(end - self.range.start),
                        style.clone(),
                    )
                })
            })
            .collect::<Vec<_>>();
        div()
            .text_size(px(p.size * scale))
            .font_family(display_family(&p.family, cx))
            .line_height(px(p.line * scale))
            .min_h(px(p.line * scale))
            .when(self.first, |d| {
                d.mt(px(p.before * scale)).pl(px(p.indent * scale))
            })
            .when(self.last, |d| d.mb(px(p.after * scale)))
            .when(p.align == "center", |d| d.text_center())
            .when(p.align == "right", |d| d.text_right())
            .when_some(self.first.then_some(p.top_rule).flatten(), |d, color| {
                d.border_t_1().border_color(rgb(color))
            })
            .when_some(self.last.then_some(p.bottom_rule).flatten(), |d, color| {
                d.border_b_1().border_color(rgb(color))
            })
            .child(StyledText::new(text.to_owned()).with_highlights(highlights))
    }
}

// Follow the paragraph's named style and its basedOn chain. Inline values take precedence.
fn style_chain<'a>(paragraph: Node<'a, 'a>, root: Option<Node<'a, 'a>>) -> Vec<Node<'a, 'a>> {
    let Some(root) = root else { return Vec::new() };
    let mut chain = Vec::new();
    let find = |name| {
        root.children().find(|n| {
            n.has_tag_name((WORD, "style")) && n.attribute((WORD, "styleId")) == Some(name)
        })
    };
    let mut current = property(paragraph, "pStyle", "val")
        .and_then(find)
        .or_else(|| {
            root.children().find(|n| {
                n.has_tag_name((WORD, "style"))
                    && n.attribute((WORD, "type")) == Some("paragraph")
                    && matches!(n.attribute((WORD, "default")), Some("1" | "true"))
            })
        });
    while let Some(style) = current {
        if chain.contains(&style) || chain.len() >= 32 {
            break;
        }
        chain.push(style);
        current = property(style, "basedOn", "val").and_then(find);
    }
    chain.extend(
        root.children()
            .filter(|n| n.has_tag_name((WORD, "docDefaults"))),
    );
    chain
}

fn enabled(node: Node<'_, '_>) -> bool {
    !matches!(
        node.attribute((WORD, "val")),
        Some("0" | "false" | "off" | "none")
    )
}

fn parse_paragraph<'a>(p: Node<'a, 'a>, styles: Option<Node<'a, 'a>>) -> Paragraph {
    let mut text = String::new();
    let mut runs = Vec::new();
    let styles = style_chain(p, styles);
    for r in p.descendants().filter(|n| {
        n.has_tag_name((WORD, "r"))
            && n.ancestors().find(|n| n.has_tag_name((WORD, "p"))) == Some(p)
    }) {
        let start = text.len();
        for t in r.children() {
            if t.has_tag_name((WORD, "t")) {
                text.push_str(t.text().unwrap_or(""));
            } else if t.has_tag_name((WORD, "tab")) {
                text.push('　');
            } else if t.has_tag_name((WORD, "br")) {
                text.push(if t.attribute((WORD, "type")) == Some("page") {
                    '\u{000c}'
                } else {
                    '\n'
                });
            }
        }
        let inherit = |tag| {
            r.descendants()
                .find(|node| node.has_tag_name((WORD, tag)))
                .or_else(|| {
                    styles.iter().find_map(|style| {
                        style
                            .descendants()
                            .find(|node| node.has_tag_name((WORD, tag)))
                    })
                })
        };
        let color = |tag| {
            inherit(tag)
                .and_then(|node| node.attribute((WORD, "val")))
                .and_then(|s| u32::from_str_radix(s, 16).ok())
                .map(|value| rgb(value).into())
        };
        let highlight = HighlightStyle {
            font_weight: inherit("b")
                .is_some_and(enabled)
                .then_some(FontWeight::BOLD),
            font_style: inherit("i")
                .is_some_and(enabled)
                .then_some(FontStyle::Italic),
            color: color("color"),
            underline: inherit("u")
                .filter(|node| enabled(*node))
                .map(|_| UnderlineStyle {
                    thickness: px(1.),
                    ..Default::default()
                }),
            background_color: inherit("highlight")
                .filter(|node| node.attribute((WORD, "val")) == Some("yellow"))
                .map(|_| rgb(0xffef75).into()),
            ..Default::default()
        };
        if start < text.len() && highlight != HighlightStyle::default() {
            runs.push((start..text.len(), highlight));
        }
    }
    let style = |tag, name| styles.iter().find_map(|node| property(*node, tag, name));
    let property = |tag, name| property(p, tag, name).or_else(|| style(tag, name));
    let twips = |tag, name, default| {
        property(tag, name)
            .and_then(|s| s.parse::<f32>().ok())
            .filter(|n| n.is_finite())
            .unwrap_or(default)
            / 15.
    };
    let size = property("sz", "val")
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|n| n.is_finite() && *n > 0.)
        .unwrap_or(32.)
        * 2.
        / 3.;
    let indent = property("ind", "firstLineChars")
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|n| n.is_finite())
        .map(|hundredths| size * hundredths / 100.)
        .unwrap_or_else(|| twips("ind", "firstLine", 0.));
    let rule = |side| {
        let find = |n: Node<'a, 'a>| {
            n.descendants().find(|child| {
                child.has_tag_name((WORD, side))
                    && child
                        .parent()
                        .is_some_and(|p| p.has_tag_name((WORD, "pBdr")))
            })
        };
        find(p)
            .or_else(|| styles.iter().find_map(|node| find(*node)))
            .and_then(|node| {
                (!matches!(node.attribute((WORD, "val")), Some("nil" | "none"))).then(|| {
                    node.attribute((WORD, "color"))
                        .and_then(|s| u32::from_str_radix(s, 16).ok())
                        .unwrap_or(0x242424)
                })
            })
    };
    let line = match property("spacing", "lineRule") {
        Some("auto") => size * (twips("spacing", "line", 240.) * 15. / 240.),
        _ => twips("spacing", "line", 560.),
    }
    .max(1.);
    Paragraph {
        text,
        runs,
        family: property("rFonts", "eastAsia")
            .or_else(|| property("rFonts", "ascii"))
            .unwrap_or("仿宋")
            .to_string(),
        size,
        before: twips("spacing", "before", 0.),
        after: twips("spacing", "after", 0.),
        line,
        indent: indent.max(0.),
        align: property("jc", "val").unwrap_or("left").to_string(),
        top_rule: rule("top"),
        bottom_rule: rule("bottom"),
        page_before: std::iter::once(p)
            .chain(styles.iter().copied())
            .find_map(|parent| {
                parent
                    .descendants()
                    .find(|n| n.has_tag_name((WORD, "pageBreakBefore")))
            })
            .is_some_and(enabled),
    }
}

enum Block {
    Paragraph(Paragraph),
    Table(Table),
}

struct Table {
    rows: Vec<Vec<Cell>>,
    grid: Vec<f32>,
}

struct Cell {
    paragraphs: Vec<Paragraph>,
    span: usize,
}

impl Table {
    fn parse<'a>(table: Node<'a, 'a>, styles: Option<Node<'a, 'a>>) -> Self {
        let grid = table
            .children()
            .find(|n| n.has_tag_name((WORD, "tblGrid")))
            .into_iter()
            .flat_map(|n| n.children())
            .filter(|n| n.has_tag_name((WORD, "gridCol")))
            .filter_map(|n| n.attribute((WORD, "w"))?.parse::<f32>().ok())
            .filter(|n| n.is_finite() && *n > 0.)
            .collect();
        let rows = table
            .descendants()
            .filter(|n| {
                n.has_tag_name((WORD, "tr"))
                    && n.ancestors().find(|n| n.has_tag_name((WORD, "tbl"))) == Some(table)
            })
            .map(|row| {
                row.children()
                    .filter(|n| n.has_tag_name((WORD, "tc")))
                    .map(|cell| Cell {
                        span: cell
                            .children()
                            .find(|n| n.has_tag_name((WORD, "tcPr")))
                            .and_then(|n| property(n, "gridSpan", "val"))
                            .and_then(|n| n.parse::<u16>().ok())
                            .map_or(1, |n| n.max(1) as usize),
                        paragraphs: cell
                            .descendants()
                            .filter(|n| n.has_tag_name((WORD, "p")))
                            .map(|p| parse_paragraph(p, styles))
                            .collect(),
                    })
                    .collect()
            })
            .collect();
        Self { rows, grid }
    }

    fn widths(&self, row: &[Cell], width: f32) -> Vec<f32> {
        let columns: usize = row.iter().map(|cell| cell.span).sum();
        if columns != self.grid.len() || self.grid.is_empty() {
            return row
                .iter()
                .map(|cell| width * cell.span as f32 / columns.max(1) as f32)
                .collect();
        }
        let total: f32 = self.grid.iter().sum();
        let mut column = 0;
        row.iter()
            .map(|cell| {
                let share: f32 = self.grid[column..column + cell.span].iter().sum();
                column += cell.span;
                width * share / total
            })
            .collect()
    }
}

fn parse_blocks<'a>(root: Node<'a, 'a>, styles: Option<Node<'a, 'a>>) -> Vec<Block> {
    let mut blocks = Vec::new();
    for node in root.children().filter(Node::is_element) {
        if node.has_tag_name((WORD, "p")) {
            blocks.push(Block::Paragraph(parse_paragraph(node, styles)));
        } else if node.has_tag_name((WORD, "tbl")) {
            blocks.push(Block::Table(Table::parse(node, styles)));
        } else if ["sdt", "sdtContent", "customXml", "ins"]
            .iter()
            .any(|tag| node.has_tag_name((WORD, *tag)))
        {
            blocks.extend(parse_blocks(node, styles));
        }
    }
    blocks
}

impl Paragraph {
    fn rows(&self, width: f32) -> impl Iterator<Item = Line<'_>> {
        let lines = self.lines(width.max(1.));
        let count = lines.len();
        lines
            .into_iter()
            .enumerate()
            .map(move |(index, range)| Line {
                paragraph: self,
                range,
                first: index == 0,
                last: index + 1 == count,
            })
    }
}

impl Line<'_> {
    fn height(&self) -> f32 {
        let p = self.paragraph;
        p.line + if self.first { p.before } else { 0. } + if self.last { p.after } else { 0. }
    }
    fn breaks_page(&self) -> bool {
        self.paragraph.text[self.range.clone()].ends_with('\u{000c}')
    }
}

enum PageItem<'a> {
    Line(Line<'a>),
    Row { table: &'a Table, cells: &'a [Cell] },
}

impl PageItem<'_> {
    const CELL_PADDING: f32 = 6.;

    fn height(&self, width: f32) -> f32 {
        match self {
            Self::Line(line) => line.height(),
            Self::Row { table, cells } => {
                cells
                    .iter()
                    .zip(table.widths(cells, width))
                    .map(|(cell, width)| {
                        cell.paragraphs
                            .iter()
                            .flat_map(|p| p.rows(width - 2. * Self::CELL_PADDING))
                            .map(|line| line.height())
                            .sum::<f32>()
                    })
                    .fold(0., f32::max)
                    + 2. * Self::CELL_PADDING
            }
        }
    }

    fn render(&self, width: f32, scale: f32, cx: &gpui_kit::App) -> Div {
        match self {
            Self::Line(line) => line.render(scale, cx),
            Self::Row { table, cells } => div()
                .flex()
                .items_stretch()
                .border_l_1()
                .border_t_1()
                .border_color(rgb(0x697586))
                .children(
                    cells
                        .iter()
                        .zip(table.widths(cells, width))
                        .map(|(cell, width)| {
                            div()
                                .w(px(width * scale))
                                .flex_none()
                                .min_w_0()
                                .border_r_1()
                                .border_b_1()
                                .border_color(rgb(0x697586))
                                .p(px(Self::CELL_PADDING * scale))
                                .children(
                                    cell.paragraphs
                                        .iter()
                                        .flat_map(|p| p.rows(width - 2. * Self::CELL_PADDING))
                                        .map(|row| row.render(scale, cx)),
                                )
                        }),
                ),
        }
    }
}

fn page_items(blocks: &[Block], width: f32) -> impl Iterator<Item = PageItem<'_>> {
    blocks.iter().flat_map(move |block| match block {
        Block::Paragraph(p) => p.rows(width).map(PageItem::Line).collect::<Vec<_>>(),
        Block::Table(t) => t
            .rows
            .iter()
            .map(|row| PageItem::Row {
                table: t,
                cells: row,
            })
            .collect(),
    })
}

pub struct Preview {
    blocks: Vec<Block>,
    width: f32,
    height: f32,
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
    header: f32,
    footer: f32,
    decorations: std::collections::BTreeMap<String, Vec<Block>>,
}
impl Preview {
    pub fn parse(xml: &str) -> Result<Self, String> {
        let envelope = if xml.trim_start().starts_with('{') {
            Some(serde_json::from_str::<serde_json::Value>(xml).map_err(|e| e.to_string())?)
        } else {
            None
        };
        let raw = envelope
            .as_ref()
            .and_then(|value| value["document"].as_str())
            .unwrap_or(xml);
        let doc = roxmltree::Document::parse(raw).map_err(|e| e.to_string())?;
        let body = doc
            .descendants()
            .find(|n| n.has_tag_name((WORD, "body")))
            .ok_or("文档缺少正文")?;
        let twips = |n: Node, tag: &str, name: &str, default: f32| {
            property(n, tag, name)
                .and_then(|s| s.parse::<f32>().ok())
                .filter(|n| n.is_finite())
                .unwrap_or(default)
                / 15.
        };
        let styles = envelope
            .as_ref()
            .and_then(|value| value["styles"].as_str())
            .filter(|xml| !xml.is_empty())
            .and_then(|xml| roxmltree::Document::parse(xml).ok());
        let styles = styles.as_ref().map(|doc| doc.root_element());
        let blocks = parse_blocks(body, styles);
        let mut decorations = std::collections::BTreeMap::new();
        if let Some(parts) = envelope
            .as_ref()
            .and_then(|value| value["decor"].as_object())
        {
            for (key, xml) in parts {
                let doc = roxmltree::Document::parse(xml.as_str().ok_or("页眉页脚部件无效")?)
                    .map_err(|e| e.to_string())?;
                decorations.insert(key.clone(), parse_blocks(doc.root_element(), styles));
            }
        }
        Ok(Self {
            blocks,
            decorations,
            header: twips(body, "pgMar", "header", 851.),
            footer: twips(body, "pgMar", "footer", 992.),
            height: twips(body, "pgSz", "h", 16838.).max(1.),
            width: twips(body, "pgSz", "w", 11906.).max(1.),
            left: twips(body, "pgMar", "left", 1587.),
            right: twips(body, "pgMar", "right", 1474.),
            top: twips(body, "pgMar", "top", 2098.),
            bottom: twips(body, "pgMar", "bottom", 1984.),
        })
    }

    fn pages(&self) -> Vec<Vec<PageItem<'_>>> {
        let width = (self.width - self.left - self.right).max(1.);
        let height = (self.height - self.top - self.bottom).max(1.);
        let mut pages = Vec::new();
        let mut page = Vec::new();
        let mut used = 0.;
        for item in page_items(&self.blocks, width) {
            let row_height = item.height(width);
            let force_before =
                matches!(&item, PageItem::Line(line) if line.first && line.paragraph.page_before);
            let force_after = matches!(&item, PageItem::Line(line) if line.breaks_page());
            if !page.is_empty() && (force_before || used + row_height > height) {
                pages.push(std::mem::take(&mut page));
                used = 0.;
            }
            used += row_height;
            page.push(item);
            if force_after {
                pages.push(std::mem::take(&mut page));
                used = 0.;
            }
        }
        pages.push(page);
        pages
    }

    fn decoration(&self, kind: &str, index: usize) -> Option<&[Block]> {
        let variant = if index == 0 {
            "first"
        } else if index % 2 == 1 {
            "even"
        } else {
            "default"
        };
        self.decorations
            .get(&format!("{kind}/{variant}"))
            .or_else(|| self.decorations.get(&format!("{kind}/default")))
            .map(Vec::as_slice)
    }

    pub fn render(&self, available: f32, cx: &gpui_kit::App) -> impl IntoElement {
        let width = self.width.min(available.max(1.));
        let scale = width / self.width;
        let pages = self.pages();
        let total = pages.len();
        div()
            .flex()
            .flex_col()
            .gap_5()
            .children(pages.into_iter().enumerate().map(|(index, page)| {
                let body_width = self.width - self.left - self.right;
                let decor = |blocks: &[Block]| {
                    div().children(
                        page_items(blocks, body_width)
                            .map(|item| item.render(body_width, scale, cx)),
                    )
                };
                let paper = div()
                    .relative()
                    .w(px(width))
                    .min_h(px(self.height * scale))
                    .bg(rgb(0xffffff))
                    .text_color(rgb(0x202832))
                    .pt(px(self.top * scale))
                    .pb(px(self.bottom * scale))
                    .pl(px(self.left * scale))
                    .pr(px(self.right * scale))
                    .children(page.iter().map(|item| item.render(body_width, scale, cx)))
                    .when_some(self.decoration("header", index), |paper, paragraphs| {
                        paper.child(
                            decor(paragraphs)
                                .absolute()
                                .top(px(self.header * scale))
                                .left(px(self.left * scale))
                                .right(px(self.right * scale)),
                        )
                    })
                    .when_some(self.decoration("footer", index), |paper, paragraphs| {
                        paper.child(
                            decor(paragraphs)
                                .absolute()
                                .bottom(px(self.footer * scale))
                                .left(px(self.left * scale))
                                .right(px(self.right * scale)),
                        )
                    });
                div()
                    .w(px(width))
                    .mx_auto()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(paper)
                    .child(
                        div()
                            .text_sm()
                            .text_center()
                            .child(format!("第 {} 页 / 共 {total} 页", index + 1)),
                    )
            }))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn paragraph(block: &Block) -> &Paragraph {
        match block {
            Block::Paragraph(p) => p,
            _ => panic!("expected paragraph"),
        }
    }
    #[test]
    fn reads_chinese_runs_and_page_geometry() {
        let xml = format!(
            r#"<w:document xmlns:w="{WORD}"><w:body><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>通知</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="12000"/></w:sectPr></w:body></w:document>"#
        );
        let page = Preview::parse(&xml).unwrap();
        assert_eq!(paragraph(&page.blocks[0]).text, "通知");
        assert_eq!(paragraph(&page.blocks[0]).runs[0].0, 0..6);
        assert_eq!(page.width, 800.);
    }

    #[test]
    fn pagination_preserves_the_full_text_and_only_indents_the_first_line() {
        let text = "长段落Word排版测试🚉".repeat(80);
        let xml = format!(
            r#"<w:document xmlns:w="{WORD}"><w:body><w:p>
            <w:pPr><w:spacing w:line="480"/><w:ind w:firstLineChars="200" w:firstLine="640"/></w:pPr>
            <w:r><w:rPr><w:sz w:val="36"/><w:b/></w:rPr><w:t>{text}</w:t><w:br/><w:t>原段尾</w:t></w:r>
            </w:p><w:p><w:r><w:t>第二段</w:t></w:r></w:p>
            <w:sectPr><w:pgSz w:w="3600" w:h="4200"/><w:pgMar w:left="120" w:right="120" w:top="300" w:bottom="300"/></w:sectPr></w:body></w:document>"#
        );
        let preview = Preview::parse(&xml).unwrap();
        let paragraph = paragraph(&preview.blocks[0]);
        assert_eq!(paragraph.size, 24.);
        assert_eq!(paragraph.indent, 48.);
        assert_eq!(paragraph.line, 32.);
        assert_eq!(paragraph.text, format!("{text}\n原段尾"));
        let pages = preview.pages();
        assert!(pages.len() > 2);
        assert!(pages.iter().all(|page| !page.is_empty()));
        let split: Vec<_> = pages
            .iter()
            .flatten()
            .filter_map(|item| match item {
                PageItem::Line(line) if std::ptr::eq(line.paragraph, paragraph) => Some(line),
                _ => None,
            })
            .collect();
        assert_eq!(split.iter().filter(|line| line.first).count(), 1);
        assert_eq!(split.iter().filter(|line| line.last).count(), 1);
        assert_eq!(
            split
                .iter()
                .map(|line| &paragraph.text[line.range.clone()])
                .collect::<String>(),
            paragraph.text
        );
        assert_eq!(
            matches!(pages.last().unwrap().last().unwrap(), PageItem::Line(line) if line.paragraph.text == "第二段"),
            true
        );
    }

    #[test]
    fn legacy_indent_is_geometry_and_does_not_insert_text() {
        let xml = format!(
            r#"<w:document xmlns:w="{WORD}"><w:body><w:p><w:pPr><w:ind w:firstLine="480"/></w:pPr>
            <w:hyperlink><w:r><w:t>链接文字</w:t></w:r></w:hyperlink></w:p></w:body></w:document>"#
        );
        let preview = Preview::parse(&xml).unwrap();
        assert_eq!(paragraph(&preview.blocks[0]).text, "链接文字");
        assert_eq!(paragraph(&preview.blocks[0]).indent, 32.);
        assert_eq!(preview.pages().len(), 1);
    }

    #[test]
    fn tracks_rich_runs_tables_page_breaks_and_master_decorations() {
        let document = format!(
            r#"<w:document xmlns:w="{WORD}"><w:body>
            <w:p><w:pPr><w:pStyle w:val="Sample"/></w:pPr><w:r><w:rPr><w:b/><w:i/><w:u w:val="single"/><w:highlight w:val="yellow"/></w:rPr><w:t>带格式</w:t></w:r></w:p>
            <w:tbl><w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>
            <w:tr><w:tc><w:p><w:r><w:t>甲</w:t></w:r></w:p></w:tc>
            <w:tc><w:p><w:r><w:t>乙</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
            <w:p><w:pPr><w:pageBreakBefore/></w:pPr><w:r><w:t>另起</w:t><w:br w:type="page"/><w:t>末页</w:t></w:r></w:p>
            </w:body></w:document>"#
        );
        let styles = format!(
            r#"<w:styles xmlns:w="{WORD}"><w:style w:styleId="Sample"><w:rPr><w:sz w:val="30"/></w:rPr></w:style></w:styles>"#
        );
        let header =
            format!(r#"<w:hdr xmlns:w="{WORD}"><w:p><w:r><w:t>真实页眉</w:t></w:r></w:p></w:hdr>"#);
        let footer =
            format!(r#"<w:ftr xmlns:w="{WORD}"><w:p><w:r><w:t>真实页脚</w:t></w:r></w:p></w:ftr>"#);
        let preview = Preview::parse(
            &serde_json::json!({"document":document,"styles":styles,"decor":{
                "header/default":header,"footer/default":footer
            }})
            .to_string(),
        )
        .unwrap();
        assert_eq!(preview.blocks.len(), 3);
        let first = paragraph(&preview.blocks[0]);
        assert_eq!(first.size, 20.);
        let style = first.runs[0].1;
        assert_eq!(style.font_weight, Some(FontWeight::BOLD));
        assert_eq!(style.font_style, Some(FontStyle::Italic));
        assert!(style.underline.is_some() && style.background_color.is_some());
        assert_eq!(
            paragraph(&preview.decoration("header", 0).unwrap()[0]).text,
            "真实页眉"
        );
        assert_eq!(
            paragraph(&preview.decoration("footer", 2).unwrap()[0]).text,
            "真实页脚"
        );
        let pages = preview.pages();
        assert_eq!(pages.len(), 3);
        assert_eq!(pages[0].len(), 2);
        let PageItem::Row { cells, .. } = &pages[0][1] else {
            panic!("missing table row")
        };
        assert_eq!(cells[0].paragraphs[0].text, "甲");
        assert_eq!(cells[1].paragraphs[0].text, "乙");
        assert!(
            matches!(&pages[2][0], PageItem::Line(line) if line.paragraph.text[line.range.clone()] == *"末页")
        );
    }
}
