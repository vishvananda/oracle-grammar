//! The lexical level: text to tokens and back. `grammar/lexical.ebnf` declares the
//! same language. Spacing and sentence capitals are not grammar: a text is
//! accepted only when detokenizing its tokens reproduces it byte for byte.
use rustc_hash::FxHashSet as HashSet;
use serde::{Deserialize, Serialize};

mod spacing;
pub(crate) use spacing::{restore_spacing, spacing_changes};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Token {
    /// A word, in the case a mid-sentence occurrence has.
    Word(String),
    Number(u32),
    /// A number written with thousands separators, as in `1,000 life`.
    Grouped(u32),
    /// One punctuation character, including the braces of a `{T}` symbol.
    Mark(char),
    /// This card's name, as a spelling index into the context's names.
    SelfName(u8),
    Newline,
    /// A complete name attested by the current source's Meld relationship.
    MeldName(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MeldNames {
    pub partner: String,
    pub result: String,
}

impl MeldNames {
    pub(crate) fn valid_for(&self, source: &str) -> bool {
        self.partner != self.result
            && [&self.partner, &self.result].into_iter().all(|name| {
                !name.is_empty()
                    && name.len() <= 4096
                    && name.as_str() != source
                    && name.trim() == name
                    && !name.chars().any(char::is_control)
            })
    }

    fn at<'a>(&'a self, rest: &str, before: &[Token]) -> Option<&'a str> {
        let word_is =
            |token: &Token, expected| matches!(token, Token::Word(word) if word == expected);
        let (name, delimiter) = match before {
            [.., named] if word_is(named, "named") => (&self.partner, ','),
            [.., meld, them, into]
                if word_is(meld, "meld") && word_is(them, "them") && word_is(into, "into") =>
            {
                (&self.result, '.')
            }
            _ => return None,
        };
        let suffix = rest.strip_prefix(name.as_str())?;
        (suffix.starts_with(delimiter) || delimiter == ',' && suffix.starts_with(" are "))
            .then_some(name)
    }
}

/// What the tokenizer needs from outside the text: the card's names, longest first.
#[derive(Debug, Clone, Default)]
pub struct Names {
    pub names: Vec<String>,
}

impl Names {
    pub fn of(full: &str) -> Self {
        let mut names = vec![full.to_string()];
        if let Some((short, _)) = full.split_once(", ") {
            names.push(short.to_string());
        }
        if let Some((short, _)) = full.split_once(" of ") {
            let short = short.trim_end_matches(',');
            if !short.is_empty() {
                names.push(short.to_string());
            }
        }
        if let Some((short, _)) = full.split_once(" the ") {
            let short = short.trim_end_matches(',');
            if !short.is_empty() {
                names.push(short.to_string());
            }
        }
        names.sort_by_key(|n| std::cmp::Reverse(n.len()));
        names.dedup();
        Self { names }
    }

