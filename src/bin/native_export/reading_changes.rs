//! The saved faces that the current grammar reads differently, one row for each.
//!
//! This checks an edit to the grammar against outcomes exported before it. It compares
//! readings only: prints, display templates and fixtures need their own comparison. Faces
//! that had no reading are not compared, so a new reading of one does not appear here.
use super::saved::{Face, rows};
use oracle_ir_grammar::{
    corpus,
    engine::{Engine, Refusal},
    model::value::{Value, node},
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
        Err(Refusal::Binding(why)) => node!({"kind": "binding", "why": why}),
        Err(Refusal::NoParse {
            furthest, tokens, ..
        }) => node!({"kind": "syntax", "furthest": furthest, "tokens": tokens}),
        Err(why) => node!({"kind": "other", "why": why.to_string()}),
    };
    Ok(Some(node!({
        "name": face.name, "identity": row["identity"], "text": face.text, "result": result
    })))
}
