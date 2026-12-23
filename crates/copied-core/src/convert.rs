//! `convertMarkdown` (`conversion.ts`).

use crate::FormatProfile;
use crate::ast::html_breaks;
use crate::document::{Document, has_images, read_markdown};
use crate::html::{Destination, render_rich_html};
use crate::render::markdown::{Flavor, MarkdownOptions, render_markdown};
use crate::render::spoilers::{self, Surface, neutralize, signal_spoiler_fallback};
use crate::render::text::{Telegram, TextOptions, render_text};
use crate::render::xlen::{X_LIMIT, weighted_length};
use crate::{
    ClipboardPayload, ConversionMetrics, ConversionOptions, CopyTarget, Diagnostic, DiagnosticCode,
    DiagnosticSeverity, MarkdownConversion, MetricUnit,
};

fn diagnostic(code: DiagnosticCode, severity: DiagnosticSeverity, message: &str) -> Diagnostic {
    Diagnostic {
        code,
        severity,
        message: message.to_owned(),
    }
}

fn spoiler_diagnostic(malformed: bool, app: &str) -> Diagnostic {
    if malformed {
        diagnostic(
            DiagnosticCode::SpoilerOmitted,
            DiagnosticSeverity::Warning,
            "A malformed spoiler was omitted.",
        )
    } else {
        let message = format!("{app} can't show this spoiler here, so it was omitted.");
        diagnostic(
            DiagnosticCode::SpoilerOmitted,
            DiagnosticSeverity::Info,
            &message,
        )
    }
}

fn uses_spoilers(target: CopyTarget) -> bool {
    matches!(
        target,
        CopyTarget::Telegram | CopyTarget::Discord | CopyTarget::Reddit
    )
}

/// A single source and its resolved links, reusable while a picker is open.
/// Each render produces its own diagnostics and clipboard representations.
#[derive(Debug)]
pub struct PreparedMarkdown {
    pub(crate) document: Document,
    pub(crate) neutralized: Option<Document>,
    pub(crate) source_code_units: usize,
    pub(crate) options: ConversionOptions,
    pub(crate) profile: FormatProfile,
}

impl PreparedMarkdown {
    pub fn new(markdown: &str, options: ConversionOptions) -> Self {
        let source_url = options.source_url.as_deref();
        // Only sources containing literal private markers need a second tree.
        let neutralized = match neutralize(markdown) {
            std::borrow::Cow::Owned(source) => Some(read_markdown(&source, source_url)),
            std::borrow::Cow::Borrowed(_) => None,
        };
        Self {
            document: read_markdown(markdown, source_url),
            neutralized,
            source_code_units: markdown.encode_utf16().count(),
            options,
            profile: FormatProfile::default(),
        }
    }

    pub(crate) fn for_target(&self, target: CopyTarget) -> &Document {
        if uses_spoilers(target) {
            self.neutralized.as_ref().unwrap_or(&self.document)
        } else {
            &self.document
        }
    }

    pub fn convert(&self, target: CopyTarget) -> MarkdownConversion {
        self.render_part(self.for_target(target), target)
    }

    pub(crate) fn render_part(
        &self,
        document: &Document,
        target: CopyTarget,
    ) -> MarkdownConversion {
        render(
            document,
            self.source_code_units,
            target,
            &self.options,
            self.profile,
            true,
        )
    }
}

/// One-shot calls only parse the representation their destination needs.
pub(crate) fn convert(
    markdown: &str,
    target: CopyTarget,
    options: &ConversionOptions,
    improved: bool,
) -> MarkdownConversion {
    let source = if improved && uses_spoilers(target) {
        neutralize(markdown)
    } else {
        std::borrow::Cow::Borrowed(markdown)
    };
    let document = read_markdown(&source, options.source_url.as_deref());
    render(
        &document,
        markdown.encode_utf16().count(),
        target,
        options,
        FormatProfile::default(),
        improved,
    )
}

