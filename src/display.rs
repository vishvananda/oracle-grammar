//! Display data is an optional companion to the AST, not a rules operand.
mod address;
mod agreement;
mod branches;
pub(crate) mod path;
pub use path::{AstPath, PathStep};
mod presentation;
pub(crate) mod project;
pub(crate) mod vocabulary;
pub use vocabulary::{VocabularyEntry, VocabularyKind};

use serde::{Deserialize, Serialize};
use std::ops::Range;

pub const FORMAT_VERSION: u32 = 1;

/// Exact Oracle text and its display annotations for one selected reading.
/// Ranges address UTF-8 bytes in `text`, including all original whitespace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaceTemplate {
    pub format_version: u32,
    pub schema_version: u32,
    pub grammar: String,
    pub text: String,
    /// Token byte ranges ordered by source position.
    pub tokens: Vec<Range<usize>>,
    /// Node occurrences ordered by typed path, then source position.
    pub nodes: Vec<DisplayNode>,
    /// Attributions ordered by source position.
    pub spans: Vec<DisplaySpan>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayNode {
    pub path: AstPath,
    pub kind: DisplayNodeKind,
    pub bytes: Range<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisplayNodeKind {
    Ability,
    Mode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplaySpan {
    pub bytes: Range<usize>,
    pub operands: Vec<AstPath>,
    /// Face-relative addresses that a nested node uses through its owner.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enclosing_operands: Vec<AstPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub article: Option<Range<usize>>,
    pub role: DisplayRole,
}

/// A view of one node, with byte ranges and operand paths relative to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeTemplate {
    pub text: String,
    pub tokens: Vec<Range<usize>>,
    pub spans: Vec<DisplaySpan>,
}

impl FaceTemplate {
    pub(crate) fn node_range(&self, path: &AstPath) -> Result<Range<usize>, DisplayError> {
        let start = self.nodes.partition_point(|node| &node.path < path);
        let mut matching = self.nodes[start..]
            .iter()
            .take_while(|node| &node.path == path);
        let node = matching.next().ok_or_else(|| {
            DisplayError::UnsupportedAttribution("node has no independent source range".into())
        })?;
        // Different aliases can wrap one source node. A range that contains
        // them all can present it. Disjoint ranges are not a standalone node.
        let mut bytes = node.bytes.clone();
        for other in matching {
            let range = &other.bytes;
            if range.start <= bytes.start && range.end >= bytes.end {
                bytes = range.clone();
            } else if range.start >= bytes.end
                && self
                    .text
                    .get(bytes.end..range.start)
                    .is_some_and(|gap| gap.trim().is_empty())
            {
                // Adjacent written clauses can be one verified AST ability
                // after binding. Preserve the intervening original spacing.
                bytes.end = range.end;
            } else if range.start < bytes.start || range.end > bytes.end {
                return Err(DisplayError::UnsupportedAttribution(
                    "node consists of multiple source pieces".into(),
                ));
            }
        }
        Ok(bytes)
    }

    pub fn at(&self, path: &AstPath) -> Result<NodeTemplate, DisplayError> {
        let bytes = self.node_range(path)?;
        let text = self.text.get(bytes.clone()).ok_or_else(|| {
            DisplayError::UnsupportedAttribution("invalid source byte range".into())
        })?;
        let start = self
            .spans
            .partition_point(|span| span.bytes.start < bytes.start);
        let spans = self.spans[start..]
            .iter()
            .take_while(|span| span.bytes.start < bytes.end)
            .filter_map(|span| {
                if span.bytes.end > bytes.end {
                    return None;
                }
                let mut operands = Vec::new();
                let mut enclosing_operands = Vec::new();
                for operand in &span.operands {
                    if let Some(relative) = operand.relative_to(path) {
                        operands.push(relative);
                    } else {
                        enclosing_operands.push(operand.clone());
                    }
                }
                Some(DisplaySpan {
                    bytes: span.bytes.start - bytes.start..span.bytes.end - bytes.start,
                    operands,
                    enclosing_operands,
                    article: span
                        .article
                        .as_ref()
                        .filter(|a| a.start >= bytes.start && a.end <= bytes.end)
                        .map(|a| a.start - bytes.start..a.end - bytes.start),
                    role: span.role.clone(),
                })
            })
            .collect();
        let start = self
            .tokens
            .partition_point(|token| token.start < bytes.start);
        let tokens = self.tokens[start..]
            .iter()
            .take_while(|token| token.start < bytes.end)
            .filter(|token| token.end <= bytes.end)
            .map(|token| token.start - bytes.start..token.end - bytes.start)
            .collect();
        Ok(NodeTemplate {
            text: text.to_owned(),
            tokens,
            spans,
        })
    }
}

/// Aggregate work ceilings for the opt-in inverse display path.
#[derive(Debug, Clone, Copy)]
pub struct DisplayPrintLimits {
    pub render_work: u64,
    pub verify_steps: u64,
    pub candidates: usize,
    pub beam: usize,
}

impl Default for DisplayPrintLimits {
    fn default() -> Self {
        Self {
            render_work: 1_000_000,
            verify_steps: 2_000_000,
            candidates: 16,
            beam: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DisplayRole {
    Color { value: String, form: WordForm },
    BasicLandType { value: String, form: WordForm },
    CreatureType { value: String, form: WordForm },
    ProtectedName,
    SourceName,
    GrantingName,
    Label,
    Reminder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WordForm {
    Singular,
    Plural,
    Invariant,
    Non,
    Walk,
}

#[derive(Debug, Clone)]
pub enum DisplayError {
    LimitExceeded(String),
    InvalidSource(crate::engine::Refusal),
    ReadingNotFound,
    NoVerifiedSpelling,
    InvalidKey,
    ConflictingAttribution(String),
    UnsupportedAttribution(String),
}

impl std::fmt::Display for DisplayError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::LimitExceeded(why) | Self::UnsupportedAttribution(why) => out.write_str(why),
            Self::InvalidSource(why) => why.fmt(out),
            Self::ReadingNotFound => out.write_str("source does not have the selected reading"),
            Self::NoVerifiedSpelling => {
                out.write_str("no verified spelling for the selected reading")
            }
            Self::InvalidKey => out.write_str("invalid display print production key"),
            Self::ConflictingAttribution(detail) => {
                write!(
                    out,
                    "equivalent readings disagree about source attribution at {detail}"
                )
            }
        }
    }
}

impl std::error::Error for DisplayError {}

impl From<crate::engine::Refusal> for DisplayError {
    fn from(refusal: crate::engine::Refusal) -> Self {
        match refusal {
            crate::engine::Refusal::Limit(why) => Self::LimitExceeded(why),
            why => Self::InvalidSource(why),
        }
    }
}

pub(crate) fn bounded_reading(reading: &crate::engine::CardReading) -> Result<(), DisplayError> {
    use crate::model::value::Value;
    let failed = || DisplayError::LimitExceeded("display AST size or depth limit".into());
    if reading.notes.len() > 256 {
        return Err(failed());
    }
    let mut stack = vec![(&reading.abilities, 0u16)];
    let mut budget = 262_144usize;
    while let Some((value, depth)) = stack.pop() {
        if depth > 192 {
            return Err(failed());
        }
        budget = budget.checked_sub(1).ok_or_else(failed)?;
        match value {
            Value::Array(items) => {
                if items.len() > budget.saturating_sub(stack.len()) {
                    return Err(failed());
                }
                stack.extend(items.iter().map(|item| (item, depth + 1)));
            }
            Value::Object(fields) => {
                if fields.len() > budget.saturating_sub(stack.len()) {
                    return Err(failed());
                }
                for (field, child) in fields {
                    budget = budget.checked_sub(field.len()).ok_or_else(failed)?;
                    stack.push((child, depth + 1));
                }
            }
            Value::String(text) => budget = budget.checked_sub(text.len()).ok_or_else(failed)?,
            _ => {}
        }
    }
    Ok(())
}
