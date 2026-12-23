//! Split parsed content before rendering, always budgeting the final representation.
use crate::{
    CopyTarget, DiagnosticCode, MarkdownConversion, PreparedMarkdown,
    ast::{self, Node},
    document::Document,
};
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SplitError {
    #[error("Use a positive character limit.")]
    InvalidLimit,
    #[error(
        "This message contains HTML, spoiler markers or references that can't be split safely."
    )]
    UnsafeBoundary,
    #[error("A block, item or word won't fit. Increase the limit or shorten it.")]
    TooLong,
    #[error("More than 128 parts. Increase the character limit.")]
    TooMany,
}

impl PreparedMarkdown {
    /// Each returned message is independently pasteable. An error returns no partial output.
    pub fn split(
        &self,
        target: CopyTarget,
        limit: usize,
    ) -> Result<Vec<MarkdownConversion>, SplitError> {
        if limit == 0 {
            return Err(SplitError::InvalidLimit);
        }
        let complete = self.convert(target);
        if complete.metrics.output_length <= limit {
            return Ok(vec![complete]);
        }
        let doc = self.for_target(target);
        let mut unsafe_boundary = doc
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::InputLimitExceeded);
        ast::walk(&doc.children, &mut |node| {
            unsafe_boundary |= match node {
                Node::Html(_)
                | Node::FootnoteDefinition { .. }
                | Node::FootnoteReference { .. } => true,
                Node::Text(text) => {
                    text.contains("||") || text.contains(">!") || text.contains("!<")
                }
                _ => false,
            };
        });
        if unsafe_boundary {
            return Err(SplitError::UnsafeBoundary);
        }
        let mut splitter = Splitter {
            source: self,
            target,
            limit,
            parts: Vec::new(),
        };
        splitter.pack(
            doc.children.len(),
            |range| doc.children[range].to_vec(),
            true,
        )?;
        Ok(splitter.parts)
    }
}

struct Splitter<'a> {
    source: &'a PreparedMarkdown,
    target: CopyTarget,
    limit: usize,
    parts: Vec<MarkdownConversion>,
}

impl Splitter<'_> {
    // Grow exponentially, then search only the last interval. A short limit on a long
    // list must not repeatedly render the entire remaining list.
    fn pack(
        &mut self,
        count: usize,
        build: impl Fn(Range<usize>) -> Vec<Node>,
        blocks: bool,
    ) -> Result<(), SplitError> {
        let mut start = 0;
        while start < count {
            if self.parts.len() == 128 {
                return Err(SplitError::TooMany);
            }
            let mut best = None;
            let mut low = start;
            let mut high = count + 1;
            let mut end = start + 1;
            while end < high {
                let doc = Document {
                    children: build(start..end),
                    diagnostics: self.source.for_target(self.target).diagnostics.clone(),
                };
                let converted = self.source.render_part(&doc, self.target);
                if converted.metrics.output_length <= self.limit {
                    low = end;
                    best = Some(converted);
                } else {
                    high = end;
                }
                if high == low + 1 {
                    break;
                }
                end = if high == count + 1 {
                    (low + (low - start)).min(count)
                } else {
                    low + (high - low) / 2
                };
            }
            if let Some(part) = best {
                if !part.representations.plain.is_empty() {
                    self.parts.push(part);
                }
                start = low;
            } else if blocks {
                self.divide(&build(start..start + 1)[0])?;
                start += 1;
            } else {
                return Err(SplitError::TooLong);
            }
        }
        Ok(())
    }

    fn divide(&mut self, node: &Node) -> Result<(), SplitError> {
        match node {
            Node::List {
                ordered,
                start,
                spread,
                children,
            } => self.pack(
                children.len(),
                |range| {
                    vec![Node::List {
                        ordered: *ordered,
                        start: ordered.then(|| {
                            start.unwrap_or(1) + u32::try_from(range.start).expect("bounded input")
                        }),
                        spread: *spread,
                        children: children[range].to_vec(),
                    }]
                },
                false,
            ),
            Node::Code { value, lang, meta } => {
                let lines: Vec<_> = value.split('\n').collect();
                self.pack(
                    lines.len(),
                    |range| {
                        vec![Node::Code {
                            value: lines[range].join("\n"),
                            lang: lang.clone(),
                            meta: meta.clone(),
                        }]
                    },
                    false,
                )
            }
            Node::Paragraph(children) => {
                let (nodes, wrapper) = match children.as_slice() {
                    [Node::Strong(inner)] => (inner, Some(Node::Strong as fn(Vec<Node>) -> Node)),
                    [Node::Emphasis(inner)] => {
                        (inner, Some(Node::Emphasis as fn(Vec<Node>) -> Node))
                    }
                    [Node::Delete(inner)] => (inner, Some(Node::Delete as fn(Vec<Node>) -> Node)),
                    _ => (children, None),
                };
                let words = InlineWords::new(nodes);
                self.pack(
                    words.ends.len(),
                    |range| {
                        let mut inline = words.slice(range);
                        if let Some(wrapper) = wrapper {
                            inline = vec![wrapper(inline)];
                        }
                        vec![Node::Paragraph(inline)]
                    },
                    false,
                )
            }
            _ => Err(SplitError::TooLong),
        }
    }
}

// A break is an index into the original inline nodes plus a byte offset in
// a text node. Links and inline code are indivisible, even with spaces.
struct InlineWords<'a> {
    nodes: &'a [Node],
    ends: Vec<(usize, usize)>,
}

impl<'a> InlineWords<'a> {
    fn new(nodes: &'a [Node]) -> Self {
        let mut ends = Vec::new();
        for (index, node) in nodes.iter().enumerate() {
            if let Node::Text(text) = node {
                for (pos, space) in text.match_indices(char::is_whitespace) {
                    let next = pos + space.len();
                    ends.push(if next == text.len() {
                        (index + 1, 0)
                    } else {
                        (index, next)
                    });
                }
            }
        }
        if ends.last() != Some(&(nodes.len(), 0)) {
            ends.push((nodes.len(), 0));
        }
        Self { nodes, ends }
    }

    fn slice(&self, range: Range<usize>) -> Vec<Node> {
        let (first, from) = if range.start == 0 {
            (0, 0)
        } else {
            self.ends[range.start - 1]
        };
        let (end, to) = self.ends[range.end - 1];
        let mut output = Vec::new();
        let nodes = self.nodes[..end + usize::from(to > 0)].iter();
        for (index, node) in nodes.enumerate().skip(first) {
            if let Node::Text(text) = node {
                let start = if index == first { from } else { 0 };
                let stop = if index == end { to } else { text.len() };
                let mut part = &text[start..stop];
                if index == end || (to == 0 && index + 1 == end) {
                    part = part.trim_end();
                }
                if !part.is_empty() {
                    output.push(Node::Text(part.into()));
                }
            } else {
                output.push(node.clone());
            }
        }
        output
    }
}