#[allow(clippy::too_many_lines)]
fn render(
    document: &Document,
    source_code_units: usize,
    target: CopyTarget,
    options: &ConversionOptions,
    profile: FormatProfile,
    improved: bool,
) -> MarkdownConversion {
    let definition = target.definition();
    let spoiler_target = improved && uses_spoilers(target);
    let source_url = options.source_url.as_deref();
    let children = &document.children;
    let mut diagnostics = document.diagnostics.clone();
    let telegram_markdown =
        improved && target == CopyTarget::Telegram && !options.decorative_unicode;

    // Validate against uncollapsed Signal emphasis only if a rendered surface
    // contains markers. This also catches spans decoded from HTML entities.
    let malformed = std::cell::LazyCell::new(|| {
        signal_spoiler_fallback(&render_text(
            children,
            TextOptions {
                signal: true,
                ..TextOptions::default()
            },
        ))
        .is_some_and(|fallback| fallback.malformed)
    });
    let mut resolve = |raw: String, surface: Surface| {
        if !spoiler_target || !spoilers::has_markers(&raw) {
            return raw;
        }
        let resolved = spoilers::resolve(&raw, surface, !*malformed);
        if resolved.omitted > 0
            && !diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::SpoilerOmitted)
        {
            diagnostics.push(spoiler_diagnostic(*malformed, &definition.label));
        }
        resolved.text
    };

    let text_children = if improved {
        html_breaks(children)
    } else {
        std::borrow::Cow::Borrowed(children.as_slice())
    };
    let mut representations = ClipboardPayload::default();
    let plain = match target {
        CopyTarget::Discord | CopyTarget::Reddit => {
            let (flavor, surface) = if target == CopyTarget::Discord {
                (Flavor::Discord, Surface::Discord)
            } else {
                (Flavor::Reddit, Surface::Reddit)
            };
            let raw = render_markdown(
                &text_children,
                MarkdownOptions {
                    flavor,
                    improved,
                    spoilers: spoiler_target,
                },
            );
            resolve(raw, surface)
        }
        // The HTML renderer supplies the only representation for HTML source.
        CopyTarget::HtmlSource => String::new(),
        _ => {
            let raw = render_text(
                &text_children,
                TextOptions {
                    profile,
                    slack_api: target == CopyTarget::SlackApi,
                    slack_paste: target == CopyTarget::SlackPaste,
                    whatsapp: target == CopyTarget::Whatsapp,
                    decorative_unicode: options.decorative_unicode
                        && matches!(
                            target,
                            CopyTarget::Facebook | CopyTarget::Twitter | CopyTarget::Telegram
                        ),
                    telegram: (target == CopyTarget::Telegram).then_some(if telegram_markdown {
                        Telegram::Markdown
                    } else {
                        Telegram::Plain
                    }),
                    improved,
                    spoilers: spoiler_target,
                    ..TextOptions::default()
                },
            );
            let surface = if telegram_markdown {
                Surface::TelegramMarkdown
            } else {
                Surface::Plain
            };
            resolve(raw, surface)
        }
    };
    representations.plain = plain;

    if target == CopyTarget::Telegram {
        let telegram = |mode| TextOptions {
            profile,
            telegram: Some(mode),
            improved,
            spoilers: spoiler_target,
            ..TextOptions::default()
        };
        if !improved && !representations.plain.is_empty() {
            representations.rtf = Some(render_text(children, telegram(Telegram::Rtf)));
        }
        let html = render_text(&text_children, telegram(Telegram::Html));
        representations.html = Some(resolve(html, Surface::TelegramHtml));
    } else if target == CopyTarget::Signal {
        let html = render_text(
            &text_children,
            TextOptions {
                signal: true,
                profile,
                improved,
                ..TextOptions::default()
            },
        );
        let fallback = signal_spoiler_fallback(&html);
        if let Some(fallback) = &fallback {
            representations.plain.clone_from(&fallback.plain);
            diagnostics.push(if fallback.malformed {
                diagnostic(
                    DiagnosticCode::SpoilerOmitted,
                    DiagnosticSeverity::Warning,
                    "A malformed Signal spoiler was omitted.",
                )
            } else {
                diagnostic(
                    DiagnosticCode::SpoilerOmitted,
                    DiagnosticSeverity::Info,
                    "Plain-text paste omits Signal spoilers.",
                )
            });
        }
        if !fallback.is_some_and(|f| f.malformed) {
            representations.signal = Some(html);
        }
    } else if definition.rich || target == CopyTarget::HtmlSource {
        let destination = match target {
            CopyTarget::RichText => Some(Destination::RichText),
            CopyTarget::Teams => Some(Destination::Teams),
            CopyTarget::Word => Some(Destination::Word),
            CopyTarget::SlackPaste => Some(Destination::SlackPaste),
            _ => None,
        };
        let rich = render_rich_html(children, source_url, destination, improved);
        if rich.depth_limited
            && !diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::InputLimitExceeded)
        {
            diagnostics.push(diagnostic(
                DiagnosticCode::InputLimitExceeded,
                DiagnosticSeverity::Warning,
                "Deeply nested HTML was flattened.",
            ));
        }
        if target == CopyTarget::HtmlSource {
            representations.plain = rich.html;
        } else {
            representations.html = Some(rich.html);
        }
    }

    if (definition.rich || target == CopyTarget::HtmlSource) && has_images(children) {
        diagnostics.push(diagnostic(
            DiagnosticCode::FormattingOmitted,
            DiagnosticSeverity::Info,
            "Images are represented as links.",
        ));
    }

    let output = &representations.plain;
    let weighted = (target == CopyTarget::Twitter).then(|| weighted_length(output));
    if weighted.is_some_and(|w| w > X_LIMIT) {
        diagnostics.push(diagnostic(
            DiagnosticCode::LengthExceeded,
            DiagnosticSeverity::Warning,
            if improved {
                "This exceeds the standard Twitter post limit of 280 weighted characters."
            } else {
                "This exceeds the standard X post limit of 280 weighted characters."
            },
        ));
    }

    MarkdownConversion {
        schema_version: 1,
        target,
        metrics: ConversionMetrics {
            source_code_units,
            output_length: weighted.unwrap_or_else(|| output.chars().count()),
            unit: if weighted.is_some() {
                MetricUnit::XWeightedCharacters
            } else {
                MetricUnit::CodePoints
            },
            limit: weighted.map(|_| X_LIMIT),
        },
        representations,
        diagnostics,
    }
}
