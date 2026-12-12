//! Card surfaces use the shared enumerator, matcher and derivation replay.
use super::{CardInputContext, CardNote, CardReading, Engine, LayoutReminder, dungeon, loyalty};
use crate::engine::Enumerated;
use crate::engine::ability_joins::has_joined_events;
use crate::engine::spell_paragraphs::can_split_reminded_spell;
use crate::style::PrintRanking;

impl Engine {
    pub fn enumerate_card_with_source(
        &self,
        name: &str,
        reading: &CardReading,
        context: &CardInputContext,
        cap: usize,
        key: &[String],
    ) -> Result<Enumerated, String> {
        if dungeon::is_dungeon(&context.characteristics) {
            return self.enumerate_card(name, reading, &context.characteristics, cap, key);
        }
        if cap == 0 || cap > 4096 {
            return Err("card print candidate limit".into());
        }
        if name.len() > 4096 {
            return Err("card name byte limit".into());
        }
        let types = self.card_context(&context.characteristics)?;

        self.enumerated_surfaces(
            self.card_root()?,
            &self.card_surfaces_with_source(reading, context, !key.is_empty())?,
            name,
            &types,
            (cap, key, PrintRanking::Default),
        )
    }

    pub fn print_card_keyed_with_source(
        &self,
        name: &str,
        reading: &CardReading,
        context: &CardInputContext,
        key: &[String],
    ) -> Result<Option<String>, String> {
        if dungeon::is_dungeon(&context.characteristics) {
            return self.print_card_keyed(name, reading, &context.characteristics, key);
        }
        let wanted = reading.canonical()?;
        if name.len() > 4096 {
            return Err("card name byte limit".into());
        }
        let types = self.card_context(&context.characteristics)?;
        let bare = loyalty::prefers_bare(&types, key);
        let apart_printing = (8, key, self.style.print_rankings(key));
        let mut memo = None;
        let mut verify = crate::render::memo::remember_rejections(|text| {
            let accepted =
                self.reads_as_card_with_source(name, text, &wanted, context, memo.as_mut());
            if !accepted && memo.is_none() {
                memo = Some(crate::parse::ParseMemo::default());
            }
            accepted
        });
        if key.is_empty()
            && wanted.notes.is_empty()
            && let Some(text) = self.sentence_text(
                (name, &types),
                &wanted.abilities,
                PrintRanking::Default,
                false,
            )
            && verify(&text)
        {
            return Ok(Some(text));
        }
        let independent = wanted.notes.is_empty()
            && wanted
                .abilities
                .as_array()
                .is_some_and(|items| (2..=8).contains(&items.len()));
        let tried_apart = independent
            && bare
            && wanted
                .abilities
                .as_array()
                .is_some_and(|items| items.iter().all(|ability| ability["kind"] == "Activated"));
        if tried_apart
            && let Some(text) = self
                .verified_apart(name, &wanted.abilities, &types, apart_printing, None)?
                .and_then(|text| loyalty::spellings(text, bare).find(|text| verify(text)))
        {
            return Ok(Some(text));
        }
        let surfaces = self.card_surfaces_with_source(&wanted, context, !key.is_empty())?;
        // Mixed abilities can share a chosen X. For targeted abilities
        // the whole-card ranking also keeps the "where X is" spelling.
        let compatible = wanted.abilities.as_array().is_some_and(|items| {
            items.len() == 1
                || independent
                    && matches!(items[0]["kind"].as_str(), Some("Triggered" | "Activated"))
                    && items.iter().all(|a| {
                        a["kind"] == items[0]["kind"]
                            && a["args"]["announcement"]["targets"]
                                .as_array()
                                .is_some_and(Vec::is_empty)
                            && a["args"]["announcement"]["modes"].is_null()
                    })
        });
        let compose = (compatible && key.is_empty() && wanted.notes.is_empty() && !tried_apart)
            .then_some(&wanted.abilities);
        let printed =
            self.verify_card_surfaces(name, &types, &surfaces, key, compose, &mut verify)?;
        if printed.is_some() || !key.is_empty() {
            return Ok(printed);
        }
        if can_split_reminded_spell(&wanted.abilities) || has_joined_events(&wanted.abilities) {
            // Merged abilities can need their separate printed clauses.
            let surfaces = self.card_surfaces_with_source(&wanted, context, true)?;
            if let Some(text) =
                self.verify_card_surfaces(name, &types, &surfaces, key, None, &mut verify)?
            {
                return Ok(Some(text));
            }
        }
        // Compose the independent layout prefix with a verified ability body.
        if let [CardNote::LayoutReminder(LayoutReminder::OngoingScheme)] = wanted.notes.as_slice()
            && let Some(&root) = self.grammar.names.get("ongoing_scheme_header")
        {
            let layout = crate::model::value::to_value(LayoutReminder::OngoingScheme)
                .map_err(|error| error.to_string())?;
            let headers = self.enumerated_surfaces(
                root,
                &[layout],
                name,
                &types,
                (1, &[], PrintRanking::Default),
            )?;
            let body = CardReading {
                abilities: wanted.abilities.clone(),
                notes: Vec::new(),
            };
            if let Some(header) = headers.texts.into_iter().next()
                && let Some(body) = self.print_card_keyed_with_source(name, &body, context, &[])?
            {
                let text = format!("{header}\n{body}");
                if verify(&text) {
                    return Ok(Some(text));
                }
            }
        }
        // Independently printable abilities can exhaust a shared candidate
        // beam. Recheck the combined text with the original source context.
        if independent && !tried_apart {
            let text =
                self.verified_apart(name, &wanted.abilities, &types, apart_printing, None)?;
            return Ok(
                text.and_then(|text| loyalty::spellings(text, bare).find(|text| verify(text)))
            );
        }
        Ok(None)
    }

