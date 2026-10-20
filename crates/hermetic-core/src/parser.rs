use std::collections::HashMap;
use std::fmt;

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use sha2::{Digest, Sha256};

use crate::model::{
    DocumentNode, DocumentNodeKind, FindingSeverity, PARSER_VERSION, ParseLimits, ParsedDocument,
    ShellDialect, SourceSpan, StepDefinition, ValidationFinding,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    InvalidUtf8,
    LimitExceeded { limit: &'static str, maximum: usize },
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUtf8 => formatter.write_str("runbook source must be valid UTF-8"),
            Self::LimitExceeded { limit, maximum } => {
                write!(
                    formatter,
                    "{limit} exceeds the limit of {maximum} bytes/items"
                )
            }
        }
    }
}

impl std::error::Error for ParseError {}

#[derive(Debug)]
struct OpenFence {
    info: String,
    start: usize,
    node_index: usize,
    execution_text: String,
    declaration: FenceDeclaration,
}

#[derive(Debug)]
enum FenceDeclaration {
    Inert,
    Invalid(ValidationFinding),
    Executable {
        dialect: ShellDialect,
        step_id: String,
    },
}

/// Parse a runbook once for rendering spans, validation, and extraction.
///
/// # Errors
///
/// Returns a request-level error for invalid UTF-8 or configured size/count
/// limits. Document-level grammar errors are retained as findings in the
/// returned snapshot so invalid documents can still be reviewed.
pub fn parse_runbook(input: &[u8], limits: ParseLimits) -> Result<ParsedDocument, ParseError> {
    if input.len() > limits.max_source_bytes {
        return Err(ParseError::LimitExceeded {
            limit: "source size",
            maximum: limits.max_source_bytes,
        });
    }
    let source = std::str::from_utf8(input).map_err(|_| ParseError::InvalidUtf8)?;
    let mut nodes = Vec::new();
    let mut node_stack: Vec<(TagEnd, usize)> = Vec::new();
    let mut open_fence = None;
    let mut steps = Vec::new();
    let mut findings = Vec::new();
    let mut seen_ids: HashMap<String, SourceSpan> = HashMap::new();

    for (event, range) in Parser::new_ext(source, Options::empty()).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                if let Some(kind) = node_kind(&tag) {
                    let node_index = nodes.len();
                    nodes.push(DocumentNode {
                        kind,
                        span: SourceSpan {
                            start: range.start,
                            end: range.end,
                        },
                    });
                    node_stack.push((tag.to_end(), node_index));
                    if let Tag::CodeBlock(CodeBlockKind::Fenced(info)) = tag {
                        let info = info.into_string();
                        let declaration = parse_fence_declaration(
                            &info,
                            SourceSpan {
                                start: range.start,
                                end: range.end,
                            },
                        );
                        open_fence = Some(OpenFence {
                            info,
                            start: range.start,
                            node_index,
                            execution_text: String::new(),
                            declaration,
                        });
                    }
                }
            }
            Event::Text(text) => {
                if let Some(fence) = &mut open_fence {
                    fence.execution_text.push_str(&text);
                }
            }
            Event::End(end) => {
                if end == TagEnd::CodeBlock
                    && let Some(fence) = open_fence.take()
                {
                    finish_fence(
                        fence,
                        range.end,
                        limits,
                        &mut nodes,
                        &mut steps,
                        &mut findings,
                        &mut seen_ids,
                    )?;
                }
                if let Some(position) = node_stack
                    .iter()
                    .rposition(|(expected, _)| *expected == end)
                {
                    let (_, node_index) = node_stack.remove(position);
                    nodes[node_index].span.end = range.end;
                }
            }
            Event::Html(_) | Event::InlineHtml(_) => nodes.push(DocumentNode {
                kind: DocumentNodeKind::Html,
                span: SourceSpan {
                    start: range.start,
                    end: range.end,
                },
            }),
            _ => {}
        }
    }

    if steps.is_empty() {
        findings.push(ValidationFinding {
            code: "no_executable_steps".into(),
            severity: FindingSeverity::Warning,
            source_span: None,
            message: "the document has no executable hermetic:step fences".into(),
        });
    }

    Ok(ParsedDocument {
        source: source.to_owned(),
        source_sha256: sha256_hex(input),
        parser_version: PARSER_VERSION.into(),
        nodes,
        steps,
        findings,
    })
}