    /// Candidate self-name spellings, checked by lexical context. The part
    /// before a comma can be printed on any card. Legendary type context
    /// enables additional spelling heuristics. See MTG CR 201.5c.
    pub fn for_card(full: &str, types: &[String]) -> Self {
        if types.is_empty() {
            return Self::of(full);
        }
        if !types.iter().any(|t| t == "Legendary") {
            let mut names = vec![full.to_string()];
            if let Some((short, _)) = full.split_once(", ").filter(|(short, _)| !short.is_empty()) {
                names.push(short.to_string());
            }
            return Self { names };
        }
        let mut names = vec![full.to_string()];
        let mut has_sep = false;
        for sep in [", ", " of ", " the ", " and the "] {
            if let Some((short, _)) = full.split_once(sep) {
                let short = short.trim_end_matches(',');
                if !short.is_empty() {
                    names.push(short.to_string());
                }
                has_sep = true;
            }
        }
        let words: Vec<&str> = full.split_whitespace().collect();
        if words.len() >= 3 {
            if matches!(
                words[0],
                "Dr." | "Captain" | "Commander" | "Ensign" | "Lieutenant"
            ) {
                let personal_name = full.split_once(", ").map_or(full, |(name, _)| name);
                let mut personal_words = personal_name.split_whitespace();
                if let (Some(title), Some(last)) = (personal_words.next(), personal_words.last()) {
                    names.push(format!("{title} {last}"));
                }
            }
            if words[0] == "King" {
                let second = words[1].trim_end_matches(',');
                if !second.is_empty() {
                    names.push(format!("{} {second}", words[0]));
                    if words[2] == "of" {
                        names.push(second.to_string());
                    }
                }
            }
        }
        if !has_sep && words.len() >= 2 {
            let first = words[0].trim_end_matches(',');
            let planeswalker = types.iter().any(|t| t == "Planeswalker");
            let background = types.iter().any(|t| t == "Background");
            let is_subtype = types.iter().any(|t| t == first);
            if first.len() >= 2
                && !matches!(first, "The" | "A" | "An")
                && !background
                && if planeswalker {
                    is_subtype
                } else {
                    !is_subtype
                }
            {
                names.push(first.to_string());
            }
        }
        names.sort_by_key(|n| std::cmp::Reverse(n.len()));
        names.dedup();
        Self { names }
    }

    /// Which spelling a card prints: a legend goes by the part before its comma.
    pub fn printed(&self, context: &[String]) -> u8 {
        let full = self.names.first().map_or("", String::as_str);
        let short = full.split_once(", ").and_then(|(first, rest)| {
            // A coordinated list names the whole source, including its plural subject.
            (!rest.contains(", and ")).then_some(first)
        });
        let legend = context.iter().any(|name| name == "Legendary");
        let index = self
            .names
            .iter()
            .position(|name| legend && Some(name.as_str()) == short);
        index.and_then(|at| u8::try_from(at).ok()).unwrap_or(0)
    }
}

/// An em dash written tight against a word, as in `Ward\u{2014}Pay 2 life.`
pub const TIGHT_DASH: char = '\u{2015}';
/// Before a word capitalized where no sentence begins, as in `{T}, Sacrifice`.
/// It is a token, so the grammar says where this spelling is allowed.
pub const CAPITAL: char = '\u{2191}';
/// Before a word in lower case where a sentence would begin, as in `"bands with other`.
pub const LOWER: char = '\u{2193}';
/// A plus sign tight against the number before it, as in `Station 7+`.
pub const TIGHT_PLUS: char = '\u{207A}';
/// A hyphen tight against the number before it, as in `LEVEL 1-3` or `20-sided`.
pub const TIGHT_HYPHEN: char = '\u{2011}';
/// A hyphen with spaces on both sides, as in `Choose one - Planeswalk`.
pub const SPACED_HYPHEN: char = '\u{2012}';

/// An uninterrupted spaced ellipsis, written as three separately spaced dots.
pub const SPACED_ELLIPSIS: char = '…';
/// A closing double quote after a reminder sentence without an opening quote.
pub const ORPHAN_REMINDER_QUOTE: char = '”';

const MARKS: &str = "@.,:;\"'()+-\u{2212}/\u{2022}\u{2014}{}[]|!?&∞=❖";

/// The possessive of a card's own name, a token apart from the name.
pub const POSSESSIVE: &str = "'s";

fn is_word_byte(c: char) -> bool {
    c.is_alphanumeric() || c == '\'' || c == '-' || c == '\u{2019}'
}

/// Is the quote mark that ends `before` an opening one?
fn opens(before: &[Token], mark: char) -> bool {
    before
        .iter()
        .filter(|token| **token == Token::Mark(mark))
        .count()
        % 2
        == 1
}

