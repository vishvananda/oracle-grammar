//! Sibling productions that say one meaning in another inflection.
//!
//! `/* @also exile_you: "exiles"="exile", "their"="your", player_third=you_subject */` before a
//! production declares `exile_you` as well: the same body and meaning with those words and
//! rules replaced. Each form is a production of its own, so no production offers two
//! inflections of a word, and the meaning is written once for all of them.
//!
//! `@third=@they` replaces that part in the name of every rule the body takes, so a
//! category's form offers the matching form of each member: `draw_third` gives `draw_they`.
//! A member without the part must be changed by name, and a form that is not declared does
//! not load. A category therefore cannot offer a verb in one person and forget another.
use super::{HashMap, HashSet, Notes, Production};
use tabnas_ebnf::{Element, Kind};

const MAX_FORMS: usize = 16;
const MAX_CHANGES: usize = 16;
const MAX_DECLARATION_BYTES: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Form {
    name: String,
    words: HashMap<String, String>,
    rules: HashMap<String, String>,
    /// One part of every rule's name, such as `third`, and what replaces it.
    part: Option<(String, String)>,
}

fn is_name(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The word between double quotes, which no form may leave empty.
fn quoted(text: &str) -> Option<&str> {
    let word = text.strip_prefix('"')?.strip_suffix('"')?;
    (!word.is_empty() && !word.contains(['"', '\\'])).then_some(word)
}

/// The part of a rule's name after `@`.
fn part(text: &str) -> Option<&str> {
    let part = text.strip_prefix('@')?;
    (!part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric())).then_some(part)
}

/// Split at commas outside quotes, so a form can replace a comma.
fn changes(text: &str) -> Vec<&str> {
    let mut quoted = false;
    text.split(|c| {
        quoted ^= c == '"';
        c == ',' && !quoted
    })
    .map(str::trim)
    .collect()
}

impl Form {
    pub(super) fn parse(text: &str) -> Result<Self, String> {
        if text.len() > MAX_DECLARATION_BYTES {
            return Err("@also declaration too long".into());
        }
        let (name, rest) = text.split_once(':').ok_or("@also needs NAME: changes")?;
        let name = name.trim();
        if !is_name(name) {
            return Err(format!("@also cannot declare a rule named {name:?}"));
        }
        let mut form = Self {
            name: name.to_string(),
            words: HashMap::default(),
            rules: HashMap::default(),
            part: None,
        };
        let changes = changes(rest);
        if changes.len() > MAX_CHANGES {
            return Err(format!("{name}: more than {MAX_CHANGES} changes"));
        }
        for change in changes {
            let (from, to) = change
                .split_once('=')
                .map(|(from, to)| (from.trim(), to.trim()))
                .ok_or_else(|| format!("{name}: expected FROM=TO, found {change:?}"))?;
            if let (Some(from), Some(to)) = (part(from), part(to)) {
                if from == to || form.part.is_some() {
                    return Err(format!("{name}: one part of a name may change, once"));
                }
                form.part = Some((from.to_string(), to.to_string()));
                continue;
            }
            let (map, from, to) = match (quoted(from), quoted(to)) {
                (Some(from), Some(to)) => (&mut form.words, from, to),
                (None, None) if is_name(from) && is_name(to) => (&mut form.rules, from, to),
                _ => return Err(format!("{name}: {change} mixes a word and a rule")),
            };
            if from == to || map.insert(from.to_string(), to.to_string()).is_some() {
                return Err(format!(
                    "{name}: {from} must change once, to something else"
                ));
            }
        }
        Ok(form)
    }

    /// The production and its meaning in this form.
    fn apply(&self, base: &Production, notes: &Notes) -> Result<(Production, Notes), String> {
        let mut form = self.clone();
        for element in base.alts.iter().flatten() {
            form.agree(element, &base.name)?;
        }
        form.rewrite(base, notes)
    }

