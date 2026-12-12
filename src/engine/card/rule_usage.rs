use super::{CardInputContext, CardReading, Characteristics, Engine, Refusal, dungeon};
use crate::engine::permanent_spell_source;
use crate::engine::rule_usage::{RuleUsage, Usage, match_readings};
use crate::parse::Counters;
use crate::tokens::Names;

impl Engine {
    /// Map the phrase rules behind every reading of a source face, including
    /// its presentation notes. Refuse to map a face if the traced readings do
    /// not agree with the immutable outcome supplied by the caller.
    pub fn face_rule_usage(
        &self,
        name: &str,
        text: &str,
        context: &CardInputContext,
        expected: &[CardReading],
    ) -> Result<RuleUsage<'_>, Refusal> {
        let usage = if dungeon::is_dungeon(&context.characteristics) {
            self.dungeon_rule_usage(name, text, &context.characteristics, expected)?
        } else {
            let (found, usage, _) = self.surface_rule_usage(
                name,
                text,
                &context.characteristics,
                Some(context),
                self.limits.steps,
            )?;
            match_readings(&found, expected)?;
            usage
        };
        Ok(usage.names(&self.grammar))
    }

    pub(super) fn surface_rule_usage(
        &self,
        name: &str,
        text: &str,
        characteristics: &Characteristics,
        source: Option<&CardInputContext>,
        mut steps: u64,
    ) -> Result<(Vec<CardReading>, Usage, Counters), Refusal> {
        if text.len() > 65_536 || name.len() > 4096 {
            return Err(Refusal::Limit("card text byte limit".into()));
        }
        let types = self.card_context(characteristics).map_err(Refusal::Limit)?;
        let names = Names::for_card(name, &types);
        let root = self.card_root().map_err(Refusal::Binding)?;
        let off = self
            .grammar
            .names
            .get("line_station_explicit")
            .copied()
            .into_iter()
            .collect();
        let mut tokens = self
            .tokenize_oracle(text, &names)
            .map_err(Refusal::Lexical)?;
        let mut meld = source
            .and_then(|source| source.meld.as_ref())
            .filter(|meld| meld.valid_for(name));
        loop {
            let (readings, usage, counts, has_roots) =
                self.trace_rule_usage(root, &tokens, &off, steps, |value, counts| {
                    self.bind_card_notes(
                        name,
                        value,
                        (characteristics, source),
                        counts,
                        (permanent_spell_source(&types), steps),
                        None,
                    )
                })?;
            if !has_roots && let Some(meld) = meld.take() {
                let scoped = self
                    .tokenize_oracle_with_meld(text, &names, Some(meld))
                    .map_err(Refusal::Lexical)?;
                if scoped != tokens {
                    steps = steps.saturating_sub(counts.steps);
                    tokens = scoped;
                    continue;
                }
            }
            return Ok((readings, usage, counts));
        }
    }
}
