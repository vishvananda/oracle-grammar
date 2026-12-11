//! Dungeon headings and edges belong to the layout. A room's effect uses
//! the same forward attribution and bounded inverse as a standalone spell.
use super::{
    ENTRY_RULE, Engine, PATH, ROOM_KEY, Room, dungeon_abilities, room_body, room_identity,
};
use crate::display::{
    AstPath, DisplayError, DisplayNode, DisplayNodeKind, DisplayRole, DisplaySpan, FaceTemplate,
    PathStep,
};
use crate::engine::card::display_print::PrintBudget;
use crate::engine::{CardInputContext, CardReading, Refusal};
use crate::model::value::Value;
use crate::parse::RuleSet;
use crate::style::PrintRanking;
use crate::tokens::{Names, tokenize_spanned};
use std::ops::Range;

impl Engine {
    pub(in crate::engine::card) fn display_dungeon_source(
        &self,
        name: &str,
        text: &str,
        context: &CardInputContext,
        reading: &CardReading,
        remaining: &mut u64,
    ) -> Result<FaceTemplate, DisplayError> {
        let (header, abilities) =
            dungeon_abilities(reading).map_err(DisplayError::UnsupportedAttribution)?;
        let mut face = empty(self);
        let mut lines = text.split_terminator('\n');
        if let Some(expected) = header {
            let header = lines.next().ok_or(DisplayError::ReadingNotFound)?;
            self.dungeon_display_header(&mut face, header, expected, context, remaining)?;
        }
        let rooms = lines
            .take(abilities.len() + 1)
            .map(Room::parse)
            .collect::<Result<Vec<_>, _>>()?;
        if rooms.len() != abilities.len() {
            return Err(DisplayError::ReadingNotFound);
        }
        Room::validate_paths(&rooms)?;
        for (index, (room, ability)) in rooms.into_iter().zip(abilities).enumerate() {
            if room_identity(ability).map_err(DisplayError::UnsupportedAttribution)?
                != (room.name, room.leads_to.clone())
            {
                return Err(DisplayError::ReadingNotFound);
            }
            let chosen = room_body(ability);
            let fragment =
                self.display_source_budgeted(name, room.text, context, &chosen, remaining, None)?;
            append_room(
                &mut face,
                index + usize::from(header.is_some()),
                room.name,
                &room.leads_to,
                fragment,
            )?;
        }
        if text.ends_with('\n') {
            face.text.push('\n');
        }
        if face.text != text {
            return Err(DisplayError::ReadingNotFound);
        }
        Ok(face)
    }

    pub(in crate::engine::card) fn print_dungeon_display(
        &self,
        name: &str,
        reading: &CardReading,
        context: &CardInputContext,
        key: &[String],
        budget: &mut PrintBudget,
    ) -> Result<FaceTemplate, DisplayError> {
        let (header, abilities) =
            dungeon_abilities(reading).map_err(DisplayError::UnsupportedAttribution)?;
        let keys = match key {
            [] => vec![&[][..]; abilities.len()],
            [first, rest @ ..] if first == ROOM_KEY => {
                rest.split(|item| item == ROOM_KEY).collect()
            }
            _ => return Err(DisplayError::InvalidKey),
        };
        if keys.len() != abilities.len() {
            return Err(DisplayError::InvalidKey);
        }
        let mut face = empty(self);
        if let Some(header) = header {
            let root = *self
                .grammar
                .names
                .get(ENTRY_RULE)
                .ok_or(DisplayError::NoVerifiedSpelling)?;
            let printed = self
                .enumerate_bounded(
                    root,
                    std::slice::from_ref(header),
                    ("", &[]),
                    (budget.beam, &[], true, budget.render, PrintRanking::Default),
                )
                .map_err(DisplayError::UnsupportedAttribution)?;
            budget.rendered(&printed)?;
            for text in &printed.texts {
                budget.candidate()?;
                match self.dungeon_display_header(
                    &mut face,
                    text,
                    header,
                    context,
                    &mut budget.verify,
                ) {
                    Ok(()) => break,
                    Err(DisplayError::ReadingNotFound | DisplayError::InvalidSource(_)) => {}
                    Err(why) => return Err(why),
                }
            }
            if face.text.is_empty() {
                return Err(if printed.cut {
                    DisplayError::LimitExceeded("dungeon display render beam limit".into())
                } else {
                    DisplayError::NoVerifiedSpelling
                });
            }
        }
        for (index, (ability, key)) in abilities.iter().zip(keys).enumerate() {
            let (label, paths) =
                room_identity(ability).map_err(DisplayError::UnsupportedAttribution)?;
            let body =
                self.print_card_display(name, &room_body(ability), context, None, key, budget)?;
            append_room(
                &mut face,
                index + usize::from(header.is_some()),
                label,
                &paths,
                body,
            )?;
        }
        // Forward recognition of a Dungeon is the composition of its optional
        // entry restriction, attributed room spells and checked graph. The
        // header and every spell have already reparsed with the same context.
        let rooms = face
            .text
            .lines()
            .skip(usize::from(header.is_some()))
            .map(Room::parse)
            .collect::<Result<Vec<_>, _>>()?;
        Room::validate_paths(&rooms)?;
        Ok(face)
    }