fn finish_fence(
    fence: OpenFence,
    end: usize,
    limits: ParseLimits,
    nodes: &mut [DocumentNode],
    steps: &mut Vec<StepDefinition>,
    findings: &mut Vec<ValidationFinding>,
    seen_ids: &mut HashMap<String, SourceSpan>,
) -> Result<(), ParseError> {
    let span = SourceSpan {
        start: fence.start,
        end,
    };
    match fence.declaration {
        FenceDeclaration::Inert => {}
        FenceDeclaration::Invalid(mut finding) => {
            finding.source_span = Some(span);
            findings.push(finding);
        }
        FenceDeclaration::Executable { dialect, step_id } => {
            if fence.execution_text.len() > limits.max_execution_bytes_per_step {
                return Err(ParseError::LimitExceeded {
                    limit: "execution block size",
                    maximum: limits.max_execution_bytes_per_step,
                });
            }
            if steps.len() >= limits.max_steps {
                return Err(ParseError::LimitExceeded {
                    limit: "executable step count",
                    maximum: limits.max_steps,
                });
            }
            if fence.execution_text.as_bytes().contains(&0) {
                findings.push(ValidationFinding {
                    code: "nul_in_execution_text".into(),
                    severity: FindingSeverity::Error,
                    source_span: Some(span),
                    message: format!("step '{step_id}' contains a NUL byte"),
                });
            }
            if let Some(first_span) = seen_ids.get(&step_id) {
                findings.push(ValidationFinding {
                    code: "duplicate_step_id".into(),
                    severity: FindingSeverity::Error,
                    source_span: Some(span),
                    message: format!(
                        "step ID '{step_id}' duplicates the declaration at bytes {}..{}",
                        first_span.start, first_span.end
                    ),
                });
            } else {
                seen_ids.insert(step_id.clone(), span);
            }
            let ordinal = u32::try_from(steps.len()).expect("step limit fits in u32");
            steps.push(StepDefinition {
                step_id,
                ordinal,
                shell_dialect: dialect,
                source_span: span,
                execution_sha256: sha256_hex(fence.execution_text.as_bytes()),
                execution_text: fence.execution_text,
            });
            if let DocumentNodeKind::FencedCode { executable, .. } =
                &mut nodes[fence.node_index].kind
            {
                *executable = true;
            }
        }
    }
    nodes[fence.node_index].span.end = end;
    if let DocumentNodeKind::FencedCode { info, .. } = &nodes[fence.node_index].kind {
        debug_assert_eq!(info, &fence.info);
    }
    Ok(())
}

fn parse_fence_declaration(info: &str, span: SourceSpan) -> FenceDeclaration {
    let fields: Vec<_> = info.split_whitespace().collect();
    let marker_like = fields.iter().any(|field| field.starts_with("hermetic:"));
    if !marker_like {
        return FenceDeclaration::Inert;
    }
    if fields.len() != 3 || fields.get(1) != Some(&"hermetic:step") {
        return FenceDeclaration::Invalid(finding(
            "malformed_step_marker",
            span,
            "executable fence info must be exactly: bash hermetic:step id=<identifier>",
        ));
    }
    let dialect = match fields[0] {
        "bash" => ShellDialect::Bash,
        other => {
            return FenceDeclaration::Invalid(finding(
                "unsupported_shell",
                span,
                format!("unsupported executable shell dialect '{other}'"),
            ));
        }
    };
    let Some(step_id) = fields[2].strip_prefix("id=") else {
        return FenceDeclaration::Invalid(finding(
            "missing_step_id",
            span,
            "executable fence must declare id=<identifier>",
        ));
    };
    if !valid_step_id(step_id) {
        return FenceDeclaration::Invalid(finding(
            "invalid_step_id",
            span,
            "step ID must match [A-Za-z0-9][A-Za-z0-9_.-]{0,63}",
        ));
    }
    FenceDeclaration::Executable {
        dialect,
        step_id: step_id.into(),
    }
}

fn node_kind(tag: &Tag<'_>) -> Option<DocumentNodeKind> {
    match tag {
        Tag::Paragraph => Some(DocumentNodeKind::Paragraph),
        Tag::Heading { .. } => Some(DocumentNodeKind::Heading),
        Tag::BlockQuote(_) => Some(DocumentNodeKind::BlockQuote),
        Tag::List(_) => Some(DocumentNodeKind::List),
        Tag::Item => Some(DocumentNodeKind::ListItem),
        Tag::CodeBlock(CodeBlockKind::Fenced(info)) => Some(DocumentNodeKind::FencedCode {
            info: info.to_string(),
            executable: false,
        }),
        Tag::CodeBlock(CodeBlockKind::Indented) => Some(DocumentNodeKind::IndentedCode),
        Tag::HtmlBlock => Some(DocumentNodeKind::Html),
        _ => None,
    }
}

fn finding(
    code: impl Into<String>,
    span: SourceSpan,
    message: impl Into<String>,
) -> ValidationFinding {
    ValidationFinding {
        code: code.into(),
        severity: FindingSeverity::Error,
        source_span: Some(span),
        message: message.into(),
    }
}

fn valid_step_id(value: &str) -> bool {
    let bytes = value.as_bytes();
    (1..=64).contains(&bytes.len())
        && bytes[0].is_ascii_alphanumeric()
        && bytes[1..]
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'))
}

#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut result = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        write!(&mut result, "{byte:02x}").expect("writing to String cannot fail");
    }
    result
}
