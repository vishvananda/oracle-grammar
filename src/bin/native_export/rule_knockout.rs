//! Which of the named rules a population can lose together with every reading intact.
//!
//! The faces are the mapped rows of an outcome file, read as the export reads them. With
//! every candidate off, a face that no longer reads the same puts back the fewest of its
//! own candidates it needs, rarest first, until all faces agree on one set. This checks
//! readings only: prints, display templates and fixtures need their own comparison.
//! A sticker sheet is not read with rules off, so it keeps every candidate it uses.
use super::saved::{self, Sheet, rows};
use oracle_ir_grammar::{
    corpus,
    engine::Engine,
    model::value::{Value, node},
    parse::RuleSet,
};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;

/// Each round only puts rules back, so this bounds a search that converges in two or three.
const MAX_ROUNDS: usize = 32;

struct Face {
    saved: saved::Face,
    /// The candidates any derivation of its readings uses.
    uses: Vec<String>,
}

struct Knockout<'a> {
    engine: &'a Engine,
    ids: BTreeMap<String, RuleSet>,
    /// How many faces use each candidate.
    spread: BTreeMap<String, usize>,
}

fn declared(rule: &str) -> &str {
    rule.split_once('#').map_or(rule, |(name, _)| name)
}

impl Knockout<'_> {
    fn reads(&self, face: &Face, off: &BTreeSet<String>) -> bool {
        let off: RuleSet = off
            .iter()
            .flat_map(|rule| &self.ids[rule])
            .copied()
            .collect();
        self.engine
            .parse_card_without_source(
                &face.saved.name,
                &face.saved.text,
                &face.saved.context,
                &off,
            )
            .is_ok_and(|parsed| face.saved.matches(&parsed.readings))
    }

    /// The candidates `face` cannot lose while the rest of `off` is gone.
    fn needs(&self, face: &Face, off: &BTreeSet<String>) -> Option<Vec<String>> {
        if self.reads(face, off) {
            return Some(Vec::new());
        }
        let mut kept: Vec<String> = face
            .uses
            .iter()
            .filter(|r| off.contains(*r))
            .cloned()
            .collect();
        kept.sort_by_key(|rule| (self.spread[rule], rule.clone()));
        let mut off: BTreeSet<String> = off.iter().filter(|r| !kept.contains(r)).cloned().collect();
        if !self.reads(face, &off) {
            return None;
        }
        kept.retain(|rule| {
            off.insert(rule.clone());
            let needed = !self.reads(face, &off);
            if needed {
                off.remove(rule);
            }
            needed
        });
        Some(kept)
    }
}

fn face(
    engine: &Engine,
    row: &Value,
    candidates: &BTreeSet<String>,
) -> Result<Option<Face>, String> {
    let Some(saved) = saved::Face::read(row)? else {
        return Ok(None);
    };
    let uses: BTreeSet<String> = engine
        .face_rule_usage(&saved.name, &saved.text, &saved.context, &saved.readings)
        .map_err(|why| format!("{}: {why}", saved.name))?
        .observed
        .into_iter()
        .filter(|rule| candidates.contains(*rule))
        .map(str::to_string)
        .collect();
    Ok((!uses.is_empty()).then(|| Face {
        saved,
        uses: uses.into_iter().collect(),
    }))
}

/// A sticker sheet's name and the rules any derivation of its readings uses.
fn sheet_uses(engine: &Engine, row: &Value) -> Result<Option<(String, Vec<String>)>, String> {
    let Some(sheet) = Sheet::read(row)? else {
        return Ok(None);
    };
    let uses = engine
        .sticker_rule_usage(&sheet.name, &sheet.text, &sheet.readings)
        .map_err(|why| format!("{}: {why}", sheet.name))?
        .observed
        .into_iter()
        .map(str::to_string)
        .collect();
    Ok(Some((sheet.name, uses)))
}

pub(super) fn write(
    engine: &Engine,
    outcomes: &Path,
    candidates: &Path,
    mut output: impl Write,
) -> Result<(), String> {
    let names = std::fs::read(candidates).map_err(|e| e.to_string())?;
    let mut off: BTreeSet<String> = serde_json::from_slice(&names).map_err(|e| e.to_string())?;
    let mut ids: BTreeMap<String, RuleSet> = BTreeMap::new();
    for (id, rule) in (0u32..).zip(&engine.grammar.rules) {
        let name = declared(&rule.name);
        if off.contains(name) {
            ids.entry(name.to_string()).or_default().insert(id);
        }
    }
    if let Some(unknown) = off.iter().find(|rule| !ids.contains_key(*rule)) {
        return Err(format!("no rule named {unknown}"));
    }
    let rows = rows(outcomes)?;
    let mut kept: BTreeMap<String, String> = BTreeMap::new();
    for item in corpus::parallel(&rows, |row| sheet_uses(engine, row))? {
        if let Some((name, uses)) = item? {
            for rule in uses.into_iter().filter(|rule| off.remove(rule)) {
                kept.insert(rule, name.clone());
            }
        }
    }
    let mut faces = Vec::new();
    for item in corpus::parallel(&rows, |row| face(engine, row, &off))? {
        if let Some(face) = item? {
            faces.push(face);
        }
    }
    let mut spread: BTreeMap<String, usize> = off.iter().map(|rule| (rule.clone(), 0)).collect();
    for rule in faces.iter().flat_map(|face| &face.uses) {
        *spread.entry(rule.clone()).or_default() += 1;
    }
    let knockout = Knockout {
        engine,
        ids,
        spread,
    };
    for _ in 0..MAX_ROUNDS {
        let needs = corpus::parallel(&faces, |face| knockout.needs(face, &off))?;
        let mut settled = true;
        for (face, needs) in faces.iter().zip(needs) {
            let needs =
                needs.ok_or_else(|| format!("{} needs a rule it does not use", face.saved.name))?;
            for rule in needs {
                if off.remove(&rule) {
                    settled = false;
                    kept.insert(rule, face.saved.name.clone());
                }
            }
        }
        if settled {
            let report = node!({"faces": faces.len(), "removable": off, "kept": kept});
            return serde_json::to_writer(&mut output, &report).map_err(|e| e.to_string());
        }
    }
    Err("the knockout did not settle".into())
}
