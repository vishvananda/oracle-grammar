//! A saved outcome row, read back as the inputs and readings the export recorded.
use oracle_ir_grammar::{
    engine::{CardInputContext, CardReading},
    model::value::{Value, from_value_serde},
};
use std::io::{BufRead, BufReader};
use std::path::Path;

pub(super) struct Face {
    pub name: String,
    pub text: String,
    pub context: CardInputContext,
    pub readings: Vec<CardReading>,
}

impl Face {
    /// The row's face, or `None` when it has no reading or is a sticker sheet.
    pub fn read(row: &Value) -> Result<Option<Self>, String> {
        let readings = row["readings"]
            .as_array()
            .ok_or("missing outcome readings")?;
        if readings.is_empty() || row["record_kind"] == "sticker_sheet" {
            return Ok(None);
        }
        let name = row["name"].as_str().ok_or("missing outcome name")?;
        let text = row["source"]["oracle_text"].as_str().unwrap_or_default();
        let readings = readings
            .iter()
            .map(|reading| {
                Ok(CardReading {
                    abilities: reading["card"]["abilities"].clone(),
                    notes: from_value_serde(&reading["notes"]).map_err(|e| e.to_string())?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Some(Self {
            name: name.to_string(),
            text: text.to_string(),
            context: from_value_serde(&row["context"]).map_err(|e| e.to_string())?,
            readings,
        }))
    }

    /// Whether these are the same readings, in any order.
    pub fn matches(&self, readings: &[CardReading]) -> bool {
        readings.len() == self.readings.len()
            && self.readings.iter().all(|want| readings.contains(want))
    }
}

pub(super) fn rows(outcomes: &Path) -> Result<Vec<Value>, String> {
    BufReader::new(std::fs::File::open(outcomes).map_err(|e| e.to_string())?)
        .lines()
        .map(|line| {
            let line = line.map_err(|e| e.to_string())?;
            serde_json::from_str(&line).map_err(|e| e.to_string())
        })
        .collect()
}
