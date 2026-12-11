//! Bounded, ordered processing of immutable outcomes.
use oracle_ir_grammar::{corpus, model::value::Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;

pub(super) fn process(
    outcomes: &Path,
    mut output: impl Write,
    convert: impl Fn(&Value) -> Result<Value, String> + Sync,
) -> Result<(), String> {
    let input = std::fs::File::open(outcomes).map_err(|e| e.to_string())?;
    let mut input = BufReader::new(input);
    let mut line = Vec::new();
    const MAX_ROW_BYTES: usize = 64 * 1024 * 1024;
    // Bounded batches retain output order without holding the corpus of
    // deeply nested readings and verified text in memory all at once.
    loop {
        let mut rows = Vec::with_capacity(128);
        let mut bytes = 0usize;
        while rows.len() < 128 && bytes < MAX_ROW_BYTES {
            line.clear();
            let len = input
                .by_ref()
                .take(MAX_ROW_BYTES as u64 + 1)
                .read_until(b'\n', &mut line)
                .map_err(|e| e.to_string())?;
            if len == 0 {
                break;
            }
            if len > MAX_ROW_BYTES {
                return Err("native outcome row exceeds the byte limit".into());
            }
            bytes += len;
            rows.push(serde_json::from_slice::<Value>(&line).map_err(|e| e.to_string())?);
        }
        if rows.is_empty() {
            return Ok(());
        }
        let results = corpus::parallel(&rows, &convert)?;
        for result in results {
            serde_json::to_writer(&mut output, &result?).map_err(|e| e.to_string())?;
            output.write_all(b"\n").map_err(|e| e.to_string())?;
        }
    }
}
