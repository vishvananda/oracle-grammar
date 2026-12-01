//! Constant terminal productions can reuse their elaborated meaning.
use super::{Class, Rule, RuleId, Sym, literal_inverse::closed};
use crate::parse::arena::{Arena, ValueId};
use crate::pattern::{Bindings, Pattern};
use std::sync::Arc;
// A large hot-loaded grammar can always use ordinary evaluation.
const COMPILE_NODES: usize = 131_072;
const PATTERN_NODES: usize = 128;
const PATTERN_DEPTH: usize = 24;

#[derive(Debug, Default)]
pub(crate) struct LiteralReads {
    entries: Vec<Option<ValueId>>,
    values: Option<Arc<Arena>>,
}

impl LiteralReads {
    pub(super) fn build(rules: &[Rule]) -> Self {
        let mut values = Arena::shared();
        let mut left = COMPILE_NODES;
        let entries = rules
            .iter()
            .map(|rule| Self::compile(rule, &mut left, &mut values))
            .collect();
        Self {
            entries,
            values: Some(Arc::new(values)),
        }
    }

    fn compile(rule: &Rule, left: &mut usize, values: &mut Arena) -> Option<ValueId> {
        let pattern = rule.sem.as_ref()?;
        if rule.alternatives.is_empty()
            || rule.alternatives.iter().any(|alternative| {
                alternative.holes.iter().any(Option::is_some)
                    || alternative.syms.iter().any(|sym| {
                        !matches!(
                            sym,
                            Sym::Word(_)
                                | Sym::Mark(_)
                                | Sym::Class(Class::SelfName | Class::Newline)
                        )
                    })
            })
        {
            return None;
        }
        if let Pattern::Value(value) = pattern {
            return values.import(value).ok();
        }
        let budget = (*left).min(PATTERN_NODES);
        let mut remaining = budget;
        let constant = closed(pattern, 0, PATTERN_DEPTH, &mut remaining);
        *left -= budget - remaining;
        if !constant {
            return None;
        }
        values.import(&pattern.fill(&Bindings::new(), 0).ok()?).ok()
    }

    pub(crate) fn value(&self, id: RuleId) -> Option<ValueId> {
        self.entries.get(id as usize).copied().flatten()
    }

    pub(crate) fn arena(&self) -> Arena {
        Arena::using(self.values.as_ref())
    }
}