    fn dungeon_display_header(
        &self,
        face: &mut FaceTemplate,
        text: &str,
        expected: &Value,
        context: &CardInputContext,
        remaining: &mut u64,
    ) -> Result<(), DisplayError> {
        let (read, work) = self.parse_dungeon_entry(
            text,
            &context.characteristics,
            &RuleSet::default(),
            *remaining,
        )?;
        *remaining = remaining.saturating_sub(work.steps);
        if &read != expected {
            return Err(DisplayError::ReadingNotFound);
        }
        let (_, ranges) = tokenize_spanned(
            text,
            &Names::for_card("", &[]),
            &self.grammar.vocabulary,
            &self.grammar.presentation_labels,
            None,
        )
        .map_err(Refusal::Lexical)?;
        face.text.push_str(text);
        face.tokens
            .extend(ranges.into_iter().filter(|span| !span.is_empty()));
        face.nodes.push(DisplayNode {
            path: AstPath(vec![PathStep::Index(0)]),
            kind: DisplayNodeKind::Ability,
            bytes: 0..text.len(),
        });
        Ok(())
    }
}

fn empty(engine: &Engine) -> FaceTemplate {
    FaceTemplate {
        format_version: crate::display::FORMAT_VERSION,
        schema_version: crate::model::ir::SCHEMA_VERSION,
        grammar: engine.grammar.fingerprint.clone(),
        text: String::new(),
        nodes: Vec::new(),
        tokens: Vec::new(),
        spans: Vec::new(),
    }
}

fn append_room(
    face: &mut FaceTemplate,
    index: usize,
    label: &str,
    paths: &[&str],
    fragment: FaceTemplate,
) -> Result<(), DisplayError> {
    // Room names and outgoing edges are AST operands, not ability labels
    // or reminder text. Never drop or substitute them as ordinary words.
    if !face.text.is_empty() {
        let offset = face.text.len();
        face.text.push('\n');
        face.tokens.push(offset..offset + 1);
    }
    let offset = face.text.len();
    face.text.push_str(label);
    face.text.push_str(" — ");
    let body = face.text.len();
    face.text.push_str(&fragment.text);
    if !paths.is_empty() {
        face.text.push_str(PATH);
        for (index, path) in paths.iter().enumerate() {
            if index > 0 {
                face.text.push_str(", ");
            }
            face.text.push_str(path);
        }
        face.text.push(')');
    }
    if face.text.len() > 65_536 {
        return Err(DisplayError::LimitExceeded(
            "dungeon display byte limit".into(),
        ));
    }
    let root = AstPath(vec![PathStep::Index(index)]);
    face.nodes.push(DisplayNode {
        path: root.clone(),
        kind: DisplayNodeKind::Ability,
        bytes: offset..face.text.len(),
    });
    let mut typed = root.0;
    typed.push(PathStep::Variant("DungeonRoom".into()));
    let mut title = typed.clone();
    title.push(PathStep::Field("name".into()));
    let title_bytes = offset..offset + label.len();
    face.tokens.push(title_bytes.clone());
    face.tokens.push(title_bytes.end + 1..body - 1);
    face.spans.push(protected(title_bytes, AstPath(title)));
    let mut nested = typed.clone();
    nested.push(PathStep::Field("body".into()));
    let body_end = body + fragment.text.len();
    append(face, fragment, body, &nested);
    if !paths.is_empty() {
        let mut start = body_end + PATH.len();
        typed.push(PathStep::Field("leads_to".into()));
        for (index, path) in paths.iter().enumerate() {
            let mut address = typed.clone();
            address.push(PathStep::Index(index));
            let bytes = start..start + path.len();
            face.tokens.push(bytes.clone());
            face.spans.push(protected(bytes.clone(), AstPath(address)));
            start = bytes.end + 2;
        }
    }
    Ok(())
}

fn protected(bytes: Range<usize>, path: AstPath) -> DisplaySpan {
    DisplaySpan {
        bytes,
        operands: vec![path],
        enclosing_operands: Vec::new(),
        article: None,
        role: DisplayRole::ProtectedName,
    }
}

fn append(face: &mut FaceTemplate, fragment: FaceTemplate, offset: usize, prefix: &[PathStep]) {
    let path = |path: AstPath| {
        AstPath(
            prefix
                .iter()
                .cloned()
                .chain(path.0.into_iter().skip(1))
                .collect(),
        )
    };
    let bytes = |range: Range<usize>| range.start + offset..range.end + offset;
    face.tokens.extend(fragment.tokens.into_iter().map(bytes));
    face.nodes
        .extend(fragment.nodes.into_iter().map(|mut node| {
            node.path = path(node.path);
            node.bytes = bytes(node.bytes);
            node
        }));
    face.spans
        .extend(fragment.spans.into_iter().map(|mut span| {
            span.bytes = bytes(span.bytes);
            span.article = span.article.map(bytes);
            span.operands = span.operands.into_iter().map(path).collect();
            span
        }));
}
