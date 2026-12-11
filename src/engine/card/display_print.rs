//! A bounded inverse uses the same forward attribution pass for verification.
use super::{CardInputContext, CardReading, Engine, dungeon, loyalty};
use crate::display::{
    AstPath, DisplayError, DisplayPrintLimits, FaceTemplate, NodeTemplate, PathStep,
};
use crate::model::{
    ir::Ability,
    value::{Value, to_value},
};

pub(in crate::engine::card) struct PrintBudget {
    pub(in crate::engine::card) render: u64,
    pub(in crate::engine::card) verify: u64,
    candidates: usize,
    pub(in crate::engine::card) beam: usize,
}

impl PrintBudget {
    fn new(limits: DisplayPrintLimits) -> Self {
        Self {
            render: limits.render_work,
            verify: limits.verify_steps,
            candidates: limits.candidates,
            beam: limits.beam,
        }
    }

    pub(in crate::engine::card) fn candidate(&mut self) -> Result<(), DisplayError> {
        if self.verify == 0 || self.candidates == 0 {
            return Err(DisplayError::LimitExceeded(
                "display verification candidate or work limit".into(),
            ));
        }
        self.candidates -= 1;
        Ok(())
    }

    pub(in crate::engine::card) fn rendered(
        &mut self,
        printed: &crate::engine::Enumerated,
    ) -> Result<(), DisplayError> {
        self.render = self.render.saturating_sub(printed.work.effort());
        if printed.work_exhausted {
            return Err(DisplayError::LimitExceeded(
                "display render work limit".into(),
            ));
        }
        Ok(())
    }
}

impl Engine {
    /// Print a standalone ability and attribute the verified spelling.
    pub fn print_display_ability(
        &self,
        name: &str,
        ability: &Ability,
        context: &CardInputContext,
        key: &[String],
        limits: DisplayPrintLimits,
    ) -> Result<NodeTemplate, DisplayError> {
        let ability = to_value(ability)
            .map_err(|error| DisplayError::UnsupportedAttribution(error.to_string()))?;
        let reading = CardReading {
            abilities: Value::Array(vec![ability]),
            notes: Vec::new(),
        };
        self.print_display_node(
            name,
            &reading,
            context,
            &AstPath(vec![PathStep::Index(0)]),
            key,
            limits,
        )
    }

    /// Print and verify in the owning face's scope once, including any modes or
    /// quoted abilities. Use `FaceTemplate::at` for individual nested views.
    pub fn print_display(
        &self,
        name: &str,
        reading: &CardReading,
        context: &CardInputContext,
        key: &[String],
        limits: DisplayPrintLimits,
    ) -> Result<FaceTemplate, DisplayError> {
        self.print_display_in(name, reading, context, None, key, limits)
    }

    /// Verify a contextual node in its owner, without treating its isolated
    /// wording as a standalone rule. The key belongs to that owning reading.
    pub fn print_display_node(
        &self,
        name: &str,
        reading: &CardReading,
        context: &CardInputContext,
        node: &AstPath,
        key: &[String],
        limits: DisplayPrintLimits,
    ) -> Result<NodeTemplate, DisplayError> {
        self.print_display_in(name, reading, context, Some(node), key, limits)?
            .at(node)
    }

    fn print_display_in(
        &self,
        name: &str,
        reading: &CardReading,
        context: &CardInputContext,
        node: Option<&AstPath>,
        key: &[String],
        limits: DisplayPrintLimits,
    ) -> Result<FaceTemplate, DisplayError> {
        if name.len() > 4096 || key.len() > 4096 || key.iter().any(|entry| entry.len() > 512) {
            return Err(DisplayError::LimitExceeded(
                "display print input limits".into(),
            ));
        }
        if !(1..=128).contains(&limits.beam)
            || !(1..=128).contains(&limits.candidates)
            || limits.render_work == 0
            || limits.verify_steps == 0
        {
            return Err(DisplayError::LimitExceeded(
                "display print work limits".into(),
            ));
        }
        crate::display::bounded_reading(reading)?;
        let wanted = reading
            .canonical()
            .map_err(DisplayError::UnsupportedAttribution)?;
        let mut budget = PrintBudget::new(limits);
        if dungeon::is_dungeon(&context.characteristics) {
            let template = self.print_dungeon_display(name, &wanted, context, key, &mut budget)?;
            if let Some(node) = node {
                template.node_range(node)?;
            }
            return Ok(template);
        }
        self.print_card_display(name, &wanted, context, node, key, &mut budget)
    }

    pub(in crate::engine::card) fn print_card_display(
        &self,
        name: &str,
        wanted: &CardReading,
        context: &CardInputContext,
        node: Option<&AstPath>,
        key: &[String],
        budget: &mut PrintBudget,
    ) -> Result<FaceTemplate, DisplayError> {
        if !key.iter().all(|step| {
            step.rsplit_once('.').is_some_and(|(name, index)| {
                self.grammar.names.get(name).is_some_and(|&rule| {
                    index.parse::<usize>().is_ok_and(|index| {
                        index < self.grammar.rules[rule as usize].alternatives.len()
                    })
                })
            })
        }) {
            return Err(DisplayError::InvalidKey);
        }
        let root = self
            .card_root()
            .map_err(DisplayError::UnsupportedAttribution)?;
        let types = self
            .card_context(&context.characteristics)
            .map_err(DisplayError::LimitExceeded)?;
        let bare = loyalty::prefers_bare(&types, key);
        let mut tried = rustc_hash::FxHashSet::default();
        let mut cut = false;
        let mut attribution_failure = None;
        let written_forms = if key.is_empty() {
            &[false, true][..]
        } else {
            &[true][..]
        };
        for (ranking, written) in self
            .style
            .print_rankings(key)
            .iter()
            .flat_map(|&ranking| written_forms.iter().map(move |&written| (ranking, written)))
        {
            let surfaces = self
                .card_surfaces_with_source(wanted, context, written)
                .map_err(DisplayError::UnsupportedAttribution)?;
            let printed = self
                .enumerate_bounded(
                    root,
                    &surfaces,
                    (name, &types),
                    (budget.beam, key, true, budget.render, ranking),
                )
                .map_err(DisplayError::UnsupportedAttribution)?;
            budget.rendered(&printed)?;
            cut |= printed.cut;
            for text in printed
                .texts
                .into_iter()
                .flat_map(|text| loyalty::spellings(text, bare))
            {
                if tried.contains(&text) {
                    continue;
                }
                budget.candidate()?;
                match self.display_source_budgeted(
                    name,
                    &text,
                    context,
                    wanted,
                    &mut budget.verify,
                    node,
                ) {
                    Ok(template) => return Ok(template),
                    Err(DisplayError::ReadingNotFound | DisplayError::InvalidSource(_)) => {}
                    Err(why @ DisplayError::LimitExceeded(_)) => return Err(why),
                    Err(why) => attribution_failure = Some(why),
                }
                tried.insert(text);
            }
        }
        if cut {
            return Err(DisplayError::LimitExceeded(
                "display render beam limit".into(),
            ));
        }
        Err(attribution_failure.unwrap_or(DisplayError::NoVerifiedSpelling))
    }
}
