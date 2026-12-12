//! A Dungeon's room names identify the edges printed in the Oracle record.
//! DungeonRoom supplies the implicit room-entry trigger around each program.
use super::{CardReading, Characteristics, Engine, ParsedCard, Refusal};
use crate::model::mtg_types::{CardType, SubType};
use crate::model::value::{Value, node};
use crate::parse::{Counters, Parser, RuleSet};
use crate::style::PrintRanking;
use crate::tokens::Names;
use std::collections::HashSet;

mod display;
#[cfg(feature = "cli")]
mod rule_usage;
const MAX_ROOMS: usize = 32;
const MAX_ROOM_NAME: usize = 256;
const PATH: &str = " (Leads to: ";
const ENTRY_RULE: &str = "dungeon_named_venture_only";
const ROOM_KEY: &str = "@dungeon-room";

pub(super) fn is_dungeon(context: &Characteristics) -> bool {
    matches!(context.card_types.as_slice(), [CardType::Dungeon])
}

struct Room<'a> {
    name: &'a str,
    text: &'a str,
    leads_to: Vec<&'a str>,
}

impl<'a> Room<'a> {
    fn parse(line: &'a str) -> Result<Self, Refusal> {
        let (name, text) = line.split_once(" — ").ok_or_else(|| {
            Refusal::Binding(format!("expected dungeon room heading in {line:?}"))
        })?;
        let (text, leads_to) = match text.rsplit_once(PATH) {
            Some((text, leads)) => {
                let leads = leads.strip_suffix(')').ok_or_else(|| {
                    Refusal::Binding(format!("unclosed dungeon paths in room {name:?}"))
                })?;
                let names = leads.split(", ").collect();
                (text, names)
            }
            None => (text, Vec::new()),
        };
        let valid_name =
            |name: &str| !name.is_empty() && name.len() <= MAX_ROOM_NAME && name.trim() == name;
        if !valid_name(name) || !leads_to.iter().copied().all(valid_name) || text.is_empty() {
            return Err(Refusal::Binding(format!("invalid dungeon room {name:?}")));
        }
        Ok(Self {
            name,
            text,
            leads_to,
        })
    }

    fn validate_paths(rooms: &[Self]) -> Result<(), Refusal> {
        let Some((last, preceding)) = rooms.split_last() else {
            return Err(Refusal::Binding("dungeon has no rooms".into()));
        };
        let mut reached = HashSet::new();
        let mut following = HashSet::from([last.name]);
        for room in preceding.iter().rev() {
            let mut targets = HashSet::new();
            if room.leads_to.is_empty()
                || !room
                    .leads_to
                    .iter()
                    .all(|target| following.contains(target) && targets.insert(*target))
                || !following.insert(room.name)
            {
                return Err(Refusal::Binding(format!(
                    "invalid dungeon paths for room {:?}",
                    room.name
                )));
            }
            reached.extend(targets);
        }
        if !last.leads_to.is_empty() || reached.len() + 1 != rooms.len() {
            return Err(Refusal::Binding(
                "dungeon must have one entry and one final room connected by forward paths".into(),
            ));
        }
        Ok(())
    }
}

fn charge(total: &mut Counters, room: Counters, limit: u64) -> Result<(), Refusal> {
    total.steps = total.steps.saturating_add(room.steps);
    total.rule_calls = total.rule_calls.saturating_add(room.rule_calls);
    total.memo_hits = total.memo_hits.saturating_add(room.memo_hits);
    total.first_prunes = total.first_prunes.saturating_add(room.first_prunes);
    if total.steps > limit {
        return Err(Refusal::Limit("dungeon parse step limit".into()));
    }
    Ok(())
}

