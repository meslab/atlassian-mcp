use serde_json::{Value, json};

#[derive(Debug, PartialEq)]
enum Inline {
    Text(String),
    Code(String),
    Strong(Vec<Inline>),
    Emphasis(Vec<Inline>),
    Link { label: Vec<Inline>, url: String },
}

#[derive(Debug, PartialEq)]
enum Block {
    Heading(usize, Vec<Inline>),
    Paragraph(Vec<Inline>),
    Code {
        language: Option<String>,
        text: String,
    },
    Bullets(Vec<Vec<Inline>>),
    Ordered(Vec<Vec<Inline>>),
    Quote(Vec<Inline>),
    Rule,
}

fn find(chars: &[char], from: usize, pattern: &[char]) -> Option<usize> {
    if pattern.is_empty() || chars.len() < pattern.len() {
        return None;
    }
    (from..=chars.len() - pattern.len()).find(|&i| chars[i..i + pattern.len()] == *pattern)
}

fn flush(buffer: &mut String, out: &mut Vec<Inline>) {
    if !buffer.is_empty() {
        out.push(Inline::Text(std::mem::take(buffer)));
    }
}

fn parse_inline(source: &str) -> Vec<Inline> {
    let chars: Vec<char> = source.chars().collect();
    let mut out = Vec::new();
    let mut buffer = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' if i + 1 < chars.len() => {
                buffer.push(chars[i + 1]);
                i += 2;
                continue;
            }
            '`' => {
                if let Some(end) = find(&chars, i + 1, &['`'])
                    && end > i + 1
                {
                    flush(&mut buffer, &mut out);
                    out.push(Inline::Code(chars[i + 1..end].iter().collect()));
                    i = end + 1;
                    continue;
                }
            }
            '*' if chars.get(i + 1) == Some(&'*') => {
                if let Some(end) = find(&chars, i + 2, &['*', '*'])
                    && end > i + 2
                {
                    flush(&mut buffer, &mut out);
                    let inner: String = chars[i + 2..end].iter().collect();
                    out.push(Inline::Strong(parse_inline(&inner)));
                    i = end + 2;
                    continue;
                }
            }
            '*' | '_' => {
                let at_boundary = c == '*' || i == 0 || !chars[i - 1].is_alphanumeric();
                if at_boundary
                    && let Some(end) = find(&chars, i + 1, &[c])
                    && end > i + 1
                    && !chars[i + 1].is_whitespace()
                    && (c == '*' || end + 1 >= chars.len() || !chars[end + 1].is_alphanumeric())
                {
                    flush(&mut buffer, &mut out);
                    let inner: String = chars[i + 1..end].iter().collect();
                    out.push(Inline::Emphasis(parse_inline(&inner)));
                    i = end + 1;
                    continue;
                }
            }
            '[' => {
                if let Some(close) = find(&chars, i + 1, &[']', '('])
                    && let Some(paren) = find(&chars, close + 2, &[')'])
                {
                    flush(&mut buffer, &mut out);
                    let label: String = chars[i + 1..close].iter().collect();
                    out.push(Inline::Link {
                        label: parse_inline(&label),
                        url: chars[close + 2..paren].iter().collect(),
                    });
                    i = paren + 1;
                    continue;
                }
            }
            _ => {}
        }
        buffer.push(c);
        i += 1;
    }
    flush(&mut buffer, &mut out);
    out
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.chars().take_while(|&c| c == '#').count();
    let rest = line[level..].strip_prefix(' ')?;
    (1..=6).contains(&level).then_some((level, rest.trim()))
}

fn bullet_item(line: &str) -> Option<&str> {
    line.strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .map(str::trim)
}

fn ordered_item(line: &str) -> Option<&str> {
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    line[digits..].strip_prefix(". ").map(str::trim)
}

fn quote_line(line: &str) -> Option<&str> {
    line.strip_prefix('>').map(str::trim)
}

fn is_rule(line: &str) -> bool {
    line.len() >= 3 && (line.chars().all(|c| c == '-') || line.chars().all(|c| c == '*'))
}

fn starts_block(line: &str) -> bool {
    line.starts_with("```")
        || heading(line).is_some()
        || bullet_item(line).is_some()
        || ordered_item(line).is_some()
        || quote_line(line).is_some()
        || is_rule(line)
}

