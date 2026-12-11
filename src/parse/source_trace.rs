//! A forward parse forest, only built by the attributed-source parser.
//!
//! An edge belongs to a particular rule occurrence, not to an interned
//! semantic value. Equal readings share a choice without discarding the other
//! derivation. Unused partials and choices are bounded by the trace budget.
use super::{Parser, StoredReading, ValueId};
use crate::grammar::RuleId;
use crate::model::value::Value;
use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct TraceId(u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ChildId(u32);

#[derive(Debug)]
pub(crate) struct SourceRule {
    pub(crate) rule: RuleId,
    pub(crate) alternative: u32,
    pub(crate) tokens: Range<usize>,
    pub(crate) value: ValueId,
    children: ChildId,
    next: TraceId,
}

#[derive(Clone, Copy)]
pub(crate) struct SourceChild {
    pub(crate) symbol: usize,
    pub(crate) matched: TraceId,
    prev: ChildId,
}

#[derive(Default)]
pub(crate) struct Forest {
    rules: Vec<SourceRule>,
    children: Vec<SourceChild>,
    limit: usize,
}

impl Forest {
    pub(super) fn bounded(limit: usize) -> Self {
        Self {
            limit,
            ..Self::default()
        }
    }

    fn charge(&self) -> Result<(), String> {
        if self.rules.len() + self.children.len() >= self.limit {
            return Err("source trace limit".into());
        }
        Ok(())
    }

    pub(super) fn extend(
        &mut self,
        prev: ChildId,
        symbol: usize,
        matched: TraceId,
    ) -> Result<ChildId, String> {
        self.charge()?;
        self.children.push(SourceChild {
            symbol,
            matched,
            prev,
        });
        Ok(ChildId(self.children.len() as u32))
    }

    pub(super) fn rule(
        &mut self,
        rule: RuleId,
        alternative: u32,
        tokens: Range<usize>,
        reading: StoredReading,
        children: ChildId,
    ) -> Result<StoredReading, String> {
        self.charge()?;
        self.rules.push(SourceRule {
            rule,
            alternative,
            tokens,
            children,
            value: reading.value,
            next: TraceId::default(),
        });
        Ok(StoredReading {
            origin: TraceId(self.rules.len() as u32),
            ..reading
        })
    }

    pub(super) fn merge(&mut self, first: TraceId, added: TraceId) {
        // Each added match is new. Children may reference the first match
        // after this rule completes, but never the alternative on its own.
        let next = self.rules[first.0 as usize - 1].next;
        self.rules[added.0 as usize - 1].next = next;
        self.rules[first.0 as usize - 1].next = added;
    }

    pub(crate) fn node(&self, id: TraceId) -> &SourceRule {
        &self.rules[id.0 as usize - 1]
    }

    pub(crate) fn choices(&self, first: TraceId) -> impl Iterator<Item = TraceId> + '_ {
        std::iter::successors(Some(first), |id| {
            let next = self.node(*id).next;
            (next != TraceId::default()).then_some(next)
        })
    }

    /// Edges in reverse symbol order. Terminals are the gaps between children.
    pub(crate) fn children(&self, id: TraceId) -> impl Iterator<Item = SourceChild> + '_ {
        let present = |child: ChildId| (child != ChildId::default()).then_some(child);
        std::iter::successors(present(self.node(id).children), move |id| {
            present(self.children[id.0 as usize - 1].prev)
        })
        .map(|id| self.children[id.0 as usize - 1])
    }
}

impl Parser<'_, true> {
    pub(crate) fn source_roots(&mut self, rule: RuleId) -> Result<Vec<TraceId>, String> {
        let readings = self.whole_readings(rule)?;
        Ok(readings
            .iter()
            .filter_map(|r| (r.end == self.tokens.len()).then_some(r.origin))
            .collect())
    }

    pub(crate) fn source_value(&self, origin: TraceId) -> Value {
        self.values.materialize(self.source.node(origin).value)
    }

    pub(crate) fn source_forest(&self) -> &Forest {
        &self.source
    }

    pub(crate) fn source_handle(
        &self,
        id: TraceId,
        path: &[crate::display::path::WireStep],
    ) -> Option<ValueId> {
        self.values.source_handle(self.source.node(id).value, path)
    }

    pub(crate) fn source_children<'a, E>(
        &'a self,
        id: ValueId,
        emit: impl FnMut(crate::display::path::WireRef<'a>, ValueId) -> Result<(), E>,
    ) -> Result<(), E> {
        self.values.source_children(id, emit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parse::Limits, tokens::Token};

    #[test]
    fn source_forest_retains_aliases_and_literal_occurrences() {
        let engine = crate::test_support::engine();
        let grammar = &engine.grammar;
        let tokens = [Token::Word("blue".into())];
        let rule = grammar.names["adjective_color"];
        let mut plain = Parser::new(grammar, &tokens, Limits::default());
        let expected = plain.whole(rule).unwrap();
        let mut traced = Parser::traced(grammar, &tokens, Limits::default(), 128);
        let roots = traced.source_roots(rule).unwrap();
        assert_eq!(roots.len(), 1);
        assert_eq!(traced.source_value(roots[0]), *expected[0]);
        let forest = traced.source_forest();
        assert_eq!(forest.node(roots[0]).tokens, 0..1);
        let kids: Vec<_> = forest.children(roots[0]).collect();
        assert_eq!(kids.len(), 1);
        assert_eq!(kids[0].symbol, 0);
        assert_eq!(
            forest.node(kids[0].matched).rule,
            grammar.names["color_blue"]
        );
        assert_eq!(forest.node(kids[0].matched).tokens, 0..1);
        assert_eq!(forest.node(kids[0].matched).alternative, 0);
        assert_eq!(forest.choices(kids[0].matched).count(), 1);
        assert_eq!(
            Parser::traced(grammar, &tokens, Limits::default(), 0)
                .source_roots(rule)
                .unwrap_err(),
            "source trace limit"
        );
    }

    #[test]
    fn equal_readings_keep_alternative_edges() {
        let engine = crate::engine::Engine::load_with(&[(
            "source_trace_test".into(),
            "trace_example ::= trace_literal | trace_other\n\n/* @sem ManaColor::Blue */\ntrace_literal ::= \"blue\"\n\n/* @sem ManaColor::Blue */\ntrace_other ::= \"blue\"".into(),
        )])
        .unwrap();
        let grammar = &engine.grammar;
        let tokens = [Token::Word("blue".into())];
        let mut parser = Parser::traced(grammar, &tokens, Limits::default(), 128);
        let roots = parser.source_roots(grammar.names["trace_example"]).unwrap();
        assert_eq!(roots.len(), 1);
        let forest = parser.source_forest();
        let alternatives: Vec<_> = forest
            .choices(roots[0])
            .map(|id| {
                assert_eq!(forest.node(id).tokens, 0..1);
                forest
                    .node(forest.children(id).next().unwrap().matched)
                    .rule
            })
            .collect();
        assert_eq!(
            alternatives,
            [grammar.names["trace_literal"], grammar.names["trace_other"]]
        );
    }
}