impl Engine {
    pub(super) fn parse_dungeon(
        &self,
        name: &str,
        text: &str,
        context: &Characteristics,
        off: &RuleSet,
    ) -> Result<ParsedCard, Refusal> {
        if text.len() > 65_536 || name.len() > 4096 {
            return Err(Refusal::Limit("dungeon byte limit".into()));
        }
        self.card_context(context).map_err(Refusal::Limit)?;
        let mut lines = text.split_terminator('\n').peekable();
        let mut counters = Counters::default();
        let mut readings = vec![Vec::new()];
        if lines.peek().is_some_and(|line| !line.contains(" — ")) {
            let (header, work) = self.parse_dungeon_entry(
                lines.next().unwrap_or_default(),
                context,
                off,
                self.limits.steps,
            )?;
            charge(&mut counters, work, self.limits.steps)?;
            readings = vec![vec![header]];
        }
        let rooms: Vec<_> = lines
            .take(MAX_ROOMS + 1)
            .map(Room::parse)
            .collect::<Result<_, _>>()?;
        if rooms.len() > MAX_ROOMS {
            return Err(Refusal::Limit("dungeon room limit".into()));
        }
        Room::validate_paths(&rooms)?;
        for room in rooms {
            let parsed = self
                .parse_card_surface(
                    name,
                    room.text,
                    context,
                    None,
                    off,
                    crate::parse::Search::Read,
                )
                .map_err(|error| match error {
                    Refusal::Limit(message) => Refusal::Limit(format!("{}: {message}", room.name)),
                    other => Refusal::Binding(format!("{}: {other}", room.name)),
                })?;
            charge(&mut counters, parsed.counters, self.limits.steps)?;
            let mut bodies = Vec::new();
            for reading in parsed.readings {
                let Some([body]) = reading.abilities.as_array().map(Vec::as_slice) else {
                    return Err(Refusal::Binding(format!(
                        "expected one resolution program in room {:?}",
                        room.name
                    )));
                };
                if body["kind"] != "Spell" || !reading.notes.is_empty() {
                    return Err(Refusal::Binding(format!(
                        "unsupported resolution program in room {:?}",
                        room.name
                    )));
                }
                bodies.push(node!({"kind":"DungeonRoom","args":{
                    "name":room.name, "body":body, "leads_to":room.leads_to
                }}));
            }
            if readings.len().saturating_mul(bodies.len()) > self.reading_limit {
                return Err(Refusal::Limit("dungeon reading limit".into()));
            }
            readings = readings
                .into_iter()
                .flat_map(|prefix| {
                    bodies.iter().map(move |body| {
                        let mut abilities = prefix.clone();
                        abilities.push(body.clone());
                        abilities
                    })
                })
                .collect();
        }
        let readings = readings
            .into_iter()
            .map(|abilities| {
                CardReading {
                    abilities: Value::Array(abilities),
                    notes: Vec::new(),
                }
                .canonical()
                .map_err(Refusal::Binding)
            })
            .collect::<Result<_, _>>()?;
        Ok(ParsedCard { readings, counters })
    }

    fn parse_dungeon_entry(
        &self,
        text: &str,
        context: &Characteristics,
        off: &RuleSet,
        steps: u64,
    ) -> Result<(Value, Counters), Refusal> {
        if !matches!(context.subtypes.as_slice(), [SubType::Undercity]) {
            return Err(Refusal::Binding(
                "unrecognized dungeon entry restriction".into(),
            ));
        }
        let root = self
            .grammar
            .names
            .get(ENTRY_RULE)
            .copied()
            .ok_or_else(|| Refusal::Binding("no dungeon entry restriction rule".into()))?;
        let tokens = self
            .tokenize_oracle(text, &Names::for_card("", &[]))
            .map_err(Refusal::Lexical)?;
        let mut limits = self.limits;
        limits.steps = steps.min(limits.steps);
        let mut parser = Parser::new(&self.grammar, &tokens, limits).without(off);
        let values = parser.whole(root).map_err(Refusal::Limit)?;
        let [value] = values.as_slice() else {
            return Err(Refusal::Binding(
                "unrecognized dungeon entry restriction".into(),
            ));
        };
        Ok((value.as_ref().clone(), parser.counters.clone()))
    }

    fn print_dungeon_entry(&self, ability: &Value) -> Result<Option<String>, String> {
        let root = *self
            .grammar
            .names
            .get(ENTRY_RULE)
            .ok_or("no dungeon entry rule")?;
        let found = self.enumerated_surfaces(
            root,
            std::slice::from_ref(ability),
            "",
            &[],
            (1, &[], PrintRanking::Default),
        )?;
        Ok(found.texts.into_iter().next())
    }