    pub fn card_key_of_with_source(
        &self,
        name: &str,
        reading: &CardReading,
        context: &CardInputContext,
        text: &str,
        ordered: bool,
    ) -> Result<Option<Vec<String>>, String> {
        if dungeon::is_dungeon(&context.characteristics) {
            return self.card_key_of(name, reading, &context.characteristics, text, ordered);
        }
        if name.len() > 4096 || text.len() > 65_536 {
            return Err("card text byte limit".into());
        }
        reading.canonical()?;
        let types = self.card_context(&context.characteristics)?;
        let (root, surfaces) = (
            self.card_root()?,
            self.card_surfaces_with_source(reading, context, true)?,
        );
        let names = crate::tokens::Names::for_card(name, &types);
        let target = self.tokenize_oracle(text, &names)?;
        let key = self.surface_key_for_tokens(root, &surfaces, &names, text, &target, ordered)?;
        let key = match context.meld.as_ref().filter(|meld| meld.valid_for(name)) {
            Some(meld) if key.is_none() => {
                let target = self.tokenize_oracle_with_meld(text, &names, Some(meld))?;
                self.surface_key_for_tokens(root, &surfaces, &names, text, &target, ordered)?
            }
            _ => key,
        };
        if key.is_some() || !ordered {
            return Ok(key);
        }
        // Exact default wording needs no derivation choices. The default
        // printer has already verified this text against the current reading.
        let default = self.print_card_keyed_with_source(name, reading, context, &[])?;
        Ok((default.as_deref() == Some(text)).then(Vec::new))
    }

    pub fn print_card_trail_with_source(
        &self,
        name: &str,
        reading: &CardReading,
        context: &CardInputContext,
        trail: &[String],
    ) -> Result<Option<String>, String> {
        if dungeon::is_dungeon(&context.characteristics) {
            return self.print_card_trail(name, reading, &context.characteristics, trail);
        }
        if name.len() > 4096 {
            return Err("card name byte limit".into());
        }
        if trail.is_empty() {
            return self.print_card_keyed_with_source(name, reading, context, &[]);
        }
        let wanted = reading.canonical()?;
        let types = self.card_context(&context.characteristics)?;

        Ok(self.replay_first_verified(
            self.card_root()?,
            self.card_surfaces_with_source(reading, context, true)?,
            (name, &types),
            trail,
            |text| self.reads_as_card_with_source(name, text, &wanted, context, None),
        ))
    }

    fn reads_as_card_with_source(
        &self,
        name: &str,
        text: &str,
        wanted: &CardReading,
        context: &CardInputContext,
        memo: Option<&mut crate::parse::ParseMemo>,
    ) -> bool {
        self.parse_card_surface(
            name,
            text,
            &context.characteristics,
            Some(context),
            &super::RuleSet::default(),
            Some(super::Verification { wanted, memo }),
        )
        .is_ok_and(|parsed| parsed.readings.contains(wanted))
    }
}