    /// Name the change of every rule in the body that the changed part stands for.
    fn agree(&mut self, element: &Element, base: &str) -> Result<(), String> {
        let Some((from, to)) = &self.part else {
            return Ok(());
        };
        match &element.kind {
            Kind::Ref { name, .. } if !self.rules.contains_key(name.as_str()) => {
                let mut parts: Vec<&str> = name.split('_').collect();
                let at = parts.iter().position(|part| part == from).ok_or_else(|| {
                    format!("{}: {base} takes {name}, which has no {from}", self.name)
                })?;
                parts[at] = to;
                let changed = parts.join("_");
                self.rules.insert(name.clone(), changed);
            }
            Kind::Group { alts, .. } => {
                for element in alts.iter().flatten() {
                    self.agree(element, base)?;
                }
            }
            Kind::Opt { inner } => self.agree(inner, base)?,
            _ => {}
        }
        Ok(())
    }

    fn rewrite(&self, base: &Production, notes: &Notes) -> Result<(Production, Notes), String> {
        let mut used = HashSet::default();
        let mut present = HashSet::default();
        let mut alts = base.alts.clone();
        for element in alts.iter_mut().flatten() {
            self.change(element, &mut used, &mut present);
        }
        let changes = self.words.keys().chain(self.rules.keys());
        if let Some(unused) = changes.into_iter().find(|from| !used.contains(*from)) {
            return Err(format!(
                "{}: {} does not say {unused}",
                self.name, base.name
            ));
        }
        // A rule already named in the body would give two captures one name.
        if let Some(taken) = self.rules.values().find(|to| present.contains(*to)) {
            return Err(format!(
                "{}: {} already takes {taken}",
                self.name, base.name
            ));
        }
        let production = Production {
            name: self.name.clone(),
            alts,
            ..Production::default()
        };
        let notes = Notes {
            sem: notes.sem.as_deref().map(|sem| self.captures(sem)),
            prefer: notes.prefer.clone(),
            forms: Vec::new(),
        };
        Ok((production, notes))
    }

    fn change(
        &self,
        element: &mut Element,
        used: &mut HashSet<String>,
        present: &mut HashSet<String>,
    ) {
        match &mut element.kind {
            Kind::Term { literal, .. } => {
                if let Some(to) = self.words.get(literal.as_str()) {
                    used.insert(std::mem::replace(literal, to.clone()));
                }
            }
            Kind::Ref { name, .. } => match self.rules.get(name.as_str()) {
                Some(to) => {
                    used.insert(std::mem::replace(name, to.clone()));
                }
                None => {
                    present.insert(name.clone());
                }
            },
            Kind::Group { alts, .. } => {
                for element in alts.iter_mut().flatten() {
                    self.change(element, used, present);
                }
            }
            Kind::Opt { inner } => self.change(inner, used, present),
            _ => {}
        }
    }

    /// The meaning with each changed rule's captures renamed, `$rule` and `$rule_2` alike.
    fn captures(&self, sem: &str) -> String {
        let mut out = String::with_capacity(sem.len());
        let mut rest = sem;
        while let Some(at) = rest.find('$') {
            let (before, after) = rest.split_at(at + 1);
            out.push_str(before);
            let end = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(after.len());
            let (capture, tail) = after.split_at(end);
            let numbered = capture
                .rsplit_once('_')
                .filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
            match (self.rules.get(capture), numbered) {
                (Some(to), _) => out.push_str(to),
                (None, Some((name, n))) if self.rules.contains_key(name) => {
                    out.push_str(&format!("{}_{n}", self.rules[name]));
                }
                _ => out.push_str(capture),
            }
            rest = tail;
        }
        out + rest
    }
}

/// Add each declared form after the production that declares it.
pub(super) fn add(
    productions: &mut Vec<Production>,
    notes: &mut HashMap<String, Notes>,
) -> Result<(), String> {
    if notes.values().all(|note| note.forms.is_empty()) {
        return Ok(());
    }
    let mut names: HashSet<String> = productions.iter().map(|p| p.name.clone()).collect();
    let mut all = Vec::with_capacity(productions.len());
    for production in productions.drain(..) {
        let note = notes.get(&production.name).cloned().unwrap_or_default();
        if note.forms.len() > MAX_FORMS {
            return Err(format!("{}: more than {MAX_FORMS} forms", production.name));
        }
        let mut formed = Vec::with_capacity(note.forms.len());
        for form in &note.forms {
            let (production, note) = form.apply(&production, &note)?;
            if !names.insert(production.name.clone()) {
                return Err(format!("{} is declared twice", production.name));
            }
            notes.insert(production.name.clone(), note);
            formed.push(production);
        }
        all.push(production);
        all.extend(formed);
    }
    *productions = all;
    Ok(())
}