/// A sentence begins after `before`, so a capital is spelling, not vocabulary.
/// A closing quote or reminder parenthesis ends a sentence when its last
/// token inside is a full stop. Inline parentheticals without one do not.
fn starts_sentence(before: &[Token]) -> bool {
    match before.last() {
        None
        | Some(Token::Newline)
        | Some(Token::Mark('.' | ':' | '\u{2022}' | '\u{2014}' | '\u{2015}' | '(' | '|')) => true,
        Some(Token::Mark(')')) => matches!(
            before.len().checked_sub(2).map(|i| &before[i]),
            Some(Token::Mark('.' | ORPHAN_REMINDER_QUOTE))
        ),
        Some(Token::Mark(mark @ ('"' | '\''))) => {
            opens(before, *mark)
                || matches!(
                    before.len().checked_sub(2).map(|i| &before[i]),
                    Some(Token::Mark('.'))
                )
        }
        _ => false,
    }
}

pub(crate) fn lower_first(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

fn upper_first(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// A card's own name takes no article (with optional color/type adjectives) and no `this`,
/// so `a Wall` on `Wall of Junk`, `this Case` on `Case of the Lost Witness`, and
/// `a colorless Noggle` on `Noggle the Mind` are types.
fn after_article(before: &[Token]) -> bool {
    let mut i = before.len();
    while i > 0 {
        let Token::Word(word) = &before[i - 1] else {
            return false;
        };
        if matches!(word.as_str(), "a" | "an" | "another" | "this" | "each") {
            return true;
        }
        if matches!(
            word.as_str(),
            "colorless"
                | "white"
                | "blue"
                | "black"
                | "red"
                | "green"
                | "artifact"
                | "enchantment"
                | "legendary"
                | "snow"
                | "basic"
                | "nonland"
        ) {
            i -= 1;
            continue;
        }
        return false;
    }
    false
}

/// A card's own name never acts as a subtype modifier directly before a type noun
/// (e.g. `target Assembly-Worker creature` on `Assembly-Worker`), unless preceded by `named`
/// (e.g. `a permanent named Deathpact Angel card`).
fn modifies_type_noun(before: &[Token], text: &str, at: usize, length: usize) -> bool {
    if matches!(before.last(), Some(Token::Word(word)) if word == "named") {
        return false;
    }
    matches!(
        text[at + length..].strip_prefix(' ').map(|rest| {
            let end = rest.find(|d| !is_word_byte(d)).unwrap_or(rest.len());
            &rest[..end]
        }),
        Some(
            "creature"
                | "creatures"
                | "permanent"
                | "permanents"
                | "spell"
                | "spells"
                | "card"
                | "cards"
                | "token"
                | "tokens"
        )
    )
}

/// A card's name appearing as the proper suffix of a longer card or token name after
/// `named` (e.g. `named Keeper of Kookus`) or in a `(Transforms from ...)` heading
/// is part of that referenced name. Bare `named <SelfName>` stays a self-name.
fn proper_name_suffix(before: &[Token]) -> bool {
    let mut i = before.len();
    let mut seen_prefix = false;
    while i > 0 {
        match &before[i - 1] {
            Token::Word(word) if word == "named" => return seen_prefix,
            Token::Word(word)
                if word == "from"
                    && i >= 3
                    && matches!(&before[i - 3..i - 1],
                        [Token::Mark('('), Token::Word(verb)] if verb == "transforms") =>
            {
                return true;
            }
            Token::Word(word)
                if word.starts_with(char::is_uppercase)
                    || matches!(
                        word.as_str(),
                        "of" | "the" | "and" | "in" | "to" | "from" | "for" | "on"
                    ) =>
            {
                seen_prefix = true;
                i -= 1;
            }
            _ => return false,
        }
    }
    false
}

/// A shortened self-name is not a self-reference when it starts a longer proper name
/// (e.g. `Marit Lage`, `named Mitotic Slime`, `named Nissa's Chosen`).
fn proper_name_prefix(text: &str, at: usize, length: usize) -> bool {
    let after = &text[at + length..];
    let after = after.strip_prefix(POSSESSIVE).unwrap_or(after);
    after
        .strip_prefix(' ')
        .and_then(|rest| rest.chars().next())
        .is_some_and(|ch| ch.is_ascii_uppercase())
}

/// A sentence-initial card name that spells a grammar verb before `target` (as on `Exile`
/// and `Regenerate`) is that imperative verb, never a self-reference.
fn imperative_verb(
    text: &str,
    at: usize,
    length: usize,
    before: &[Token],
    vocabulary: &HashSet<String>,
) -> bool {
    starts_sentence(before) && text[at + length..].starts_with(" target") && {
        let word = lower_first(&text[at..at + length]);
        crate::print_trace::vocabulary_query(&word);
        vocabulary.contains(word.as_str())
    }
}

fn name_at(text: &str, at: usize, names: &Names) -> Option<(u8, usize)> {
    let rest = &text[at..];
    for (index, name) in names.names.iter().enumerate() {
        if !name.is_empty()
            && rest.starts_with(name.as_str())
            && !rest[name.len()..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric)
        {
            return Some((u8::try_from(index).ok()?, name.len()));
        }
    }
    None
}

/// A short name alone on its line, as `Storm` on `Storm of Memories`, is the
/// keyword it spells: a reference to the card is never a whole line.
fn keyword_line(
    text: &str,
    at: usize,
    length: usize,
    index: u8,
    vocabulary: &HashSet<String>,
) -> bool {
    let alone = (at == 0 || text[..at].ends_with('\n'))
        && (text.len() == at + length || text[at + length..].starts_with('\n'));
    index > 0 && alone && {
        let word = lower_first(&text[at..at + length]);
        crate::print_trace::vocabulary_query(&word);
        vocabulary.contains(word.as_str())
    }
}

/// Digits in groups of three after a comma, as in `1,000`, and their length.
/// A comma not followed by exactly three digits is punctuation.
pub(crate) fn grouped(rest: &str) -> Option<(u32, usize)> {
    let bytes = rest.as_bytes();
    let lead = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
    if !(1..=3).contains(&lead) {
        return None;
    }
    let mut end = lead;
    while bytes.get(end) == Some(&b',')
        && bytes
            .get(end + 1..end + 4)
            .is_some_and(|g| g.iter().all(u8::is_ascii_digit))
        && !bytes.get(end + 4).is_some_and(u8::is_ascii_digit)
    {
        end += 4;
    }
    if end == lead {
        return None;
    }
    let digits: String = rest[..end].chars().filter(char::is_ascii_digit).collect();
    Some((digits.parse().ok()?, end))
}

pub(crate) fn grouped_literal(word: &str) -> Option<u32> {
    let (value, len) = grouped(word)?;
    (len == word.len()).then_some(value)
}

/// A decimal terminal is one contiguous word with a digit on each side.
pub(crate) fn decimal_literal(rest: &str) -> Option<&str> {
    let (whole, fraction) = rest.split_once('.')?;
    if whole.is_empty() || !whole.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let end = fraction.bytes().take_while(u8::is_ascii_digit).count();
    if end == 0 || fraction[end..].starts_with(is_word_byte) {
        return None;
    }
    Some(&rest[..whole.len() + 1 + end])
}

pub(crate) fn literal_number(word: &str) -> Option<u32> {
    word.parse().ok().or_else(|| grouped_literal(word))
}

fn with_separators(value: u32) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// Split text into tokens, or refuse it. `vocabulary` holds the grammar's words,
/// so a sentence-initial `Goblins` keeps its capital and `Draw` loses it.
pub fn tokenize(
    text: &str,
    names: &Names,
    vocabulary: &HashSet<String>,
) -> Result<Vec<Token>, String> {
    tokenize_with_headings(text, names, vocabulary, &[], None)
}

pub(crate) fn tokenize_with_headings(
    text: &str,
    names: &Names,
    vocabulary: &HashSet<String>,
    labels: &[String],
    meld: Option<&MeldNames>,
) -> Result<Vec<Token>, String> {
    tokenize_impl::<false>(text, names, vocabulary, labels, meld, &mut Vec::new())
}

/// Byte ranges in the untouched input. Scanner-only markers have empty ranges.
pub(crate) type Span = std::ops::Range<usize>;

pub(crate) fn tokenize_spanned(
    text: &str,
    names: &Names,
    vocabulary: &HashSet<String>,
    labels: &[String],
    meld: Option<&MeldNames>,
) -> Result<(Vec<Token>, Vec<Span>), String> {
    let mut spans = Vec::with_capacity(text.len() / 4);
    let tokens = tokenize_impl::<true>(text, names, vocabulary, labels, meld, &mut spans)?;
    Ok((tokens, spans))
}

fn tokenize_impl<const SPANS: bool>(
    text: &str,
    names: &Names,
    vocabulary: &HashSet<String>,
    labels: &[String],
    meld: Option<&MeldNames>,
    spans: &mut Vec<Span>,
) -> Result<Vec<Token>, String> {
    let labels = if text.contains(" — ") { labels } else { &[] };
    let tokens = scan::<SPANS>(text, names, vocabulary, labels, meld, spans)?;
    let rendered = detokenize(&tokens, names);
    if rendered == text || spacing::matches_sentence_spacing(text, &rendered, |_| {}) {
        crate::print_trace::tokens(&tokens);
        Ok(tokens)
    } else {
        Err(format!("noncanonical spacing or case: {rendered:?}"))
    }
}

/// Match the grammar's allowlisted heading at the start of a line.
pub(crate) fn presentation_heading<'a>(
    line: &'a str,
    labels: &[String],
) -> Option<(&'a str, &'a str)> {
    let (heading, body) = line.split_once(" — ")?;
    let label = heading.trim_end();
    (!body.is_empty()
        && labels.iter().any(|known| {
            label.eq_ignore_ascii_case(known)
                || (!label.is_ascii()
                    && !known.is_ascii()
                    && label.to_lowercase() == known.to_lowercase())
        }))
    .then_some((heading, body))
}

/// A card name ending in `!` or `?` absorbs a sentence-ending period in Oracle text
/// (e.g. `Exile Blood for the Blood God!`).
fn name_ends_sentence(names: &Names, index: u8) -> bool {
    names
        .names
        .get(usize::from(index))
        .is_some_and(|name| name.ends_with(['!', '?']))
}

/// Whether `after` begins a new sentence immediately following a `!`/`?`-ending self-name.
fn self_name_ends_sentence(after: &str, before: &[Token], vocabulary: &HashSet<String>) -> bool {
    if after.is_empty() || after.starts_with(['\n', ')']) {
        return true;
    }
    if after.starts_with('"') && opens(before, '"') {
        return true;
    }
    if let Some(rest) = after.strip_prefix(' ') {
        let end = rest.find(|d| !is_word_byte(d)).unwrap_or(rest.len());
        let word = &rest[..end];
        if !word.is_empty() {
            let lower = lower_first(word);
            if word != lower {
                crate::print_trace::vocabulary_query(&lower);
                return vocabulary.contains(lower.as_str());
            }
        }
    }
    false
}

/// Numeric words in rule text are exact grammar terminals.
fn numeric_literal(rest: &str, end: usize, vocabulary: &HashSet<String>) -> Option<usize> {
    let length = rest
        .find(|ch: char| !ch.is_alphanumeric())
        .unwrap_or(rest.len());
    let suffix = &rest[end..length];
    if matches!(suffix, "st" | "nd" | "rd" | "th") {
        return ordinal_literal(rest, end, vocabulary);
    }
    (length > end && vocabulary.contains(&rest[..length])).then_some(length)
}

/// Ordinals may be declared as exact grammar literals, never as words or numbers.
fn ordinal_literal(rest: &str, end: usize, vocabulary: &HashSet<String>) -> Option<usize> {
    let digits = &rest[..end];
    let value: u32 = digits.parse().ok()?;
    let suffix = match (value % 100, value % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    let length = end + suffix.len();
    rest.get(length..)?;
    let literal = &rest[..length];
    (rest[end..].starts_with(suffix)
        && !rest[length..].starts_with(is_word_byte)
        && vocabulary.contains(literal))
    .then_some(length)
}

fn scan<const SPANS: bool>(
    text: &str,
    names: &Names,
    vocabulary: &HashSet<String>,
    labels: &[String],
    meld: Option<&MeldNames>,
    spans: &mut Vec<Span>,
) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::with_capacity(text.len() / 4);
    let mut at = 0;
    let mut heading_end = 0;
    while at < text.len() {
        let start = at;
        let before = tokens.len();
        let rest = &text[at..];
        if !labels.is_empty() && (at == 0 || text.as_bytes()[at - 1] == b'\n') {
            let end = rest.find('\n').unwrap_or(rest.len());
            if let Some((heading, _)) = presentation_heading(&rest[..end], labels) {
                heading_end = at + heading.len();
            }
        }
        let c = rest.chars().next().ok_or("empty character")?;
        let word_start = at == 0 || !text[..at].ends_with(char::is_alphanumeric);
        if at >= heading_end
            && word_start
            && let Some(name) = meld.and_then(|meld| meld.at(rest, &tokens))
        {
            tokens.push(Token::MeldName(name.to_string()));
            at += name.len();
            if SPANS {
                spans.push(start..at);
            }
            continue;
        }
        // The literal heading owns its spelling, even when it contains the card name.
        if at >= heading_end
            && word_start
            && !after_article(&tokens)
            && !proper_name_suffix(&tokens)
            && let Some((index, length)) = name_at(text, at, names)
            && !modifies_type_noun(&tokens, text, at, length)
            && !(index > 0 && proper_name_prefix(text, at, length))
            && !keyword_line(text, at, length, index, vocabulary)
            && !imperative_verb(text, at, length, &tokens, vocabulary)
        {
            tokens.push(Token::SelfName(index));
            at += length;
            if SPANS {
                spans.push(start..at);
            }
            if text[at..].starts_with(POSSESSIVE) {
                tokens.push(Token::Word(POSSESSIVE.to_string()));
                if SPANS {
                    spans.push(at..at + POSSESSIVE.len());
                }
                at += POSSESSIVE.len();
            } else if name_ends_sentence(names, index)
                && self_name_ends_sentence(&text[at..], &tokens, vocabulary)
            {
                tokens.push(Token::Mark('.'));
                if SPANS {
                    spans.push(at..at);
                }
            }
            continue;
        }
        match c {
            '"' if rest.as_bytes().get(1) == Some(&b')')
                && tokens.last() == Some(&Token::Mark('.'))
                && !opens(&tokens, '"') =>
            {
                tokens.push(Token::Mark(ORPHAN_REMINDER_QUOTE));
                at += 1;
            }
            '.' if rest.starts_with(". . .") => {
                tokens.push(Token::Mark(SPACED_ELLIPSIS));
                at += ". . .".len();
            }
            ' ' => at += 1,
            '\n' => {
                tokens.push(Token::Newline);
                at += 1;
            }
            _ if c.is_ascii_digit() && grouped(rest).is_some() => {
                let (value, end) = grouped(rest).ok_or("grouped number")?;
                tokens.push(Token::Grouped(value));
                at += end;
            }
            _ if c.is_ascii_digit() => {
                let end = rest
                    .find(|d: char| !d.is_ascii_digit())
                    .unwrap_or(rest.len());
                let tail = rest[end..].chars().next();
                if tail == Some('.')
                    && let Some(decimal) = decimal_literal(rest)
                    && vocabulary.contains(decimal)
                {
                    tokens.push(Token::Word(decimal.to_owned()));
                    at += decimal.len();
                    if SPANS {
                        spans.push(start..at);
                    }
                    continue;
                }
                if tail.is_some_and(char::is_alphanumeric) {
                    let length = numeric_literal(rest, end, vocabulary)
                        .ok_or_else(|| format!("number glued to a word at {at}"))?;
                    tokens.push(Token::Word(rest[..length].to_owned()));
                    at += length;
                    if SPANS {
                        spans.push(start..at);
                    }
                    continue;
                }
                let value = rest[..end].parse().map_err(|_| "number too large")?;
                tokens.push(Token::Number(value));
                at += end;
            }
            _ if c.is_alphabetic() => {
                let end = rest.find(|d| !is_word_byte(d)).unwrap_or(rest.len());
                let word = &rest[..end];
                let lower = lower_first(word);
                let initial = starts_sentence(&tokens);
                if word != lower {
                    crate::print_trace::vocabulary_query(&lower);
                }
                let folded = initial && word != lower && vocabulary.contains(lower.as_str());
                let inner = matches!(tokens.last(), Some(Token::Mark(',')))
                    && word != lower
                    && vocabulary.contains(lower.as_str());
                if inner {
                    tokens.push(Token::Mark(CAPITAL));
                } else if initial && word == lower && word != upper_first(word) {
                    tokens.push(Token::Mark(LOWER));
                }
                tokens.push(Token::Word(if folded || inner {
                    lower
                } else {
                    word.to_string()
                }));
                at += end;
            }
            '\u{2014}' if at > 0 && !text[..at].ends_with([' ', '\n']) => {
                tokens.push(Token::Mark(TIGHT_DASH));
                at += c.len_utf8();
            }
            '+' if text[..at].ends_with(|d: char| d.is_ascii_digit()) => {
                tokens.push(Token::Mark(TIGHT_PLUS));
                at += c.len_utf8();
            }
            '-' if text[..at].ends_with(' ') && text[at + 1..].starts_with(' ') => {
                tokens.push(Token::Mark(SPACED_HYPHEN));
                at += 1;
            }
            '-' if text[..at].ends_with(|d: char| d.is_ascii_digit()) => {
                tokens.push(Token::Mark(TIGHT_HYPHEN));
                at += c.len_utf8();
            }
            _ if MARKS.contains(c) => {
                tokens.push(Token::Mark(c));
                at += c.len_utf8();
            }
            _ => return Err(format!("unexpected character {c:?} at {at}")),
        }
        if SPANS && tokens.len() != before {
            spans.resize(tokens.len() - 1, start..start);
            spans.push(start..at);
        }
    }
    Ok(tokens)
}

/// The article for a vocabulary spelling, shared by the printer and pack builder.
pub fn indefinite_article(word: &str) -> &'static str {
    let vowel_sound = (word.starts_with(['a', 'e', 'i', 'o', 'u', 'A', 'E', 'I', 'O', 'U', 'X'])
        || word.starts_with("hour"))
        && !word.starts_with("one")
        && !word.starts_with("Uni")
        && !word.starts_with("uni");
    if vowel_sound { "an" } else { "a" }
}

