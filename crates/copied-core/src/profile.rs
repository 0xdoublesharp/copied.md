//! Optional presentation choices. Change parsed nodes, never serialized markup.
use crate::{ConversionOptions, PreparedMarkdown, ast::Node};
use serde::{Deserialize, Serialize};

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct FormatProfile {
    pub cleanup: bool,
    pub plain_headings: bool,
    pub link_labels: bool,
    pub table_rows: bool,
    pub compact: bool,
    pub dashes: bool,
}

impl PreparedMarkdown {
    pub fn with_profile(source: &str, options: ConversionOptions, profile: FormatProfile) -> Self {
        let mut parsed = Self::new(source, options);
        if profile == FormatProfile::default() {
            return parsed;
        }
        if profile.cleanup
            && let [
                Node::Code {
                    lang: Some(language),
                    meta: None,
                    value,
                },
            ] = parsed.document.children.as_slice()
            && matches!(language.to_ascii_lowercase().as_str(), "markdown" | "md")
            && complete_wrapper(source)
        {
            let units = parsed.source_code_units;
            parsed = Self::new(value, parsed.options);
            parsed.source_code_units = units;
        }
        parsed.profile = profile;
        profile.apply(&mut parsed.document.children);
        if let Some(neutralized) = &mut parsed.neutralized {
            profile.apply(&mut neutralized.children);
        }
        parsed
    }
}

// A parser also emits Code for an unclosed fence. Require the closing line
// to be the first matching one, even if another block was stripped as metadata.
fn complete_wrapper(source: &str) -> bool {
    let mut lines = source.trim().lines();
    let first = lines.next().unwrap_or_default();
    let marker = first.chars().next().unwrap_or_default();
    let width = first.chars().take_while(|c| *c == marker).count();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if trimmed.len() >= width && trimmed.trim_matches(marker).is_empty() {
            return lines.next().is_none() && line.len() - line.trim_start().len() <= 3;
        }
    }
    false
}

impl FormatProfile {
    fn apply(self, nodes: &mut Vec<Node>) {
        for node in nodes.iter_mut() {
            if let Some(children) = node.children_mut() {
                self.apply(children);
            }
            match node {
                Node::Heading { children, .. } if self.plain_headings || self.cleanup => {
                    if let [Node::Strong(inner)] = children.as_mut_slice() {
                        *children = std::mem::take(inner);
                    }
                    if self.plain_headings {
                        *node = Node::Paragraph(std::mem::take(children));
                    }
                }
                Node::Table { children, .. } if self.table_rows => {
                    let rows = std::mem::take(children)
                        .into_iter()
                        .map(|row| {
                            let Node::TableRow(cells) = row else {
                                unreachable!()
                            };
                            let mut content = Vec::new();
                            for (i, cell) in cells.into_iter().enumerate() {
                                if i > 0 {
                                    content.push(Node::Text(" · ".into()));
                                }
                                let Node::TableCell(text) = cell else {
                                    unreachable!()
                                };
                                content.extend(text);
                            }
                            item(content)
                        })
                        .collect();
                    *node = list(rows);
                }
                _ => {}
            }
        }
        if self.cleanup && nodes.iter().any(|node| bullet_text(node).is_some()) {
            let mut compacted = Vec::with_capacity(nodes.len());
            let mut bullets = Vec::new();
            for node in std::mem::take(nodes) {
                if let Some(text) = bullet_text(&node)
                    && let Some(items) = text.lines().map(bullet_item).collect::<Option<Vec<_>>>()
                {
                    bullets.extend(items);
                } else {
                    if !bullets.is_empty() {
                        compacted.push(list(std::mem::take(&mut bullets)));
                    }
                    compacted.push(node);
                }
            }
            if !bullets.is_empty() {
                compacted.push(list(bullets));
            }
            *nodes = compacted;
        }
        if self.link_labels && nodes.iter().any(|n| matches!(n, Node::Link { .. })) {
            *nodes = std::mem::take(nodes)
                .into_iter()
                .flat_map(|node| match node {
                    Node::Link { children, .. } if !children.is_empty() => children,
                    other => vec![other],
                })
                .collect();
        }
    }
}

fn bullet_text(node: &Node) -> Option<&str> {
    let Node::Paragraph(children) = node else {
        return None;
    };
    let [Node::Text(text)] = children.as_slice() else {
        return None;
    };
    text.starts_with('•').then_some(text)
}

fn bullet_item(line: &str) -> Option<Node> {
    let rest = line
        .strip_prefix('•')?
        .strip_prefix(char::is_whitespace)?
        .trim_start();
    (!rest.is_empty()).then(|| item(vec![Node::Text(rest.to_owned())]))
}

fn item(children: Vec<Node>) -> Node {
    Node::ListItem {
        spread: false,
        checked: None,
        children: vec![Node::Paragraph(children)],
    }
}

fn list(children: Vec<Node>) -> Node {
    Node::List {
        ordered: false,
        start: None,
        spread: false,
        children,
    }
}
