//! Which drafts of a card read back as the reading they were printed from.
use super::{CardInputContext, CardReading, Characteristics, Engine, RuleSet, Verification};
use crate::derivation::Node;
use crate::engine::{permanent_spell_source, printing::READ_ANYWAY};
use crate::parse::{Counters, ParseMemo};
use crate::render::memo::Rejections;
use std::rc::Rc;

/// How many drafts to keep for [`Drafts::second_chance`].
const MOST_PASSED_OVER: usize = 1024;

/// The checks of one print request, which share what earlier drafts already settled.
pub(super) struct Drafts<'a> {
    engine: &'a Engine,
    name: &'a str,
    types: &'a [String],
    wanted: &'a CardReading,
    context: (&'a Characteristics, Option<&'a CardInputContext>),
    memo: Option<ParseMemo>,
    rejected: Rejections,
    /// Drafts passed over because their trees mean something else, best first.
    passed_over: Vec<String>,
    misses: usize,
}

impl<'a> Drafts<'a> {
    pub(super) fn new(
        engine: &'a Engine,
        (name, types): (&'a str, &'a [String]),
        wanted: &'a CardReading,
        context: (&'a Characteristics, Option<&'a CardInputContext>),
    ) -> Self {
        Self {
            engine,
            name,
            types,
            wanted,
            context,
            memo: None,
            rejected: Rejections::default(),
            passed_over: Vec::new(),
            misses: 0,
        }
    }

    /// Whether this text reads back as the wanted card.
    pub(super) fn reads(&mut self, text: &str) -> bool {
        if self.rejected.contains(text) {
            return false;
        }
        let (characteristics, source) = self.context;
        let accepted = self
            .engine
            .parse_card_surface(
                self.name,
                text,
                characteristics,
                source,
                &RuleSet::default(),
                Some(Verification {
                    wanted: self.wanted,
                    memo: self.memo.as_mut(),
                }),
            )
            .is_ok_and(|parsed| parsed.readings.contains(self.wanted));
        if !accepted {
            // Most cards accept their first draft, so only a miss starts sharing work.
            self.memo.get_or_insert_with(ParseMemo::default);
            self.rejected.remember(text);
            self.misses += 1;
        }
        accepted
    }

    /// [`Self::reads`] for a draft with the trees that print it. A tree says what its text
    /// means with no search, so once a few drafts have failed, one whose trees all mean
    /// something else is passed over. It is not remembered as rejected: a wider beam can
    /// print the same text from the tree that means it.
    pub(super) fn accepts(&mut self, text: &str, trees: &[Rc<Node>]) -> bool {
        if self.misses < READ_ANYWAY || self.means(trees) {
            return self.reads(text);
        }
        if self.passed_over.len() < MOST_PASSED_OVER {
            self.passed_over.push(text.to_owned());
        }
        false
    }

    /// The first draft passed over that reads back after all. The beam keeps one tree of
    /// each text, which need not be the one its text reads as, so a card with no other
    /// print has these read before it goes without.
    pub(super) fn second_chance(&mut self) -> Option<String> {
        let texts = std::mem::take(&mut self.passed_over);
        texts.into_iter().find(|text| self.reads(text))
    }

    fn means(&mut self, trees: &[Rc<Node>]) -> bool {
        let engine = self.engine;
        trees.iter().any(|tree| {
            tree.fill(&engine.grammar, 0).is_ok_and(|value| {
                engine
                    .bind_card_notes(
                        self.name,
                        &value,
                        self.context,
                        &mut Counters::default(),
                        (permanent_spell_source(self.types), engine.limits.steps),
                        self.memo.as_mut(),
                    )
                    .is_ok_and(|readings| readings.contains(self.wanted))
            })
        })
    }
}