/// English spelling the grammar leaves open: `a` or `an` agrees with the next word's
/// sound. Oracle writes `an X/X` and `an hour`, but `a one-time` and `a unity counter`.
pub fn agree_articles(tokens: &[Token]) -> Vec<Token> {
    tokens
        .iter()
        .enumerate()
        .map(|(index, token)| match (token, tokens.get(index + 1)) {
            (Token::Word(word), Some(Token::Word(next))) if word == "a" || word == "an" => {
                Token::Word(indefinite_article(next).to_owned())
            }
            _ => token.clone(),
        })
        .collect()
}

fn glue_left(token: &Token) -> bool {
    matches!(
        token,
        Token::Mark(
            '.' | ','
                | ':'
                | ';'
                | ')'
                | '!'
                | '?'
                | TIGHT_PLUS
                | TIGHT_HYPHEN
                | ORPHAN_REMINDER_QUOTE
        )
    ) || matches!(token, Token::Word(word) if word == POSSESSIVE)
}

/// Writes tokens with Oracle's spacing and sentence capitals.
pub fn detokenize(tokens: &[Token], names: &Names) -> String {
    let mut out = String::new();
    let mut quotes = Quotes::default();
    for (index, token) in tokens.iter().enumerate() {
        let previous = index.checked_sub(1).map(|i| &tokens[i]);
        if needs_space(previous, token, quotes) {
            out.push(' ');
        }
        match token {
            Token::Mark(CAPITAL | LOWER) => {}
            Token::Mark(SPACED_ELLIPSIS) => out.push_str(". . ."),
            Token::Mark('.') if matches!(previous, Some(Token::SelfName(idx)) if name_ends_sentence(names, *idx)) =>
                {}
            Token::Word(word)
                if starts_sentence(&tokens[..index])
                    || matches!(previous, Some(Token::Mark(CAPITAL))) =>
            {
                out.push_str(&upper_first(word));
            }
            Token::Word(word) => out.push_str(word),
            Token::MeldName(name) => out.push_str(name),
            Token::Number(value) => out.push_str(&value.to_string()),
            Token::Grouped(value) => out.push_str(&with_separators(*value)),
            Token::Mark(mark) => {
                quotes.pass(*mark);
                out.push(spelled(*mark));
            }
            Token::SelfName(index) => {
                if let Some(name) = names.names.get(usize::from(*index)) {
                    out.push_str(name);
                }
            }
            Token::Newline => out.push('\n'),
        }
    }
    out
}

