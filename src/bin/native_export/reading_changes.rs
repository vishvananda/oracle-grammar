//! The saved faces that the current grammar reads differently, one row for each.
//!
//! This checks an edit to the grammar against outcomes exported before it. It compares
//! readings only: prints, display templates and fixtures need their own comparison. Faces
//! that had no reading are not compared, so a new reading of one does not appear here.
use super::saved::{Face, Sheet, rows};
use oracle_ir_grammar::{
    corpus,
    engine::{Engine, Refusal},
    model::value::{Value, node, to_value},
    parse::RuleSet,
};
use std::io::Write;
use std::path::Path;

pub(super) fn write(
    engine: &Engine,
    outcomes: &Path,
    mut output: impl Write,
) -> Result<(), String> {
    for changed in corpus::parallel(&rows(outcomes)?, |row| change(engine, row))? {
        if let Some(changed) = changed? {
            serde_json::to_writer(&mut output, &changed).map_err(|e| e.to_string())?;
            output.write_all(b"\n").map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn change(engine: &Engine, row: &Value) -> Result<Option<Value>, String> {
    if let Some(sheet) = Sheet::read(row)? {
        return sheet_change(engine, row, &sheet);
    }
    let Some(face) = Face::read(row)? else {
        return Ok(None);
    };
    let every_rule = RuleSet::default();
    let parsed =
        engine.parse_card_without_source(&face.name, &face.text, &face.context, &every_rule);
    let result = match parsed {
        Ok(parsed) if face.matches(&parsed.readings) => return Ok(None),
        Ok(parsed) => {
            let kept = |want| parsed.readings.contains(want);
            let kept = face.readings.iter().filter(|want| kept(want)).count();
            let got: Vec<&Value> = parsed.readings.iter().map(|r| &r.abilities).collect();
            node!({"kind": "different", "kept": kept, "want": face.readings.len(), "got": got})
        }
        Err(why) => refused(why),
    };
    Ok(Some(changed(row, &face.name, &face.text, result)))
}

/// A sheet's stickers are compared without the schema version they were saved under.
fn sheet_change(engine: &Engine, row: &Value, sheet: &Sheet) -> Result<Option<Value>, String> {
    let result = match engine.parse_sticker_sheet(&sheet.name, &sheet.text) {
        Ok(cards) => {
            let got = cards
                .iter()
                .map(|card| Ok(to_value(card).map_err(|e| e.to_string())?["data"].clone()))
                .collect::<Result<Vec<Value>, String>>()?;
            let want: Vec<&Value> = sheet.readings.iter().map(|card| &card["data"]).collect();
            let kept = want.iter().filter(|want| got.contains(want)).count();
            if kept == want.len() && got.len() == want.len() {
                return Ok(None);
            }
            node!({"kind": "different", "kept": kept, "want": want.len(), "got": got})
        }
        Err(why) => refused(why),
    };
    Ok(Some(changed(row, &sheet.name, &sheet.text, result)))
}

fn refused(why: Refusal) -> Value {
    match why {
        Refusal::Binding(why) => node!({"kind": "binding", "why": why}),
        Refusal::NoParse {
            furthest, tokens, ..
        } => node!({"kind": "syntax", "furthest": furthest, "tokens": tokens}),
        why => node!({"kind": "other", "why": why.to_string()}),
    }
}

fn changed(row: &Value, name: &str, text: &str, result: Value) -> Value {
    node!({"name": name, "identity": row["identity"], "text": text, "result": result})
}
