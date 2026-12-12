use super::{
    CardReading, Characteristics, Counters, ENTRY_RULE, Engine, Names, Refusal, Room, RuleSet,
    charge,
};
use crate::engine::rule_usage::{Usage, match_readings};

impl Engine {
    pub(in crate::engine::card) fn dungeon_rule_usage(
        &self,
        name: &str,
        text: &str,
        context: &Characteristics,
        expected: &[CardReading],
    ) -> Result<Usage, Refusal> {
        let off = RuleSet::default();
        let parsed = self.parse_dungeon(name, text, context, &off)?;
        match_readings(&parsed.readings, expected)?;
        let mut lines = text.split_terminator('\n').peekable();
        let mut total = Counters::default();
        let mut usage = Usage::default();
        if lines.peek().is_some_and(|line| !line.contains(" — ")) {
            let header = lines.next().unwrap_or_default();
            let (expected, _) =
                self.parse_dungeon_entry(header, context, &off, self.limits.steps)?;
            let tokens = self
                .tokenize_oracle(header, &Names::for_card("", &[]))
                .map_err(Refusal::Lexical)?;
            let (found, part, work, _) = self.trace_rule_usage(
                self.grammar.names[ENTRY_RULE],
                &tokens,
                &off,
                self.limits.steps,
                |value, _| Ok(vec![value.clone()]),
            )?;
            match_readings(&found, &[expected])?;
            charge(&mut total, work, self.limits.steps)?;
            usage.include(part);
        }
        for line in lines {
            let room = Room::parse(line)?;
            let expected = self.parse_card_surface(
                name,
                room.text,
                context,
                None,
                &off,
                crate::parse::Search::Read,
            )?;
            let (found, part, work) = self.surface_rule_usage(
                name,
                room.text,
                context,
                None,
                self.limits.steps.saturating_sub(total.steps),
            )?;
            match_readings(&found, &expected.readings)?;
            charge(&mut total, work, self.limits.steps)?;
            usage.include(part);
        }
        Ok(usage)
    }
}
