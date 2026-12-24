//! Which drafts of a card read back as the reading they were printed from.
use super::{CardInputContext, CardReading, Characteristics, Engine, RuleSet, Verification};
use crate::derivation::Node;
use crate::engine::{permanent_spell_source, printing::READ_ANYWAY};
use crate::parse::{Counters, ParseMemo};
use crate::render::memo::Rejections;
use std::rc::Rc;

/// How many drafts to keep for [`Drafts::second_chance`].
const MOST_PASSED_OVER: usize = 1024;
/// How many drafts of one beam to read although no tree of theirs binds.
const MOST_UNDECIDED: usize = 32;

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
    /// Those of the current beam with no tree that binds.
    undecided: Vec<String>,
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
            undecided: Vec::new(),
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
        if self.misses < READ_ANYWAY {
            return self.reads(text);
        }
        match self.means(trees) {
            Some(true) => return self.reads(text),
            Some(false) => {}
            None => self.undecided.push(text.to_owned()),
        }
        if self.passed_over.len() < MOST_PASSED_OVER {
            self.passed_over.push(text.to_owned());
        }
        false
    }

    /// The first of a beam's best undecided drafts that reads back. A tree that does not
    /// bind says nothing about its text, and reading a few costs less than a wider beam.
    pub(super) fn undecided(&mut self) -> Option<String> {
        let mut texts = std::mem::take(&mut self.undecided);
        texts.retain(|text| !self.rejected.contains(text));
        texts.truncate(MOST_UNDECIDED);
        texts.into_iter().find(|text| self.reads(text))
    }

    /// The first draft passed over that reads back after all. The beam keeps one tree of
    /// each text, which need not be the one its text reads as, so a card with no other
    /// print has these read before it goes without.
    pub(super) fn second_chance(&mut self) -> Option<String> {
        let texts = std::mem::take(&mut self.passed_over);
        texts.into_iter().find(|text| self.reads(text))
    }

    /// Whether a tree means the wanted card, or None when no tree binds.
    fn means(&mut self, trees: &[Rc<Node>]) -> Option<bool> {
        let engine = self.engine;
        let mut means = None;
        for tree in trees {
            let Ok(value) = tree.fill(&engine.grammar, 0) else {
                continue;
            };
            let bound = engine.bind_card_notes(
                self.name,
                &value,
                self.context,
                &mut Counters::default(),
                (permanent_spell_source(self.types), engine.limits.steps),
                self.memo.as_mut(),
            );
            match bound {
                Ok(readings) if readings.contains(self.wanted) => return Some(true),
                Ok(_) => means = Some(false),
                Err(_) => {}
            }
        }
        means
    }
}
