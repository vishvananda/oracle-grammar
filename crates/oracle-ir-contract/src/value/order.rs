use super::{Number, Value};
use std::cmp::Ordering;

impl Value {
    /// Stable ordering for commutative IR operands, matching published schemas.
    pub fn canonical_cmp(&self, other: &Self) -> Ordering {
        compare(self, other, (None, None))
    }

    /// Encoded size for legacy byte budgets, computed without an output buffer.
    pub fn encoded_len(&self) -> usize {
        fn size(value: &Value, depth: u16) -> usize {
            if depth == 512 {
                return usize::MAX;
            }
            match value {
                Value::Null => 4,
                Value::Bool(true) => 4,
                Value::Bool(false) => 5,
                Value::Number(number) => written(*number).len(),
                Value::String(text) => text_size(text),
                Value::Array(items) => items
                    .iter()
                    .fold(collection_size(items.len()), |bytes, item| {
                        bytes.saturating_add(size(item, depth + 1))
                    }),
                Value::Object(fields) => {
                    fields
                        .iter()
                        .fold(collection_size(fields.len()), |bytes, (key, item)| {
                            bytes
                                .saturating_add(text_size(key))
                                .saturating_add(1)
                                .saturating_add(size(item, depth + 1))
                        })
                }
            }
        }
        size(self, 0)
    }
}

fn collection_size(len: usize) -> usize {
    2 + len.saturating_sub(1)
}

fn text_size(text: &str) -> usize {
    2 + text.len()
        + text
            .bytes()
            .map(|b| match b {
                b'"' | b'\\' | 8 | 9 | 10 | 12 | 13 => 1,
                0..=31 => 5,
                _ => 0,
            })
            .sum::<usize>()
}

fn escape(byte: u8) -> ([u8; 6], usize) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let code = match byte {
        b'"' | b'\\' => byte,
        8 => b'b',
        9 => b't',
        10 => b'n',
        12 => b'f',
        13 => b'r',
        0..=31 => {
            return (
                [
                    b'\\',
                    b'u',
                    b'0',
                    b'0',
                    HEX[(byte >> 4) as usize],
                    HEX[(byte & 15) as usize],
                ],
                6,
            );
        }
        _ => return ([byte, 0, 0, 0, 0, 0], 1),
    };
    ([b'\\', code, 0, 0, 0, 0], 2)
}

fn compare_text(a: &str, b: &str) -> Ordering {
    fn bytes(text: &str) -> impl Iterator<Item = u8> + '_ {
        text.bytes()
            .flat_map(|b| {
                let (bytes, len) = escape(b);
                bytes.into_iter().take(len)
            })
            .chain(std::iter::once(b'"'))
    }
    if a == b {
        Ordering::Equal
    } else {
        bytes(a).cmp(bytes(b))
    }
}

struct Digits {
    bytes: [u8; 32],
    len: usize,
}

impl Digits {
    fn bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
    fn len(&self) -> usize {
        self.len
    }
}

fn written(number: Number) -> Digits {
    let mut integer = itoa::Buffer::new();
    let mut float = zmij::Buffer::new();
    let text = if let Some(n) = number.as_u64() {
        integer.format(n)
    } else if let Some(n) = number.as_i64() {
        integer.format(n)
    } else {
        float.format_finite(number.as_f64().expect("finite semantic number"))
    };
    let mut out = Digits {
        bytes: [0; 32],
        len: text.len(),
    };
    out.bytes[..out.len].copy_from_slice(text.as_bytes());
    out
}

fn first(value: &Value) -> u8 {
    match value {
        Value::Null => b'n',
        Value::Bool(true) => b't',
        Value::Bool(false) => b'f',
        Value::Number(n) => written(*n).bytes[0],
        Value::String(_) => b'"',
        Value::Array(_) => b'[',
        Value::Object(_) => b'{',
    }
}

fn compare(a: &Value, b: &Value, (after_a, after_b): (Option<u8>, Option<u8>)) -> Ordering {
    match (a, b) {
        (Value::String(a), Value::String(b)) => compare_text(a, b),
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (written(*a), written(*b));
            if a.bytes() == b.bytes() {
                return Ordering::Equal;
            }
            a.bytes()
                .iter()
                .copied()
                .chain(after_a)
                .cmp(b.bytes().iter().copied().chain(after_b))
        }
        (Value::Array(a), Value::Array(b)) => {
            for (index, (left, right)) in a.iter().zip(b).enumerate() {
                let next = (
                    after_item(a.len(), index, b']'),
                    after_item(b.len(), index, b']'),
                );
                let order = compare(left, right, next);
                if order != Ordering::Equal {
                    return order;
                }
            }
            let common = a.len().min(b.len());
            let next = |items: &[Value]| {
                if common == 0 {
                    items.first().map_or(b']', first)
                } else {
                    after_item(items.len(), common - 1, b']').unwrap()
                }
            };
            next(a).cmp(&next(b))
        }
        (Value::Object(a), Value::Object(b)) => {
            for (index, ((left_key, left), (right_key, right))) in
                a.sorted().zip(b.sorted()).enumerate()
            {
                let order = compare_text(left_key, right_key).then_with(|| {
                    let next = (
                        after_item(a.len(), index, b'}'),
                        after_item(b.len(), index, b'}'),
                    );
                    compare(left, right, next)
                });
                if order != Ordering::Equal {
                    return order;
                }
            }
            b.len().cmp(&a.len())
        }
        _ => first(a).cmp(&first(b)),
    }
}

fn after_item(len: usize, index: usize, close: u8) -> Option<u8> {
    Some(if index + 1 < len { b',' } else { close })
}
