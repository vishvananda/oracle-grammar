use super::{CardInputContext, CardReading, Engine, dungeon, permanent_spell_source};
use crate::display::{AstPath, DisplayError, FaceTemplate, NodeTemplate, project::Project};
use crate::parse::{Parser, RuleSet};
use crate::tokens::{self, Names};

impl Engine {
    /// All replaceable display spellings, including loaded custom creature types.
    pub fn display_vocabulary(&self) -> &[crate::display::VocabularyEntry] {
        &self.display_words().entries
    }

    fn display_words(&self) -> &crate::display::vocabulary::Vocabulary {
        self.display_vocabulary
            .get_or_init(|| crate::display::vocabulary::Vocabulary::build(&self.grammar))
    }

    /// Attribute unchanged source text to an explicitly selected card reading.
    /// This uses forward parsing, not inverse printing or word substitution.
    pub fn display_source(
        &self,
        name: &str,
        text: &str,
        context: &CardInputContext,
        reading: &CardReading,
    ) -> Result<FaceTemplate, DisplayError> {
        self.display_source_in(name, text, context, reading, None)
    }

    /// Attribute a single written node in its owner's source and binding context.
    pub fn display_source_node(
        &self,
        name: &str,
        text: &str,
        context: &CardInputContext,
        reading: &CardReading,
        node: &AstPath,
    ) -> Result<NodeTemplate, DisplayError> {
        self.display_source_in(name, text, context, reading, Some(node))?
            .at(node)
    }

    fn display_source_in(
        &self,
        name: &str,
        text: &str,
        context: &CardInputContext,
        reading: &CardReading,
        node: Option<&AstPath>,
    ) -> Result<FaceTemplate, DisplayError> {
        if text.len() > 65_536 || name.len() > 4096 {
            return Err(DisplayError::LimitExceeded("card text byte limit".into()));
        }
        let mut remaining = self.limits.steps;
        crate::display::bounded_reading(reading)?;
        let wanted = reading
            .canonical()
            .map_err(DisplayError::UnsupportedAttribution)?;
        if dungeon::is_dungeon(&context.characteristics) {
            return self.display_dungeon_source(name, text, context, &wanted, &mut remaining);
        }
        self.display_source_budgeted(name, text, context, &wanted, &mut remaining, node)
    }

    pub(super) fn display_source_budgeted(
        &self,
        name: &str,
        text: &str,
        context: &CardInputContext,
        wanted: &CardReading,
        remaining: &mut u64,
        node: Option<&AstPath>,
    ) -> Result<FaceTemplate, DisplayError> {
        if text.len() > 65_536 || name.len() > 4096 {
            return Err(DisplayError::LimitExceeded("card text byte limit".into()));
        }
        let types = self
            .card_context(&context.characteristics)
            .map_err(DisplayError::LimitExceeded)?;
        let visible = self
            .card_input_context(
                name,
                text,
                &context.characteristics,
                context.printed_power_toughness.clone(),
            )
            .map_err(|why| DisplayError::InvalidSource(super::Refusal::Binding(why)))?;
        if visible.station_animation.is_some()
            && visible.station_animation != context.station_animation
        {
            return Err(DisplayError::InvalidSource(super::Refusal::Binding(
                "visible Station reminder disagrees with supplied layout".into(),
            )));
        }
        let names = Names::for_card(name, &types);
        let root = self
            .card_root()
            .map_err(DisplayError::UnsupportedAttribution)?;
        let mut off = RuleSet::default();
        if let Some(wrapper) = self.grammar.names.get("line_station_explicit") {
            off.insert(*wrapper);
        }
        let tokenize = |meld| {
            tokens::tokenize_spanned(
                text,
                &names,
                &self.grammar.vocabulary,
                &self.grammar.presentation_labels,
                meld,
            )
            .map_err(|why| DisplayError::InvalidSource(super::Refusal::Lexical(why)))
        };
        let mut scoped = None;
        loop {
            let mut limits = self.limits;
            limits.steps = limits.steps.min(*remaining);
            let (tokens, spans) = tokenize(scoped)?;
            let mut parser = Parser::traced(&self.grammar, &tokens, limits, 250_000).without(&off);
            let roots = parser.source_roots(root);
            *remaining = remaining.saturating_sub(parser.counters.steps);
            let roots = roots.map_err(DisplayError::LimitExceeded)?;
            if roots.is_empty()
                && scoped.is_none()
                && let Some(meld) = context.meld.as_ref().filter(|meld| meld.valid_for(name))
            {
                scoped = Some(meld);
                continue;
            }
            let mut counters = parser.counters.clone();
            let mut matching = Vec::new();
            for root in roots {
                let value = parser.source_value(root);
                match self.bind_card_notes(
                    name,
                    &value,
                    (&context.characteristics, Some(context)),
                    &mut counters,
                    (permanent_spell_source(&types), limits.steps),
                    None,
                ) {
                    Ok(readings) if readings.contains(wanted) => matching.push((root, value)),
                    Err(super::Refusal::Limit(why)) => {
                        return Err(DisplayError::LimitExceeded(why));
                    }
                    _ => {}
                }
            }
            *remaining = remaining.saturating_sub(counters.steps - parser.counters.steps);
            let mut project = Project::new(&self.grammar, self.display_words(), &parser, &tokens);
            let mut template = None;
            let mut gaps = Vec::new();
            for (root, value) in matching {
                let next = project.face(
                    root,
                    text,
                    &spans,
                    &value["abilities"],
                    &wanted.abilities,
                    &mut gaps,
                )?;
                if let Some(prior) = &mut template {
                    crate::display::project::merge_faces(prior, next)?;
                } else {
                    template = Some(next);
                }
            }
            let mut template = template.ok_or(DisplayError::ReadingNotFound)?;
            let range = node.map(|node| template.node_range(node)).transpose()?;
            crate::display::project::verify_gaps(&template, gaps, range.as_ref())?;
            crate::display::vocabulary::finish_word_forms(&mut template);
            return Ok(template);
        }
    }
}
