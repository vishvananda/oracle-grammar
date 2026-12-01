//! Case-level receipts for identical inputs and shadow checks for syntax changes.
use super::{Case, MAX_TOTAL_CASES};
use oracle_ir_grammar::engine::Engine;
use oracle_ir_grammar::model::ir::SCHEMA_VERSION;
use oracle_ir_grammar::print_reuse::{Changes, Saved};
use oracle_ir_grammar::print_trace;
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::sync::Mutex;

const FORMAT: u32 = 1;
const MAX_LINE: usize = 1024 * 1024;
const MAX_RECEIPT: u64 = 2 * 1024 * 1024 * 1024;

type Hash = [u8; 32];

#[derive(Default)]
pub(super) struct Observation(Option<Sha256>);

impl Observation {
    pub(super) fn add(&mut self, value: &(impl Serialize + ?Sized)) -> Result<(), String> {
        if let Some(digest) = &mut self.0 {
            digest.update(serde_json::to_vec(value).map_err(|error| error.to_string())?);
            digest.update(b"\n");
        }
        Ok(())
    }

    fn finish(self) -> Option<Hash> {
        self.0.map(|digest| digest.finalize().into())
    }
}

#[derive(Default)]
pub(super) struct Options<'a> {
    pub previous: Option<&'a str>,
    pub previous_grammar: Option<&'a str>,
    pub record: Option<&'a str>,
    traces: bool,
    shadow: bool,
}

impl<'a> Options<'a> {
    pub(super) fn from_args(args: &'a [String]) -> Result<Self, String> {
        let mut options = Self::default();
        for arg in args {
            if let Some(path) = arg.strip_prefix("--reuse-results=") {
                set_path(&mut options.previous, path)?;
            } else if let Some(path) = arg.strip_prefix("--reuse-grammar=") {
                set_path(&mut options.previous_grammar, path)?;
            } else if let Some(path) = arg.strip_prefix("--record-results=") {
                set_path(&mut options.record, path)?;
            } else if arg == "--record-traces" {
                options.traces = true;
            } else if arg == "--shadow-reuse" {
                options.shadow = true;
            }
        }
        if options.traces && options.record.is_none() {
            return Err("--record-traces requires --record-results".into());
        }
        if (options.shadow && options.previous.is_none())
            || (options.previous_grammar.is_some() && !options.shadow)
        {
            return Err(
                "use --shadow-reuse with --reuse-results and optionally --reuse-grammar".into(),
            );
        }
        Ok(options)
    }
}

fn set_path<'a>(slot: &mut Option<&'a str>, path: &'a str) -> Result<(), String> {
    if path.is_empty() || slot.replace(path).is_some() {
        return Err("receipt options each require one nonempty path".into());
    }
    Ok(())
}

pub(super) fn accepts(arg: &str) -> bool {
    matches!(arg, "--record-traces" | "--shadow-reuse")
        || ["--reuse-results=", "--reuse-grammar=", "--record-results="]
            .iter()
            .any(|prefix| arg.starts_with(prefix))
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    schema: u32,
    executable: Hash,
    grammar: Hash,
}