/// The character a mark prints as.
fn spelled(mark: char) -> char {
    match mark {
        TIGHT_DASH => '\u{2014}',
        TIGHT_PLUS => '+',
        TIGHT_HYPHEN | SPACED_HYPHEN => '-',
        ORPHAN_REMINDER_QUOTE => '"',
        other => other,
    }
}

/// Which kinds of quotation are open.
#[derive(Clone, Copy, Default)]
struct Quotes {
    double: bool,
    single: bool,
}

impl Quotes {
    fn pass(&mut self, mark: char) {
        match mark {
            '"' => self.double = !self.double,
            '\'' => self.single = !self.single,
            _ => {}
        }
    }
}

fn needs_space(previous: Option<&Token>, token: &Token, quotes: Quotes) -> bool {
    let Some(previous) = previous else {
        return false;
    };
    if matches!(previous, Token::Newline) || matches!(token, Token::Newline) || glue_left(token) {
        return false;
    }
    match (previous, token) {
        (Token::Mark(CAPITAL | LOWER), _) => false,
        (Token::Mark('}'), Token::Mark('{')) => false,
        (Token::Mark('@'), Token::Mark('@')) => false,
        // `Spree` modes: `+ {1} \u{2014}`.
        (Token::Mark('+'), Token::Mark('{')) => true,
        (
            Token::Mark('(' | '+' | '-' | '\u{2212}' | '/' | '{' | '[' | TIGHT_DASH | TIGHT_HYPHEN),
            _,
        ) => false,
        (_, Token::Mark('/' | '}' | ']' | TIGHT_DASH)) => false,
        // An opening quote takes the next token; a closing one follows the last.
        (Token::Mark('"'), _) => !quotes.double,
        (_, Token::Mark('"')) => !quotes.double,
        (Token::Mark('\''), _) => !quotes.single,
        (_, Token::Mark('\'')) => !quotes.single,
        _ => true,
    }
}

#[cfg(test)]
mod source_span_tests {
    use super::*;

    #[test]
    fn spanned_tokens_share_scanner_and_use_original_utf8_byte_ranges() {
        let grammar = &crate::test_support::engine().grammar;
        let name = Names::of("Éowyn");
        let text = "Whenever Éowyn’s power becomes 1,000, draw a card.";
        // Use Oracle's actual scanner apostrophe and case contracts.
        let text = text.replace('’', "'");
        let base = tokenize(&text, &name, &grammar.vocabulary).unwrap();
        let (tokens, spans) =
            tokenize_spanned(&text, &name, &grammar.vocabulary, &[], None).unwrap();
        assert_eq!(tokens, base);
        assert_eq!(tokens.len(), spans.len());
        let pairs: Vec<_> = tokens
            .iter()
            .zip(&spans)
            .map(|(token, span)| (token, &text[span.clone()]))
            .collect();
        assert!(pairs.contains(&(&Token::SelfName(0), "Éowyn")));
        assert!(pairs.contains(&(&Token::Grouped(1000), "1,000")));
        assert!(spans.windows(2).all(|pair| pair[0].end <= pair[1].start));
    }
}
