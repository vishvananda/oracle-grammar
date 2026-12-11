//! The Oracle spelling of a face's loyalty headings. Quoted abilities and
//! explicit derivation keys retain the notation emitted by the grammar.

pub(super) fn prefers_bare(types: &[String], key: &[String]) -> bool {
    key.is_empty() && types.iter().any(|kind| kind == "Planeswalker")
}

pub(super) fn spellings(text: String, bare: bool) -> impl Iterator<Item = String> {
    bare.then(|| bare_headings(&text))
        .flatten()
        .into_iter()
        .chain([text])
}

pub(super) fn bare_headings(text: &str) -> Option<String> {
    if !text.contains("]:") {
        return None;
    }
    let mut out = None::<String>;
    let mut quoted = false;
    let mut reminder = 0usize;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        if !quoted
            && reminder == 0
            && let Some((cost, body)) = heading(line)
        {
            let spelled = out.get_or_insert_with(|| {
                let mut spelled = String::with_capacity(text.len());
                spelled.push_str(&text[..offset]);
                spelled
            });
            spelled.push_str(cost);
            spelled.push(':');
            spelled.push_str(body);
        } else if let Some(spelled) = &mut out {
            spelled.push_str(line);
        }
        for ch in line.bytes() {
            match ch {
                b'"' => quoted = !quoted,
                b'(' if !quoted => reminder += 1,
                b')' if !quoted => reminder = reminder.saturating_sub(1),
                _ => {}
            }
        }
        offset += line.len();
    }
    out
}

fn heading(line: &str) -> Option<(&str, &str)> {
    let (cost, body) = line.strip_prefix('[')?.split_once("]:")?;
    if cost == "0" {
        return Some((cost, body));
    }
    let amount = cost.strip_prefix(['+', '−'])?;
    (amount == "X" || !amount.is_empty() && amount.bytes().all(|digit| digit.is_ascii_digit()))
        .then_some((cost, body))
}
