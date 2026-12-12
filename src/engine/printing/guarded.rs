//! Compose independent sentences from their current operands. The caller
//! always reparses the complete text before accepting it.
use super::{Engine, FaceMemo, Names, Renderer, Sym, canonical_abilities, tokens};
use crate::model::value::Value;
use crate::style::PrintRanking;

struct Sentences<'a> {
    ability: &'a Value,
    instructions: &'a [Value],
}

fn guarded(instruction: &Value) -> bool {
    let branch = &instruction["args"];
    instruction["kind"] == "If"
        && branch["otherwise"]["instructions"]
            .as_array()
            .is_some_and(Vec::is_empty)
        && matches!(branch["then"]["instructions"].as_array().map(Vec::as_slice),
            Some([action]) if action["kind"] == "Effect")
}

fn sentences(abilities: &Value, retry: bool) -> Option<Sentences<'_>> {
    let [ability] = abilities.as_array()?.as_slice() else {
        return None;
    };
    let args = ability.get("args")?;
    if !matches!(
        ability["kind"].as_str()?,
        "Triggered" | "Spell" | "Activated"
    ) || !args["intervening_if"].is_null()
        || !args["announcement"]["modes"].is_null()
        || !args["announcement"]["targets"].as_array()?.is_empty()
        || !args["limits"]["per_turn"].is_null()
        || !args["limits"]["total"].is_null()
    {
        return None;
    }
    let instructions = args["body"]["instructions"].as_array()?;
    // Straight-line effects often share one idiomatic production. Give
    // that production the ordinary narrow search before splitting them.
    if !(2..=8).contains(&instructions.len())
        || !instructions
            .iter()
            .all(|i| guarded(i) || retry && i["kind"] == "Effect")
        || retry && instructions.iter().all(guarded)
    {
        return None;
    }
    Some(Sentences {
        ability,
        instructions,
    })
}

impl Engine {
    pub(super) fn print_guarded_sentences(
        &self,
        abilities: &Value,
        card: (&str, &[String]),
        ranking: PrintRanking,
        memo: Option<&mut FaceMemo>,
    ) -> Option<String> {
        sentences(abilities, false)?;
        let wanted = canonical_abilities(abilities).ok()?;
        let text = self.sentence_text(card, &wanted, ranking, false)?;
        self.reads_as_memo(memo, card, &text, &wanted)
            .then_some(text)
    }

    pub(in crate::engine) fn sentence_text(
        &self,
        (name, types): (&str, &[String]),
        abilities: &Value,
        ranking: PrintRanking,
        retry: bool,
    ) -> Option<String> {
        let Sentences {
            ability,
            instructions,
        } = sentences(abilities, retry)?;
        let rule = |name: &str| {
            let id = *self.grammar.names.get(name)?;
            crate::print_trace::rule(id);
            Some(id)
        };
        let symbols = |name| {
            self.grammar.rules[rule(name)? as usize]
                .alternatives
                .first()
                .map(|a| a.syms.as_slice())
        };
        let [Sym::Rule(_), Sym::Mark(end)] = symbols("program_sentence_plain")? else {
            return None;
        };
        let names = Names::for_card(name, types);
        let mut renderer = Renderer::new(&self.grammar, &self.style, 4, types.to_vec())
            .with_ranking(ranking)
            .with_name(name)
            .with_self_name(names.printed(types));
        let mut printed = Vec::new();
        let args = &ability["args"];
        let trigger = ability["kind"] == "Triggered";
        let event = &args["event"]["ZoneChange"];
        let self_entry = trigger
            && event["from"].is_null()
            && event["to"] == "Battlefield"
            && event["objects"]["kind"] == "SameObject"
            && event["objects"]["args"]["kind"] == "Source";
        if trigger || ability["kind"] == "Activated" {
            let (wrapper, operand) = if trigger {
                ("triggered_ability", &args["event"])
            } else {
                ("activated_ability", &args["cost"])
            };
            let [Sym::Rule(header), Sym::Mark(join), Sym::Rule(_)] = symbols(wrapper)? else {
                return None;
            };
            let header = if self_entry {
                let [Sym::Word(when), Sym::Rule(_)] = symbols("event_when")? else {
                    return None;
                };
                printed.push(tokens::Token::Word(when.clone()));
                rule("event_self_enters")?
            } else {
                *header
            };
            let words = renderer.render(header, operand);
            printed.extend(renderer.tokens_of(words.first()?));
            printed.push(tokens::Token::Mark(*join));
        }
        // Keep repeated instances of a single effect together. Longer
        // lists of different conditional effects can form spell paragraphs.
        let paragraphs = !retry
            && ability["kind"] == "Spell"
            && instructions.len() > 2
            && instructions.windows(2).any(|pair| {
                pair[0]["args"]["then"]["instructions"][0]["args"]["operation"]["kind"]
                    != pair[1]["args"]["then"]["instructions"][0]["args"]["operation"]["kind"]
            });
        if paragraphs {
            let [
                Sym::Rule(_),
                Sym::Class(crate::grammar::Class::Newline),
                Sym::Rule(_),
            ] = symbols("abilities_more")?
            else {
                return None;
            };
        }
        for (index, instruction) in instructions.iter().enumerate() {
            let value = Value::Array(vec![instruction.clone()]);
            let mut clause = if instruction["kind"] == "Effect" {
                renderer.render(rule("clause")?, &value)
            } else if self_entry || trigger && index == 0 {
                // A leading condition after the event would be intervening.
                renderer.render(rule("clause_if_after")?, &value)
            } else {
                renderer.render(rule("clause_if")?, &value)
            };
            if clause.is_empty() && self_entry && index > 0 && guarded(instruction) {
                clause = renderer.render(rule("clause_if")?, &value);
            }
            if index > 0 && paragraphs {
                printed.push(tokens::Token::Newline);
            }
            printed.extend(renderer.tokens_of(clause.first()?));
            printed.push(tokens::Token::Mark(*end));
        }
        Some(tokens::detokenize(
            &tokens::agree_articles(&printed),
            &names,
        ))
    }
}