impl Identity {
    fn of(engine: &Engine) -> Result<Self, String> {
        #[cfg(target_os = "linux")]
        let executable = File::open("/proc/self/exe");
        #[cfg(not(target_os = "linux"))]
        let executable = std::env::current_exe().and_then(File::open);
        let mut executable = executable.map_err(|error| error.to_string())?;
        let mut hash = Sha256::new();
        std::io::copy(&mut executable, &mut hash).map_err(|error| error.to_string())?;
        Ok(Self {
            schema: SCHEMA_VERSION,
            executable: hash.finalize().into(),
            grammar: engine
                .grammar
                .input_sha256
                .ok_or("missing grammar identity")?,
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pass {
    readings: usize,
    observation: Hash,
    trace: Option<Saved>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Entry {
    Header { format: u32, input: Identity },
    Passed { key: Hash, pass: Pass },
    Complete { passed: usize },
}

struct Receipt {
    input: Identity,
    passes: FxHashMap<Hash, Pass>,
}

impl Receipt {
    fn load(path: &str) -> Result<Self, String> {
        let file = File::open(path).map_err(|error| format!("{path}: {error}"))?;
        if !file
            .metadata()
            .map_err(|error| error.to_string())?
            .is_file()
        {
            return Err("family receipt must be a regular file".into());
        }
        let mut reader = BufReader::new(file).take(MAX_RECEIPT + 1);
        let mut line = Vec::new();
        let Some(Entry::Header {
            format: FORMAT,
            input,
        }) = read_entry(&mut reader, &mut line)?
        else {
            return Err("unrecognized family receipt header".into());
        };
        let mut passes: FxHashMap<Hash, Pass> = FxHashMap::default();
        for index in 0..=MAX_TOTAL_CASES {
            match read_entry(&mut reader, &mut line)? {
                Some(Entry::Passed { key, pass }) if index < MAX_TOTAL_CASES => {
                    if let Some(before) = passes.get(&key)
                        && (before.observation != pass.observation
                            || before.readings != pass.readings)
                    {
                        return Err("conflicting passes for one family case".into());
                    }
                    passes.insert(key, pass);
                }
                Some(Entry::Complete { passed }) if passed == index && index > 0 => {
                    if reader.limit() == 0
                        || !reader.fill_buf().map_err(|e| e.to_string())?.is_empty()
                    {
                        return Err("trailing data or byte limit in family receipt".into());
                    }
                    return Ok(Self { input, passes });
                }
                _ => return Err("incomplete or invalid family receipt".into()),
            }
        }
        Err("family receipt exceeds case limit".into())
    }
}

fn read_entry(reader: &mut impl BufRead, line: &mut Vec<u8>) -> Result<Option<Entry>, String> {
    line.clear();
    let len = reader
        .take(MAX_LINE as u64 + 1)
        .read_until(b'\n', line)
        .map_err(|error| error.to_string())?;
    if len == 0 {
        return Ok(None);
    }
    if len > MAX_LINE || line.last() != Some(&b'\n') {
        return Err("family receipt line is oversized or incomplete".into());
    }
    serde_json::from_slice(line)
        .map(Some)
        .map_err(|error| error.to_string())
}

struct Recorder {
    stream: BufWriter<File>,
    bytes: u64,
}

impl Recorder {
    fn create(path: &str, input: Identity) -> Result<Self, String> {
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|error| format!("{path}: {error}"))?;
        let mut recorder = Self {
            stream: BufWriter::new(file),
            bytes: 0,
        };
        recorder.write(&Entry::Header {
            format: FORMAT,
            input,
        })?;
        Ok(recorder)
    }

    fn write(&mut self, entry: &Entry) -> Result<(), String> {
        let data = serde_json::to_vec(entry).map_err(|error| error.to_string())?;
        self.bytes += data.len() as u64 + 1;
        if data.len() + 1 > MAX_LINE || self.bytes > MAX_RECEIPT {
            return Err("family receipt exceeds byte limit".into());
        }
        self.stream
            .write_all(&data)
            .and_then(|()| self.stream.write_all(b"\n"))
            .map_err(|error| error.to_string())
    }
}

#[derive(Debug, Clone, Copy)]
enum Decision {
    Fresh,
    Rerun(&'static str),
    Reused,
    Confirmed,
    Contradicted,
}

pub(super) struct Checked {
    pub result: Result<usize, String>,
    decision: Decision,
}

pub(super) struct Reuse<'a> {
    previous: Option<Receipt>,
    changes: Option<Changes<'a>>,
    exact: bool,
    shadow: bool,
    traces: bool,
    recorder: Option<Mutex<Recorder>>,
    unavailable: Option<&'static str>,
}

impl<'a> Reuse<'a> {
    pub(super) fn open(
        options: Options<'_>,
        engine: &'a Engine,
        old: Option<&'a Engine>,
    ) -> Result<Self, String> {
        let input = (options.record.is_some() || options.previous.is_some())
            .then(|| Identity::of(engine))
            .transpose()?;
        let previous = options.previous.map(Receipt::load).transpose()?;
        let mut unavailable = None;
        let mut exact = false;
        let mut changes = None;
        if let (Some(input), Some(previous)) = (&input, &previous) {
            if old.is_some_and(|old| old.grammar.input_sha256 != Some(previous.input.grammar)) {
                return Err("--reuse-grammar differs from the receipt".into());
            }
            exact = previous.input == *input;
            if previous.input.schema != input.schema
                || previous.input.executable != input.executable
            {
                unavailable = Some("evaluator or schema changed");
            } else if !exact {
                unavailable = Some("grammar changed");
            }
            // A cross-version shadow run measures the grammar screen even when
            // an evaluator change independently blocks reuse. Every case still
            // runs in the new evaluator.
            if let Some(old) = old
                && previous.input.grammar != input.grammar
            {
                changes = Some(Changes::between(
                    &old.grammar,
                    &engine.grammar,
                    engine.limits,
                ));
            }
        }
        let recorder = match (options.record, input) {
            (Some(path), Some(input)) => Some(Mutex::new(Recorder::create(path, input)?)),
            _ => None,
        };
        Ok(Self {
            previous,
            changes,
            exact,
            shadow: options.shadow,
            traces: options.traces,
            recorder,
            unavailable,
        })
    }

    pub(super) fn check(
        &self,
        case: &Case,
        mode: bool,
        run: impl FnOnce(&mut Observation) -> Result<usize, String>,
    ) -> Checked {
        let Some(key) = (self.previous.is_some() || self.recorder.is_some())
            .then(|| serde_json::to_vec(&(case, mode)).map(|data| Sha256::digest(&data).into()))
        else {
            return Checked {
                result: run(&mut Observation::default()),
                decision: Decision::Fresh,
            };
        };
        match key {
            Ok(key) => self.check_key(key, run),
            Err(error) => Checked {
                result: Err(error.to_string()),
                decision: Decision::Fresh,
            },
        }
    }

    fn check_key(
        &self,
        key: Hash,
        run: impl FnOnce(&mut Observation) -> Result<usize, String>,
    ) -> Checked {
        let previous = self
            .previous
            .as_ref()
            .and_then(|receipt| receipt.passes.get(&key));
        let verdict = self.verdict(previous).and_then(|()| {
            if self.exact
                && !self.shadow
                && self.traces
                && previous.is_some_and(|pass| pass.trace.is_none())
            {
                Err("missing trace")
            } else {
                Ok(())
            }
        });
        if let (Ok(()), Some(pass)) = (verdict, previous)
            && self.exact
            && !self.shadow
        {
            let result = self.save(key, pass).map(|()| pass.readings);
            return Checked {
                result,
                decision: Decision::Reused,
            };
        }
        let observe = self.recorder.is_some() || verdict.is_ok();
        let mut observation = Observation(observe.then(Sha256::new));
        let (result, trace) = if self.traces {
            let (result, trace) = print_trace::record(|| run(&mut observation));
            (result, result_trace(trace))
        } else {
            (run(&mut observation), None)
        };
        let observation = observation.finish();
        let decision = match (verdict, previous) {
            (Ok(()), Some(pass))
                if result.as_ref().ok() == Some(&pass.readings)
                    && observation == Some(pass.observation) =>
            {
                Decision::Confirmed
            }
            (Ok(()), _) => Decision::Contradicted,
            (Err(reason), _) if self.previous.is_some() => Decision::Rerun(reason),
            _ => Decision::Fresh,
        };
        let result = result.and_then(|readings| {
            if let Some(observation) = observation {
                self.save(
                    key,
                    &Pass {
                        readings,
                        observation,
                        trace,
                    },
                )?;
            }
            Ok(readings)
        });
        Checked { result, decision }
    }

    fn verdict(&self, pass: Option<&Pass>) -> Result<(), &'static str> {
        if let Some(reason) = self.unavailable
            && self.changes.is_none()
        {
            return Err(reason);
        }
        let pass = pass.ok_or("new or edited case")?;
        if self.exact {
            return Ok(());
        }
        let trace = pass.trace.as_ref().ok_or("missing trace")?;
        let changes = self.changes.as_ref().ok_or("grammar changed")?;
        changes.verdict(trace).map_or(Ok(()), Err)
    }

    fn save(&self, key: Hash, pass: &Pass) -> Result<(), String> {
        if let Some(recorder) = &self.recorder {
            let mut recorder = recorder.lock().map_err(|e| e.to_string())?;
            // Keep large individual traces out of an otherwise reusable receipt.
            let trace = pass
                .trace
                .as_ref()
                .filter(|trace| self.traces && trace_size(trace) <= MAX_LINE / 12)
                .cloned();
            let pass = Pass {
                readings: pass.readings,
                observation: pass.observation,
                trace,
            };
            recorder.write(&Entry::Passed { key, pass })?;
        }
        Ok(())
    }

    pub(super) fn finish(&self, checked: &[Checked], cases: &[&Case]) -> Result<(), String> {
        let mut reused = 0;
        let mut confirmed = 0;
        let mut contradicted = Vec::new();
        let mut rerun = BTreeMap::<&str, usize>::new();
        for (result, case) in checked.iter().zip(cases) {
            match result.decision {
                Decision::Reused => reused += 1,
                Decision::Confirmed => confirmed += 1,
                Decision::Contradicted => contradicted.push(&case.name),
                Decision::Rerun(reason) => *rerun.entry(reason).or_default() += 1,
                Decision::Fresh => {}
            }
        }
        if self.previous.is_some() {
            eprintln!(
                "{}",
                oracle_ir_grammar::model::value::node!({
                    "family_reuse": {
                        "reused": reused, "shadow_confirmed": confirmed, "shadow_contradicted": contradicted,
                        "rerun": rerun, "checked": checked.len() - reused,
                        "reuse_blocked": self.unavailable,
                    }
                })
            );
        }
        if checked.iter().all(|row| row.result.is_ok())
            && contradicted.is_empty()
            && let Some(recorder) = &self.recorder
        {
            let mut recorder = recorder.lock().map_err(|error| error.to_string())?;
            recorder.write(&Entry::Complete {
                passed: checked.len(),
            })?;
            recorder.stream.flush().map_err(|error| error.to_string())?;
        }
        if contradicted.is_empty() {
            Ok(())
        } else {
            Err("family shadow reuse contradicted by fresh checks".into())
        }
    }
}

fn result_trace(trace: print_trace::Trace) -> Option<Saved> {
    (!trace.words.is_empty()).then(|| Saved::from_trace(&trace))
}

fn trace_size(trace: &Saved) -> usize {
    trace.rules.len()
        + trace.prefixes.len()
        + trace.features.len()
        + trace.words.len()
        + trace.pairs.len()
        + trace.vocabulary.len()
}

#[cfg(test)]
#[path = "../../tests/family_reuse.rs"]
mod tests;
