//! Rule dependencies of accepted derivations in the original source text.
use super::{Engine, Refusal};
use crate::grammar::{Grammar, RuleId};
use crate::model::value::Value;
use crate::parse::source_trace::{Forest, TraceId};
use crate::parse::{Counters, Parser, RuleSet};
use crate::tokens::Token;
use rustc_hash::FxHashMap;

const TRACE_LIMIT: usize = 1_000_000;
const SET_WORK_LIMIT: usize = 4_000_000;

fn declared(name: &str) -> &str {
    name.split_once('#').map_or(name, |(name, _)| name)
}

/// Per-face phrase grammar incidence. `required` includes a rule if at least
/// one accepted reading has no successful derivation that avoids it.
#[derive(Default, serde::Serialize)]
pub struct RuleUsage<'a> {
    pub observed: Vec<&'a str>,
    pub required: Vec<&'a str>,
}

#[derive(Default)]
pub(crate) struct Usage {
    observed: RuleSet,
    required: RuleSet,
}

impl Usage {
    /// All independent components must be parsed to read the full face.
    pub(crate) fn include(&mut self, component: Self) {
        self.observed.extend(component.observed);
        self.required.extend(component.required);
    }

    pub(crate) fn names(self, grammar: &Grammar) -> RuleUsage<'_> {
        let names = |ids: RuleSet| {
            let mut out: Vec<_> = ids
                .into_iter()
                .map(|id| declared(&grammar.rules[id as usize].name))
                .collect();
            out.sort_unstable();
            out
        };
        RuleUsage {
            observed: names(self.observed),
            required: names(self.required),
        }
    }
}

struct Dependencies<'a> {
    grammar: &'a Grammar,
    forest: &'a Forest,
    observed: RuleSet,
    required: FxHashMap<TraceId, RuleSet>,
    left: usize,
}

fn intersect(set: &mut RuleSet, other: &RuleSet) {
    set.retain(|rule| other.contains(rule));
}

impl Dependencies<'_> {
    fn charge(&mut self, work: usize) -> Result<(), Refusal> {
        self.left = self
            .left
            .checked_sub(work)
            .ok_or_else(|| Refusal::Limit("rule incidence set work limit".into()))?;
        Ok(())
    }

    fn visit(&mut self, first: TraceId, depth: usize) -> Result<(), Refusal> {
        if self.required.contains_key(&first) {
            return Ok(());
        }
        if depth > 512 {
            return Err(Refusal::Limit("rule incidence depth limit".into()));
        }
        let mut common: Option<RuleSet> = None;
        for choice in self.forest.choices(first) {
            self.charge(1)?;
            let node = self.forest.node(choice);
            let name = &self.grammar.rules[node.rule as usize].name;
            let id = self
                .grammar
                .names
                .get(declared(name))
                .copied()
                .unwrap_or(node.rule);
            self.observed.insert(id);
            let mut branch = RuleSet::from_iter([id]);
            for child in self.forest.children(choice) {
                self.visit(child.matched, depth + 1)?;
                self.charge(self.required[&child.matched].len() + 1)?;
                branch.extend(self.required[&child.matched].iter().copied());
            }
            if let Some(common) = &mut common {
                self.charge(common.len())?;
                intersect(common, &branch);
            } else {
                common = Some(branch);
            }
        }
        self.required.insert(first, common.unwrap_or_default());
        Ok(())
    }
}

impl Engine {
    /// Stable names of the loaded phrase rules, with anonymous groups folded
    /// into their declaring rules. Lexical classes are outside this inventory.
    pub fn phrase_rule_inventory(&self) -> (&str, Vec<&str>) {
        let mut names: Vec<_> = self
            .grammar
            .rules
            .iter()
            .map(|rule| declared(&rule.name))
            .collect();
        names.sort_unstable();
        names.dedup();
        (&self.grammar.fingerprint, names)
    }

    pub(crate) fn trace_rule_usage<T: PartialEq>(
        &self,
        rule: RuleId,
        tokens: &[Token],
        off: &RuleSet,
        steps: u64,
        mut bind: impl FnMut(&Value, &mut Counters) -> Result<Vec<T>, Refusal>,
    ) -> Result<(Vec<T>, Usage, Counters, bool), Refusal> {
        let mut limits = self.limits;
        limits.steps = steps.min(limits.steps);
        let mut parser = Parser::traced(&self.grammar, tokens, limits, TRACE_LIMIT);
        if !off.is_empty() {
            parser = parser.without(off);
        }
        let roots = parser.source_roots(rule).map_err(Refusal::Limit)?;
        let has_roots = !roots.is_empty();
        let mut counts = parser.counters.clone();
        let mut dependencies = Dependencies {
            grammar: &self.grammar,
            forest: parser.source_forest(),
            observed: RuleSet::default(),
            required: FxHashMap::default(),
            left: SET_WORK_LIMIT,
        };
        let mut readings = Vec::new();
        let mut required = Vec::<RuleSet>::new();
        for root in roots {
            let bound = match bind(&parser.source_value(root), &mut counts) {
                Ok(bound) if !bound.is_empty() => bound,
                Err(limit @ Refusal::Limit(_)) => return Err(limit),
                _ => continue,
            };
            dependencies.visit(root, 0)?;
            for reading in bound {
                let must = &dependencies.required[&root];
                if let Some(index) = readings.iter().position(|r| *r == reading) {
                    intersect(&mut required[index], must);
                } else {
                    if readings.len() == self.reading_limit {
                        return Err(Refusal::Limit("bound rule incidence reading limit".into()));
                    }
                    readings.push(reading);
                    required.push(must.clone());
                }
            }
        }
        let usage = Usage {
            observed: dependencies.observed,
            required: required.into_iter().flatten().collect(),
        };
        Ok((readings, usage, counts, has_roots))
    }
}

pub(crate) fn match_readings<T: PartialEq>(found: &[T], expected: &[T]) -> Result<(), Refusal> {
    if !found.is_empty()
        && found.iter().all(|reading| expected.contains(reading))
        && expected.iter().all(|reading| found.contains(reading))
    {
        return Ok(());
    }
    Err(Refusal::Binding(format!(
        "traced readings disagree with expected readings ({} traced, {} expected)",
        found.len(),
        expected.len()
    )))
}
