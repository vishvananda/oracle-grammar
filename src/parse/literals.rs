//! Evaluate a compiled terminal-only rule in grammar order.
use super::{Parser, StoredReading, ValueId, prefix::PrefixProgress};
use crate::grammar::{Class, Rule, RuleId, Sym};
use crate::tokens::Token;

impl Parser<'_> {
    pub(super) fn literal_rule(
        &mut self,
        id: RuleId,
        rule: &Rule,
        candidates: &[u32],
        at: usize,
        whole: bool,
        value: ValueId,
    ) -> Result<Vec<StoredReading>, String> {
        let mut readings: Vec<StoredReading> = Vec::new();
        let prefixes = self.prefix_spans(id);
        let mut previous = PrefixProgress::default();
        for index in candidates {
            let Some(consumed) = self.prefix(prefixes, *index, at, &mut previous)? else {
                continue;
            };
            let mut pos = at + consumed;
            for sym in &rule.alternatives[*index as usize].syms[consumed..] {
                self.counters.steps += 1;
                if self.counters.steps > self.limits.steps {
                    return Err("step limit".into());
                }
                self.max_read = self.max_read.max(pos);
                let matched = if *sym == Sym::Class(Class::SelfName) {
                    matches!(self.tokens.get(pos), Some(Token::SelfName(_)))
                } else {
                    self.terminal(sym, pos).is_some()
                };
                if !matched {
                    break;
                }
                pos += 1;
                self.furthest = self.furthest.max(pos);
                self.sub_furthest = self.sub_furthest.max(pos);
            }
            if pos - at == rule.alternatives[*index as usize].syms.len()
                && (!whole || pos == self.tokens.len())
                && !readings.iter().any(|reading| reading.end == pos)
            {
                readings.push(StoredReading { end: pos, value });
                if readings.len() > self.limits.readings {
                    return Err(format!("reading limit at {} token {at}", rule.name));
                }
            }
        }
        Ok(readings)
    }
}
