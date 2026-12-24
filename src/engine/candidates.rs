//! Which whole readings of a text are worth binding.
//!
//! A text's candidates are every combination of what its words can mean, and "it" can mean
//! several things. Binding settles which combinations stand, but each costs as much as the
//! whole card, so the ones whose outcome is plain from their own symbols go first.
use crate::heads::Digest;
use crate::model::value::Value;
use rustc_hash::FxHashMap;
use std::rc::Rc;

/// References that only bind after a marker in the same text, and that marker. The binder
/// sets each focus at its marker and nowhere else.
const FOCUS: [(&[&str], &str); 2] = [
    (
        &[
            "created_reference",
            "created_reference_single",
            "created_batch_reference",
            "created_named_reference",
        ],
        "created_result",
    ),
    (
        &["counter_reference", "counter_reference_single"],
        "counter_choice",
    ),
];

/// The candidates that could bind to a reading of their own, in their order: not those
/// that refer to what nothing in them supplies, nor those the binder cannot tell from an
/// earlier one. When none could, all of them, so that binding says what is wrong.
pub(crate) fn distinct(values: Vec<Rc<Value>>) -> Vec<Rc<Value>> {
    if values.len() < 2 {
        return values;
    }
    let mut kept: Vec<(usize, Positions)> = Vec::new();
    let mut alike: FxHashMap<u128, Vec<usize>> = FxHashMap::default();
    for (index, value) in values.iter().enumerate() {
        let mut scan = Scan::default();
        scan.value(value);
        if scan.lacks_focus() {
            continue;
        }
        let positions = Positions::of(scan.positions);
        let mut digest = Digest::default();
        positions.digest(value, &mut 0, &mut digest);
        let alike = alike.entry(digest.key()).or_default();
        let repeats = alike.iter().any(|&at| {
            let (earlier, ranks) = &kept[at];
            ranks.order == positions.order && same(&values[*earlier], value)
        });
        if !repeats {
            alike.push(kept.len());
            kept.push((index, positions));
        }
    }
    if kept.is_empty() {
        return values;
    }
    kept.into_iter()
        .map(|(index, _)| Rc::clone(&values[index]))
        .collect()
}

/// What one candidate's symbols say, in the order they are held.
#[derive(Default)]
struct Scan {
    wants: [bool; FOCUS.len()],
    has: [bool; FOCUS.len()],
    positions: Vec<u64>,
}

impl Scan {
    fn value(&mut self, value: &Value) {
        match value {
            Value::Object(object) => {
                if let Some(name) = object.get("$sym").and_then(Value::as_str) {
                    for (index, (references, marker)) in FOCUS.iter().enumerate() {
                        self.wants[index] |= references.contains(&name);
                        self.has[index] |= *marker == name;
                    }
                    self.positions
                        .extend(object.get("at").and_then(Value::as_u64));
                }
                object.values().for_each(|item| self.value(item));
            }
            Value::Array(items) => items.iter().for_each(|item| self.value(item)),
            _ => {}
        }
    }

    fn lacks_focus(&self) -> bool {
        self.wants
            .iter()
            .zip(self.has)
            .any(|(wants, has)| *wants && !has)
    }
}

/// Where a candidate's symbols were read, each as its place among the others. The binder
/// takes symbols in the order of the text and compares positions; it never measures them.
struct Positions {
    order: Vec<usize>,
}

impl Positions {
    fn of(positions: Vec<u64>) -> Self {
        let mut places = positions.clone();
        places.sort_unstable();
        places.dedup();
        let order = positions
            .iter()
            .map(|at| places.partition_point(|place| place < at))
            .collect();
        Self { order }
    }

    fn digest(&self, value: &Value, next: &mut usize, state: &mut Digest) {
        match value {
            Value::Object(object) => {
                let placed = is_placed(value);
                state.word(object.len() as u64);
                if placed {
                    state.word(self.order.get(*next).copied().unwrap_or_default() as u64);
                    *next += 1;
                }
                for (name, item) in object {
                    if !(placed && name == "at") {
                        state.word(crate::heads::value_digest(&Value::from(name.as_str())) as u64);
                        self.digest(item, next, state);
                    }
                }
            }
            Value::Array(items) => {
                state.word(1 + ((items.len() as u64) << 8));
                items.iter().for_each(|item| self.digest(item, next, state));
            }
            other => state.digest(crate::heads::value_digest(other)),
        }
    }
}

fn is_placed(value: &Value) -> bool {
    value["$sym"].is_string() && value["at"].is_u64()
}

/// Whether two candidates are equal but for where their symbols were read.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(left), Value::Object(right)) => {
            let placed = is_placed(a);
            left.len() == right.len()
                && placed == is_placed(b)
                && left
                    .iter()
                    .zip(right.iter())
                    .all(|((name, a), (other, b))| {
                        name == other && (placed && name == "at" || same(a, b))
                    })
        }
        (Value::Array(left), Value::Array(right)) => {
            left.len() == right.len() && left.iter().zip(right).all(|(a, b)| same(a, b))
        }
        _ => a == b,
    }
}