fn collect_items<'a>(
    lines: &[&'a str],
    i: &mut usize,
    item: fn(&'a str) -> Option<&'a str>,
) -> Vec<Vec<Inline>> {
    let mut items = Vec::new();
    while *i < lines.len() {
        match item(lines[*i].trim()) {
            Some(text) => items.push(parse_inline(text)),
            None => break,
        }
        *i += 1;
    }
    items
}

fn parse_blocks(source: &str) -> Vec<Block> {
    let lines: Vec<&str> = source.lines().collect();
    let mut blocks = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() {
            i += 1;
        } else if let Some(rest) = trimmed.strip_prefix("```") {
            let language = Some(rest.trim().to_string()).filter(|l| !l.is_empty());
            let mut code = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim_start().starts_with("```") {
                code.push(lines[i]);
                i += 1;
            }
            i += 1;
            blocks.push(Block::Code {
                language,
                text: code.join("\n"),
            });
        } else if let Some((level, text)) = heading(trimmed) {
            blocks.push(Block::Heading(level, parse_inline(text)));
            i += 1;
        } else if is_rule(trimmed) {
            blocks.push(Block::Rule);
            i += 1;
        } else if bullet_item(trimmed).is_some() {
            blocks.push(Block::Bullets(collect_items(&lines, &mut i, bullet_item)));
        } else if ordered_item(trimmed).is_some() {
            blocks.push(Block::Ordered(collect_items(&lines, &mut i, ordered_item)));
        } else if quote_line(trimmed).is_some() {
            let mut quoted = Vec::new();
            while i < lines.len() {
                match quote_line(lines[i].trim()) {
                    Some(text) => quoted.push(text),
                    None => break,
                }
                i += 1;
            }
            blocks.push(Block::Quote(parse_inline(&quoted.join(" "))));
        } else {
            let mut paragraph = Vec::new();
            while i < lines.len() && !lines[i].trim().is_empty() && !starts_block(lines[i].trim()) {
                paragraph.push(lines[i].trim());
                i += 1;
            }
            blocks.push(Block::Paragraph(parse_inline(&paragraph.join(" "))));
        }
    }
    blocks
}

fn adf_text_node(text: &str, marks: &[Value]) -> Value {
    let mut node = json!({"type": "text", "text": text});
    if !marks.is_empty() {
        node["marks"] = json!(marks);
    }
    node
}

fn adf_inlines(inlines: &[Inline], marks: &[Value]) -> Vec<Value> {
    let with_mark = |mark: Value| -> Vec<Value> {
        let mut extended = marks.to_vec();
        extended.push(mark);
        extended
    };
    inlines
        .iter()
        .flat_map(|inline| match inline {
            Inline::Text(text) => vec![adf_text_node(text, marks)],
            Inline::Code(text) => {
                let mut code_marks: Vec<Value> = marks
                    .iter()
                    .filter(|m| m["type"] == "link")
                    .cloned()
                    .collect();
                code_marks.push(json!({"type": "code"}));
                vec![adf_text_node(text, &code_marks)]
            }
            Inline::Strong(inner) => adf_inlines(inner, &with_mark(json!({"type": "strong"}))),
            Inline::Emphasis(inner) => adf_inlines(inner, &with_mark(json!({"type": "em"}))),
            Inline::Link { label, url } => adf_inlines(
                label,
                &with_mark(json!({"type": "link", "attrs": {"href": url}})),
            ),
        })
        .collect()
}

fn adf_paragraph(inlines: &[Inline]) -> Value {
    json!({"type": "paragraph", "content": adf_inlines(inlines, &[])})
}

fn adf_list(kind: &str, items: &[Vec<Inline>]) -> Value {
    let content: Vec<Value> = items
        .iter()
        .map(|item| json!({"type": "listItem", "content": [adf_paragraph(item)]}))
        .collect();
    json!({"type": kind, "content": content})
}

pub fn to_adf(markdown: &str) -> Value {
    let mut content: Vec<Value> = parse_blocks(markdown)
        .iter()
        .map(|block| match block {
            Block::Heading(level, inlines) => json!({
                "type": "heading",
                "attrs": {"level": level},
                "content": adf_inlines(inlines, &[])
            }),
            Block::Paragraph(inlines) => adf_paragraph(inlines),
            Block::Code { language, text } => {
                let mut node = json!({"type": "codeBlock"});
                if let Some(language) = language {
                    node["attrs"] = json!({"language": language});
                }
                if !text.is_empty() {
                    node["content"] = json!([{"type": "text", "text": text}]);
                }
                node
            }
            Block::Bullets(items) => adf_list("bulletList", items),
            Block::Ordered(items) => adf_list("orderedList", items),
            Block::Quote(inlines) => json!({
                "type": "blockquote",
                "content": [adf_paragraph(inlines)]
            }),
            Block::Rule => json!({"type": "rule"}),
        })
        .collect();
    if content.is_empty() {
        content.push(json!({"type": "paragraph", "content": []}));
    }
    json!({"type": "doc", "version": 1, "content": content})
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn storage_inlines(inlines: &[Inline]) -> String {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text(text) => escape(text),
            Inline::Code(text) => format!("<code>{}</code>", escape(text)),
            Inline::Strong(inner) => format!("<strong>{}</strong>", storage_inlines(inner)),
            Inline::Emphasis(inner) => format!("<em>{}</em>", storage_inlines(inner)),
            Inline::Link { label, url } => {
                format!("<a href=\"{}\">{}</a>", escape(url), storage_inlines(label))
            }
        })
        .collect()
}

fn storage_list(tag: &str, items: &[Vec<Inline>]) -> String {
    let rendered: String = items
        .iter()
        .map(|item| format!("<li>{}</li>", storage_inlines(item)))
        .collect();
    format!("<{tag}>{rendered}</{tag}>")
}

