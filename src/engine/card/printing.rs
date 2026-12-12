//! Card surfaces use the shared enumerator, matcher and derivation replay.
use super::{CardReading, Characteristics, Engine, dungeon, loyalty};
use crate::engine::Enumerated;
use crate::engine::spell_paragraphs::can_split_reminded_spell;
use crate::model::value::Value;
use crate::render::FaceMemo;
use crate::style::PrintRanking;

impl Engine {
    pub fn enumerate_card(
        &self,
        name: &str,
        reading: &CardReading,
        context: &Characteristics,
        cap: usize,
        key: &[String],
    ) -> Result<Enumerated, String> {
        if cap == 0 || cap > 4096 {
            return Err("card print candidate limit".into());
        }
        if name.len() > 4096 {
            return Err("card name byte limit".into());
        }
        if dungeon::is_dungeon(context) {
            let texts = self
                .print_dungeon(name, reading, context, key, false)?
                .into_iter()
                .collect();
            return Ok(Enumerated {
                texts,
                ..Enumerated::default()
            });
        }
        let types = self.card_context(context)?;
        if reading.notes.is_empty() {
            return self.enumerated(name, &reading.abilities, &types, cap, key);
        }
        self.enumerated_surfaces(
            self.card_root()?,
            &self.card_surfaces(reading, context, !key.is_empty())?,
            name,
            &types,
            (cap, key, PrintRanking::Default),
        )
    }

    pub fn print_card_keyed(
        &self,
        name: &str,
        reading: &CardReading,
        context: &Characteristics,
        key: &[String],
    ) -> Result<Option<String>, String> {
        if dungeon::is_dungeon(context) {
            return self.print_dungeon(name, reading, context, key, false);
        }
        let wanted = reading.canonical()?;
        if name.len() > 4096 {
            return Err("card name byte limit".into());
        }
        let types = self.card_context(context)?;
        let split_retry = key.is_empty() && can_split_reminded_spell(&wanted.abilities);
        let mut verify = crate::render::memo::remember_rejections(|text| {
            self.reads_as_card(name, text, &wanted, context)
        });
        if reading.notes.is_empty() {
            let mut memo = FaceMemo::new();
            let printed = self.print_keyed_ranked(
                &mut memo,
                name,
                &reading.abilities,
                &types,
                (key, self.style.print_rankings(key)),
            )?;
            if loyalty::prefers_bare(&types, key)
                && let Some(text) = printed.as_deref().and_then(loyalty::bare_headings)
                && verify(&text)
            {
                return Ok(Some(text));
            }
            if printed.is_some() || !split_retry {
                return Ok(printed);
            }
        } else {
            let surfaces = self.card_surfaces(&wanted, context, !key.is_empty())?;
            let printed = self.verify_card_surfaces(name, &types, &surfaces, key, &mut verify)?;
            if printed.is_some() || !split_retry {
                return Ok(printed);
            }
        }
        let surfaces = self.card_surfaces(&wanted, context, true)?;
        self.verify_card_surfaces(name, &types, &surfaces, key, verify)
    }

    pub(super) fn verify_card_surfaces(
        &self,
        name: &str,
        types: &[String],
        surfaces: &[Value],
        key: &[String],
        mut verifies: impl FnMut(&str) -> bool,
    ) -> Result<Option<String>, String> {
        let root = self.card_root()?;
        let bare = loyalty::prefers_bare(types, key);
        for &ranking in self.style.print_rankings(key) {
            for cap in [8, 32, 128] {
                let found =
                    self.enumerated_surfaces(root, surfaces, name, types, (cap, key, ranking))?;
                if let Some(text) = found
                    .texts
                    .into_iter()
                    .flat_map(|text| loyalty::spellings(text, bare))
                    .find(|text| verifies(text))
                {
                    return Ok(Some(text));
                }
                if !found.cut {
                    break;
                }
            }
        }
        Ok(None)
    }

    pub fn card_key_of(
        &self,
        name: &str,
        reading: &CardReading,
        context: &Characteristics,
        text: &str,
        ordered: bool,
    ) -> Result<Option<Vec<String>>, String> {
        if name.len() > 4096 || text.len() > 65_536 {
            return Err("card text byte limit".into());
        }
        if dungeon::is_dungeon(context) {
            return self.dungeon_key_of(name, reading, context, text, ordered);
        }
        reading.canonical()?;
        let types = self.card_context(context)?;
        let (root, surfaces) = if reading.notes.is_empty() {
            (self.root, Self::native_surfaces(&reading.abilities, true)?)
        } else {
            (
                self.card_root()?,
                self.card_surfaces(reading, context, true)?,
            )
        };
        let key = self.surface_key_types(root, surfaces, (name, &types), text, ordered)?;
        if key.is_some() || !ordered {
            return Ok(key);
        }
        // Exact default wording needs no derivation choices. The default
        // printer has already verified this text against the current reading.
        let default = self.print_card_keyed(name, reading, context, &[])?;
        Ok((default.as_deref() == Some(text)).then(Vec::new))
    }

    pub fn print_card_trail(
        &self,
        name: &str,
        reading: &CardReading,
        context: &Characteristics,
        trail: &[String],
    ) -> Result<Option<String>, String> {
        if name.len() > 4096 {
            return Err("card name byte limit".into());
        }
        if dungeon::is_dungeon(context) {
            return self.print_dungeon(name, reading, context, trail, true);
        }
        if trail.is_empty() {
            return self.print_card_keyed(name, reading, context, &[]);
        }
        let wanted = reading.canonical()?;
        let types = self.card_context(context)?;
        if reading.notes.is_empty() {
            return self.print_trail_types(name, &types, &reading.abilities, trail);
        }
        Ok(self.replay_first_verified(
            self.card_root()?,
            self.card_surfaces(reading, context, true)?,
            (name, &types),
            trail,
            |text| self.reads_as_card(name, text, &wanted, context),
        ))
    }

    fn reads_as_card(
        &self,
        name: &str,
        text: &str,
        wanted: &CardReading,
        context: &Characteristics,
    ) -> bool {
        self.parse_card_surface(
            name,
            text,
            context,
            None,
            &super::RuleSet::default(),
            super::Search::Verify,
        )
        .is_ok_and(|parsed| parsed.readings.contains(wanted))
    }
}