    pub(super) fn print_dungeon(
        &self,
        name: &str,
        reading: &CardReading,
        context: &Characteristics,
        key: &[String],
        ordered: bool,
    ) -> Result<Option<String>, String> {
        if name.len() > 4096 || key.len() > self.limits.tokens.saturating_mul(MAX_ROOMS) {
            return Err("dungeon print input limit".into());
        }
        let wanted = reading.canonical()?;
        let (header, rooms) = dungeon_abilities(&wanted)?;
        let keys = match key {
            [] => vec![&[][..]; rooms.len()],
            [first, rest @ ..] if first == ROOM_KEY => {
                rest.split(|item| item == ROOM_KEY).collect()
            }
            _ => return Ok(None),
        };
        if keys.len() != rooms.len() {
            return Ok(None);
        }
        let mut lines = Vec::new();
        if let Some(header) = header {
            let Some(text) = self.print_dungeon_entry(header)? else {
                return Ok(None);
            };
            lines.push(text);
        }
        let room_context = crate::engine::empty_card_characteristics();
        for (ability, key) in rooms.iter().zip(keys) {
            let body = room_body(ability);
            let text = if ordered {
                self.print_card_trail(name, &body, &room_context, key)?
            } else {
                self.print_card_keyed(name, &body, &room_context, key)?
            };
            let Some(text) = text else {
                return Ok(None);
            };
            let (label, targets) = room_identity(ability)?;
            let path = if targets.is_empty() {
                String::new()
            } else {
                format!("{PATH}{})", targets.join(", "))
            };
            lines.push(format!("{label} — {text}{path}"));
        }
        let text = lines.join("\n");
        Ok(self
            .parse_card(name, &text, context)
            .is_ok_and(|parsed| parsed.readings.contains(&wanted))
            .then_some(text))
    }

    pub(super) fn dungeon_key_of(
        &self,
        name: &str,
        reading: &CardReading,
        context: &Characteristics,
        text: &str,
        ordered: bool,
    ) -> Result<Option<Vec<String>>, String> {
        let wanted = reading.canonical()?;
        let (header, rooms) = dungeon_abilities(&wanted)?;
        let mut lines = text.split('\n');
        if let Some(header) = header
            && self.print_dungeon_entry(header)?.as_deref() != lines.next()
        {
            return Ok(None);
        }
        let room_context = crate::engine::empty_card_characteristics();
        let mut key = Vec::new();
        for ability in rooms {
            let Some(room) = lines.next().and_then(|line| Room::parse(line).ok()) else {
                return Ok(None);
            };
            if room_identity(ability)? != (room.name, room.leads_to) {
                return Ok(None);
            }
            let Some(fragment) =
                self.card_key_of(name, &room_body(ability), &room_context, room.text, ordered)?
            else {
                return Ok(None);
            };
            key.push(ROOM_KEY.to_owned());
            key.extend(fragment);
        }
        if lines.next().is_some() {
            return Ok(None);
        }
        let printed = self.print_dungeon(name, &wanted, context, &key, ordered)?;
        Ok((printed.as_deref() == Some(text)).then_some(key))
    }
}

fn dungeon_abilities(reading: &CardReading) -> Result<(Option<&Value>, &[Value]), String> {
    let abilities = reading
        .abilities
        .as_array()
        .ok_or("expected dungeon abilities")?;
    let (header, rooms) = match abilities.as_slice() {
        [first, rest @ ..] if first["kind"] == "Unique" => (Some(first), rest),
        rooms => (None, rooms),
    };
    if rooms.is_empty()
        || rooms.len() > MAX_ROOMS
        || !reading.notes.is_empty()
        || rooms.iter().any(|room| room["kind"] != "DungeonRoom")
    {
        return Err("invalid dungeon ability list".into());
    }
    Ok((header, rooms))
}

fn room_body(ability: &Value) -> CardReading {
    CardReading {
        abilities: node!([ability["args"]["body"]]),
        notes: Vec::new(),
    }
}

fn room_identity(ability: &Value) -> Result<(&str, Vec<&str>), String> {
    let args = &ability["args"];
    let label = args["name"].as_str().ok_or("expected room name")?;
    let targets = args["leads_to"].as_array().ok_or("expected room paths")?;
    let targets = targets
        .iter()
        .map(|target| target.as_str().ok_or("expected room path"))
        .collect::<Result<_, _>>()?;
    Ok((label, targets))
}