pub fn to_storage(markdown: &str) -> String {
    parse_blocks(markdown)
        .iter()
        .map(|block| match block {
            Block::Heading(level, inlines) => {
                format!("<h{level}>{}</h{level}>", storage_inlines(inlines))
            }
            Block::Paragraph(inlines) => format!("<p>{}</p>", storage_inlines(inlines)),
            Block::Code { language, text } => {
                let language_parameter = language
                    .as_ref()
                    .map(|l| {
                        format!(
                            "<ac:parameter ac:name=\"language\">{}</ac:parameter>",
                            escape(l)
                        )
                    })
                    .unwrap_or_default();
                let safe_text = text.replace("]]>", "]]]]><![CDATA[>");
                format!(
                    "<ac:structured-macro ac:name=\"code\">{language_parameter}<ac:plain-text-body><![CDATA[{safe_text}]]></ac:plain-text-body></ac:structured-macro>"
                )
            }
            Block::Bullets(items) => storage_list("ul", items),
            Block::Ordered(items) => storage_list("ol", items),
            Block::Quote(inlines) => format!("<blockquote><p>{}</p></blockquote>", storage_inlines(inlines)),
            Block::Rule => "<hr/>".to_string(),
        })
        .collect()
}

pub fn adf_to_text(node: &Value) -> String {
    let mut out = String::new();
    walk(node, &mut out);
    out.trim().to_string()
}

fn walk_children(node: &Value, out: &mut String) {
    if let Some(children) = node["content"].as_array() {
        for child in children {
            walk(child, out);
        }
    }
}

fn walk(node: &Value, out: &mut String) {
    match node["type"].as_str() {
        Some("text") => out.push_str(node["text"].as_str().unwrap_or_default()),
        Some("hardBreak") => out.push('\n'),
        Some("mention") => out.push_str(node["attrs"]["text"].as_str().unwrap_or_default()),
        Some("listItem") => {
            let mut item = String::new();
            walk_children(node, &mut item);
            out.push_str(&format!("- {}\n", item.trim_end()));
        }
        Some("paragraph" | "heading" | "codeBlock" | "blockquote" | "rule") => {
            walk_children(node, out);
            out.push('\n');
        }
        _ => walk_children(node, out),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_heading_paragraph_and_inline_marks() {
        assert_eq!(
            to_storage("# Title\n\nHello **world** and `x` plus *it*."),
            "<h1>Title</h1><p>Hello <strong>world</strong> and <code>x</code> plus <em>it</em>.</p>"
        );
    }

    #[test]
    fn keeps_snake_case_literal() {
        assert_eq!(
            to_storage("use my_var_name here"),
            "<p>use my_var_name here</p>"
        );
    }

    #[test]
    fn escapes_html_and_handles_links() {
        assert_eq!(
            to_storage("a < b & [site](https://x.y/?a=1&b=2)"),
            "<p>a &lt; b &amp; <a href=\"https://x.y/?a=1&amp;b=2\">site</a></p>"
        );
    }

    #[test]
    fn renders_lists_quotes_and_rules() {
        assert_eq!(to_storage("- a\n- b"), "<ul><li>a</li><li>b</li></ul>");
        assert_eq!(to_storage("1. a\n2. b"), "<ol><li>a</li><li>b</li></ol>");
        assert_eq!(
            to_storage("> quoted"),
            "<blockquote><p>quoted</p></blockquote>"
        );
        assert_eq!(to_storage("---"), "<hr/>");
    }

    #[test]
    fn renders_code_block_with_language_and_cdata_guard() {
        let html = to_storage("```rust\nfn main() {}\n```");
        assert!(html.contains("<ac:parameter ac:name=\"language\">rust</ac:parameter>"));
        assert!(html.contains("<![CDATA[fn main() {}]]>"));
        assert!(to_storage("```\na]]>b\n```").contains("a]]]]><![CDATA[>b"));
    }

    #[test]
    fn joins_wrapped_paragraph_lines() {
        assert_eq!(
            to_storage("one\ntwo\n\nthree"),
            "<p>one two</p><p>three</p>"
        );
    }

    #[test]
    fn adf_marks_nest() {
        let doc = to_adf("**bold [link](https://x.y)**");
        let nodes = &doc["content"][0]["content"];
        assert_eq!(nodes[0]["marks"][0]["type"], "strong");
        assert_eq!(nodes[1]["marks"][1]["attrs"]["href"], "https://x.y");
    }

    #[test]
    fn adf_structure_for_blocks() {
        let doc = to_adf("## H\n\n- a\n- b\n\n```py\nx\n```");
        assert_eq!(doc["content"][0]["attrs"]["level"], 2);
        assert_eq!(doc["content"][1]["type"], "bulletList");
        assert_eq!(doc["content"][1]["content"][1]["type"], "listItem");
        assert_eq!(doc["content"][2]["attrs"]["language"], "py");
    }

    #[test]
    fn empty_markdown_yields_valid_doc() {
        assert_eq!(to_adf("")["content"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn adf_round_trips_to_text() {
        let text = adf_to_text(&to_adf("# T\n\nhello **w**\n\n- a\n- b"));
        assert_eq!(text, "T\nhello w\n- a\n- b");
    }
}
