//! Trace each source occurrence through the parse arena before checking its
//! address against the final, context-bound typed reading.
use super::address::{
    bound_path, bound_prefix, in_face_holder, same_constructor, spell_move, target_move,
};
use super::agreement::repeat_bindings;
use super::path::{self, WireRef, WireStep};
use super::presentation;
use super::vocabulary::Vocabulary;
use super::{DisplayError, DisplayNode, DisplayNodeKind, DisplayRole, DisplaySpan, FaceTemplate};
use crate::grammar::{Class, Grammar, Rule, Sym};
use crate::model::{ir_schema::Ty, value::Value};
use crate::parse::{Parser, arena::ValueId, source_trace::TraceId};
use crate::pattern::Pattern;
use crate::tokens::{Span, Token};
use rustc_hash::FxHashMap;
use std::{ops::Range, rc::Rc};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Role {
    Node(DisplayNodeKind),
    Text(DisplayRole),
    Decoration(DisplayRole),
    Unresolved(u32, DisplayRole),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Mark {
    tokens: Range<usize>,
    wire: Vec<WireStep>,
    role: Role,
}

#[derive(Default)]
struct Pending {
    marks: Vec<Mark>,
    placed: bool,
}

pub(crate) struct Gap {
    bytes: Range<usize>,
    role: DisplayRole,
    detail: String,
}

pub(crate) struct Project<'a, 'g> {
    grammar: &'g Grammar,
    vocabulary: &'a Vocabulary,
    parser: &'a Parser<'g, true>,
    tokens: &'g [Token],
    work: usize,
    memo: FxHashMap<TraceId, Rc<Vec<Mark>>>,
}

impl<'a, 'g> Project<'a, 'g> {
    pub(crate) fn new(
        grammar: &'g Grammar,
        vocabulary: &'a Vocabulary,
        parser: &'a Parser<'g, true>,
        tokens: &'g [Token],
    ) -> Self {
        Self {
            grammar,
            vocabulary,
            parser,
            tokens,
            work: 500_000,
            memo: FxHashMap::default(),
        }
    }

    pub(crate) fn face(
        &mut self,
        root: TraceId,
        text: &str,
        spans: &[Span],
        raw: &Value,
        abilities: &Value,
        gaps: &mut Vec<Gap>,
    ) -> Result<FaceTemplate, DisplayError> {
        let projected = self.project(root)?;
        let ty = Ty::Vec(Box::new(Ty::Named("Ability".into())));
        let mut targets = FxHashMap::default();
        path::walk(&ty, abilities, |name, value, path, wire| {
            if matches!(name, "Ability" | "Mode" | "String")
                || Vocabulary::display_operand(name, value)
            {
                targets.insert(wire.to_vec(), (name.to_owned(), value, path.clone()));
            }
        });
        let mut out = FaceTemplate {
            format_version: super::FORMAT_VERSION,
            schema_version: crate::model::ir::SCHEMA_VERSION,
            grammar: self.grammar.fingerprint.clone(),
            text: text.to_owned(),
            tokens: spans
                .iter()
                .filter(|span| !span.is_empty())
                .cloned()
                .collect(),
            nodes: Vec::new(),
            spans: Vec::new(),
        };
        for mark in projected
            .iter()
            .filter(|mark| matches!(mark.role, Role::Node(_)))
        {
            let Role::Node(kind) = mark.role else {
                continue;
            };
            let Some(bytes) = byte_span(spans, mark.tokens.clone()) else {
                continue;
            };
            let Some((raw_value, bound_wire)) = ability_wire(raw, abilities, &mark.wire) else {
                continue;
            };
            let Some((name, value, target)) = targets.get(&bound_wire) else {
                continue;
            };
            let valid = matches!(
                (kind, name.as_str()),
                (DisplayNodeKind::Ability, "Ability") | (DisplayNodeKind::Mode, "Mode")
            );
            if valid && same_constructor(raw_value, value) {
                out.nodes.push(DisplayNode {
                    path: target.clone(),
                    kind,
                    bytes,
                });
            }
        }
        for mark in projected.iter() {
            let Some(bytes) = byte_span(spans, mark.tokens.clone()) else {
                continue;
            };
            let (operands, role, article) = match &mark.role {
                Role::Node(_) | Role::Unresolved(..) => continue,
                Role::Decoration(role) => (Vec::new(), role.clone(), None),
                Role::Text(role) => {
                    if !matches!(mark.wire.first(), Some(WireStep::Field(field)) if field == "abilities")
                    {
                        continue;
                    }
                    let mut destinations = smallvec::SmallVec::<[_; 2]>::new();
                    if let Some((target, value)) =
                        operand_target(raw, abilities, &targets, &out.nodes, &bytes, mark)
                    {
                        destinations.push((target, value));
                    } else {
                        let wires = super::branches::operands(raw, abilities, &mark.wire[1..]);
                        destinations.extend(wires.into_iter().filter_map(|(original, wire)| {
                            let (ty, value, target) = targets.get(&wire)?;
                            (Vocabulary::matches_role(ty, value, role)
                                && (original == *value || role == &DisplayRole::SourceName))
                                .then_some((target, *value))
                        }));
                    }
                    match destinations.first() {
                        Some((_, value)) => {
                            let role = if role == &DisplayRole::SourceName
                                && value["kind"] == "GrantingObject"
                            {
                                DisplayRole::GrantingName
                            } else {
                                role.clone()
                            };
                            (
                                destinations
                                    .iter()
                                    .map(|(target, _)| (*target).clone())
                                    .collect(),
                                role,
                                self.article(&mark.tokens, spans),
                            )
                        }
                        // Proper names remain protected even if the binder
                        // does not retain the same literal String operand.
                        None if role == &DisplayRole::ProtectedName => {
                            (Vec::new(), role.clone(), None)
                        }
                        // Some event/result proofs elide an otherwise
                        // explicit top-level reference to the holder.
                        None if role == &DisplayRole::SourceName
                            && in_face_holder(raw, &mark.wire[1..]) =>
                        {
                            (Vec::new(), role.clone(), None)
                        }
                        None => {
                            gaps.push(Gap {
                                detail: format!(
                                    "unproved source operand at bytes {bytes:?}, path {:?}",
                                    mark.wire
                                ),
                                bytes,
                                role: role.clone(),
                            });
                            continue;
                        }
                    }
                }
            };
            out.spans.push(DisplaySpan {
                bytes,
                operands,
                enclosing_operands: Vec::new(),
                article,
                role,
            });
        }
        finish(&mut out);
        for mark in projected.iter() {
            let Role::Unresolved(rule, role) = &mark.role else {
                continue;
            };
            let Some(bytes) = byte_span(spans, mark.tokens.clone()) else {
                continue;
            };
            let rule = &self.grammar.rules[*rule as usize].name;
            gaps.push(Gap {
                detail: format!("{rule} lost a typed source operand at bytes {bytes:?}"),
                bytes,
                role: role.clone(),
            });
        }
        Ok(out)
    }

    fn article(&self, tokens: &Range<usize>, spans: &[Span]) -> Option<Span> {
        (0..tokens.start)
            .rev()
            .find(|&index| !spans[index].is_empty())
            .and_then(|i| {
                matches!(&self.tokens[i], Token::Word(word) if word == "a" || word == "an")
                    .then(|| spans[i].clone())
            })
    }

    fn project(&mut self, id: TraceId) -> Result<Rc<Vec<Mark>>, DisplayError> {
        if let Some(cached) = self.memo.get(&id) {
            return Ok(Rc::clone(cached));
        }
        let forest = self.parser.source_forest();
        let mut alternatives = forest.choices(id);
        let source = forest.node(id);
        let rule = &self.grammar.rules[source.rule as usize];
        if rule.sem.is_none()
            && rule.name != "subtype_plural"
            && !presentation::decorative_rule(&rule.name)
            && alternatives.nth(1).is_none()
            && let Some(child) = forest.children(id).next()
        {
            // A grammar alias changes neither the semantic addresses nor the
            // source range. Share the projection just as the plain parser
            // shares its readings, instead of rematerializing the subtree.
            charge(&mut self.work)?;
            let marks = self.project(child.matched)?;
            self.memo.insert(id, Rc::clone(&marks));
            return Ok(marks);
        }
        let mut alternatives = forest.choices(id);
        let mut same: Option<Vec<Mark>> = None;
        for choice in &mut alternatives {
            charge(&mut self.work)?;
            let mut marks = self.alternative(choice)?;
            normalize(&mut marks);
            if let Some(ref mut prior) = same {
                merge_alternatives(prior, marks)?;
            } else {
                same = Some(marks);
            }
        }
        let out = Rc::new(same.unwrap_or_default());
        self.memo.insert(id, Rc::clone(&out));
        Ok(out)
    }

    fn alternative(&mut self, id: TraceId) -> Result<Vec<Mark>, DisplayError> {
        let forest = self.parser.source_forest();
        let source = forest.node(id);
        let rule = &self.grammar.rules[source.rule as usize];
        let mut pending = FxHashMap::<ValueId, Pending>::default();
        let mut marks = Vec::new();
        let alternative = &rule.alternatives[source.alternative as usize];
        let held = |name: &str| {
            forest.children(id).find_map(|child| {
                (alternative.holes[child.symbol].as_deref() == Some(name)).then_some(child.matched)
            })
        };
        let mut repeated = smallvec::SmallVec::<[(TraceId, TraceId); 2]>::new();
        if let Some(pattern) = &rule.sem {
            repeat_bindings(pattern, &mut |first, second| {
                if let Some((first, second)) = held(first).zip(held(second))
                    && first != second
                {
                    repeated.push((second, first));
                }
            });
        }
        for child in forest.children(id) {
            let mut sources: smallvec::SmallVec<[_; 3]> = smallvec::smallvec![child.matched];
            let mut next = 0;
            while let Some(&source) = sources.get(next) {
                next += 1;
                for &(second, first) in &repeated {
                    if source == second && !sources.contains(&first) {
                        charge(&mut self.work)?;
                        sources.push(first);
                    }
                }
            }
            for mark in self.project(child.matched)?.iter() {
                let mut mark = mark.clone();
                if matches!(mark.role, Role::Decoration(_) | Role::Unresolved(..)) {
                    marks.push(mark);
                } else {
                    let path = std::mem::take(&mut mark.wire);
                    for &trace in &sources {
                        if let Some(handle) = self.parser.source_handle(trace, &path) {
                            pending.entry(handle).or_default().marks.push(mark.clone());
                        }
                    }
                }
            }
        }
        if !pending.is_empty() {
            self.place(source.value, &mut pending, &mut Vec::new(), &mut marks)?;
            for mark in pending
                .into_values()
                .filter(|pending| !pending.placed)
                .flat_map(|pending| pending.marks)
            {
                if let Role::Text(
                    role @ (DisplayRole::Color { .. }
                    | DisplayRole::BasicLandType { .. }
                    | DisplayRole::CreatureType { .. }),
                ) = mark.role
                {
                    marks.push(Mark {
                        tokens: mark.tokens,
                        wire: Vec::new(),
                        role: Role::Unresolved(source.rule, role),
                    });
                }
            }
        }
        self.local_marks(id, display_type(rule), &mut marks);
        if rule.name == "subtype_plural" {
            for mark in &mut marks {
                if let Role::Text(role) = &mut mark.role {
                    Vocabulary::in_plural_context(role);
                }
            }
        }
        Ok(marks)
    }

    fn place(
        &mut self,
        value: ValueId,
        pending: &mut FxHashMap<ValueId, Pending>,
        wire: &mut Vec<WireRef<'a>>,
        out: &mut Vec<Mark>,
    ) -> Result<(), DisplayError> {
        charge(&mut self.work)?;
        if let Some(pending) = pending.get_mut(&value) {
            pending.placed = true;
            for mark in &pending.marks {
                charge(&mut self.work)?;
                out.push(Mark {
                    wire: wire.iter().copied().map(WireStep::from).collect(),
                    ..mark.clone()
                });
            }
        }
        self.parser.source_children(value, |step, child| {
            wire.push(step);
            let result = self.place(child, pending, wire, out);
            wire.pop();
            result
        })
    }

    fn local_marks(&self, id: TraceId, ty: Option<&Ty>, out: &mut Vec<Mark>) {
        let source = self.parser.source_forest().node(id);
        let rule = &self.grammar.rules[source.rule as usize];
        let syms = &rule.alternatives[source.alternative as usize].syms;
        let mut direct = self.direct_tokens(id, syms, source.tokens.start, |_| true);
        presentation::decorations(
            rule,
            self.tokens,
            &source.tokens,
            &direct,
            |tokens, role| {
                out.push(Mark {
                    wire: Vec::new(),
                    tokens,
                    role: Role::Decoration(role),
                });
            },
        );
        if rule.sem.is_none() {
            return;
        }
        let Some(ty) = ty else { return };
        direct.retain(|index| {
            !out.iter().any(|mark| {
                matches!(
                    mark.role,
                    Role::Decoration(
                        DisplayRole::Reminder | DisplayRole::Label | DisplayRole::ProtectedName
                    )
                ) && mark.tokens.contains(index)
            })
        });
        let quote = quote_extent(self.tokens, &direct);
        let named = source.tokens.clone().any(|index| match self.tokens[index] {
            Token::SelfName(_) => !out.iter().any(|mark| {
                mark.tokens.contains(&index) && mark.role == Role::Text(DisplayRole::SourceName)
            }),
            _ => false,
        });
        let direct_name = named
            .then(|| {
                self.direct_tokens(id, syms, source.tokens.start, |sym| {
                    matches!(sym, Sym::Class(Class::SelfName))
                })
            })
            .and_then(|indices| match indices.as_slice() {
                [index] => Some(*index),
                _ => None,
            });
        if !display_node_type(ty)
            && quote.is_none()
            && !named
            && !presentation::proper_name(&rule.name)
            && !direct.iter().any(|&index| {
                matches!(&self.tokens[index], Token::Word(word)
                if self.vocabulary.could_spell(word))
            })
        {
            return;
        }
        let value = self.parser.source_value(id);
        let mut quote_nodes = smallvec::SmallVec::<[Vec<WireStep>; 2]>::new();
        let mut direct_sources = smallvec::SmallVec::<[Vec<WireStep>; 1]>::new();
        path::walk(ty, &value, |name, value, path, wire| {
            if name == "ObjectRef" && value["kind"] == "Source" && direct_name.is_some() {
                direct_sources.push(wire.to_vec());
            }
            if name == "ObjectRef"
                && value["$sym"] == "named_source"
                && !out.iter().any(|mark| {
                    mark.wire == wire && mark.role == Role::Text(DisplayRole::SourceName)
                })
                && let Some(index) = lexical_name(self.tokens, &source.tokens, value)
            {
                out.retain(|mark| {
                    !(mark.tokens == (index..index + 1)
                        && mark.role == Role::Decoration(DisplayRole::ProtectedName))
                });
                out.push(Mark {
                    tokens: index..index + 1,
                    wire: wire.to_vec(),
                    role: Role::Text(DisplayRole::SourceName),
                });
            }
            if name == "String"
                && presentation::proper_name(&rule.name)
                && (path.0.is_empty()
                    || matches!(path.0.as_slice(),
                        [super::PathStep::Variant(tag), super::PathStep::Index(0)] if tag == "Named"))
            {
                out.push(Mark {
                    tokens: source.tokens.clone(),
                    wire: wire.to_vec(),
                    role: Role::Text(DisplayRole::ProtectedName),
                });
            }
            if !out
                .iter()
                .any(|mark| mark.wire == wire && matches!(mark.role, Role::Node(_)))
            {
                let kind = match name {
                    "Ability" => Some(DisplayNodeKind::Ability),
                    "Mode" => Some(DisplayNodeKind::Mode),
                    _ => None,
                };
                if let Some(kind) = kind {
                    if let Some(mut tokens) = node_extent(kind, path, &source.tokens) {
                        if let Some(quoted) = &quote
                            && tokens.start.checked_add(1) == Some(quoted.start)
                            && quoted.end.checked_add(1) == Some(tokens.end)
                        {
                            tokens = quoted.clone();
                        }
                        out.push(Mark {
                            tokens,
                            wire: wire.to_vec(),
                            role: Role::Node(kind),
                        });
                    } else if quote.is_some()
                        && kind == DisplayNodeKind::Ability
                        && written_nested_ability(path)
                    {
                        quote_nodes.push(wire.to_vec());
                    }
                }
            }
            if out.iter().any(|mark| {
                mark.wire == wire
                    && matches!(
                        &mark.role,
                        Role::Text(
                            DisplayRole::Color { .. }
                                | DisplayRole::BasicLandType { .. }
                                | DisplayRole::CreatureType { .. }
                        )
                    )
            }) {
                return;
            }
            for (tokens, role) in
                self.vocabulary
                    .marks(name, value, (&rule.name, &direct, self.tokens))
            {
                out.push(Mark {
                    tokens,
                    wire: wire.to_vec(),
                    role: Role::Text(role),
                });
            }
        });
        if let (Some(tokens), [wire]) = (quote, quote_nodes.as_slice()) {
            out.push(Mark {
                tokens,
                wire: wire.clone(),
                role: Role::Node(DisplayNodeKind::Ability),
            });
        }
        if let (Some(index), [wire]) = (direct_name, direct_sources.as_slice())
            && !out.iter().any(|mark| {
                mark.tokens.contains(&index) && mark.role == Role::Text(DisplayRole::SourceName)
            })
        {
            let tokens = index..index + 1;
            out.retain(|mark| {
                mark.tokens != tokens || mark.role != Role::Decoration(DisplayRole::ProtectedName)
            });
            out.push(Mark {
                tokens,
                wire: wire.clone(),
                role: Role::Text(DisplayRole::SourceName),
            });
        }
    }

    fn direct_tokens(
        &self,
        id: TraceId,
        syms: &[Sym],
        mut offset: usize,
        selected: impl Fn(&Sym) -> bool + Copy,
    ) -> Vec<usize> {
        let forest = self.parser.source_forest();
        let mut children: Vec<_> = forest.children(id).collect();
        let mut tokens = Vec::new();
        let parent = &self.grammar.rules[forest.node(id).rule as usize].name;
        let parent = parent.split('#').next().unwrap_or(parent);
        for (symbol, sym) in syms.iter().enumerate() {
            if matches!(sym, Sym::Rule(_)) {
                if let Some(child) = children.pop().filter(|child| child.symbol == symbol) {
                    let source = forest.node(child.matched);
                    let rule = &self.grammar.rules[source.rule as usize];
                    // Lowered EBNF groups keep their parent's lexical
                    // terminals, even when a group hides a literal word.
                    if rule.ty.is_none()
                        && rule
                            .name
                            .split_once('#')
                            .is_some_and(|(base, _)| base == parent)
                        || parent == "activated_white_x_two_modes" && rule.name == "white_x_mode"
                    {
                        // These mode suffixes spell the shared activation
                        // restriction that belongs to the enclosing ability.
                        let alternative = &rule.alternatives[source.alternative as usize];
                        tokens.extend(self.direct_tokens(
                            child.matched,
                            &alternative.syms,
                            offset,
                            selected,
                        ));
                    }
                    offset = source.tokens.end;
                }
            } else {
                if selected(sym) {
                    tokens.push(offset);
                }
                offset += 1;
            }
        }
        tokens
    }
}

fn display_type(rule: &Rule) -> Option<&Ty> {
    let ty = rule.ty.as_ref()?;
    if matches!(ty, Ty::Opaque)
        && let Some(Pattern::Symbol(symbol, args)) = &rule.sem
        && symbol == "scope"
        && let [Pattern::Object(fields)] = args.as_slice()
        && ["announcement", "body", "weight"]
            .iter()
            .all(|name| fields.iter().any(|(field, _)| field == name))
    {
        // Older declarations put the Mode type inside @scope. The mode
        // shape is untagged, and its destination still has to be a typed Mode.
        static MODE: std::sync::LazyLock<Ty> =
            std::sync::LazyLock::new(|| Ty::Named("Mode".into()));
        return Some(&MODE);
    }
    Some(ty)
}

fn display_node_type(ty: &Ty) -> bool {
    match ty {
        Ty::Named(name) => name == "Ability" || name == "Mode",
        Ty::Vec(inner) | Ty::Option(inner) => display_node_type(inner),
        Ty::Tuple(_) | Ty::Opaque => false,
    }
}

fn quote_extent(tokens: &[Token], direct: &[usize]) -> Option<Range<usize>> {
    let mut quotes = direct.iter().filter_map(|&index| match tokens[index] {
        Token::Mark(mark @ ('"' | '\'')) => Some((index, mark)),
        _ => None,
    });
    let (open, opening) = quotes.next()?;
    let (close, closing) = quotes.next()?;
    (opening == closing && open + 1 < close && quotes.next().is_none()).then_some(open + 1..close)
}

fn written_nested_ability(path: &super::AstPath) -> bool {
    use super::PathStep::{Field, Index, Variant};
    matches!(path.0.as_slice(), [.., Variant(tag), Index(0)] if tag == "GrantAbility")
        || matches!(path.0.as_slice(), [.., Field(field), Index(_)] if field == "abilities")
}

fn lexical_name(tokens: &[Token], extent: &Range<usize>, value: &Value) -> Option<usize> {
    if let Some(index) = value["at"]
        .as_u64()
        .and_then(|index| usize::try_from(index).ok())
        && extent.contains(&index)
        && matches!(tokens[index], Token::SelfName(_))
    {
        return Some(index);
    }
    let mut names = extent
        .clone()
        .filter(|&index| matches!(tokens[index], Token::SelfName(_)));
    let first = names.next()?;
    names.next().is_none().then_some(first)
}

fn node_extent(
    kind: DisplayNodeKind,
    path: &super::AstPath,
    source: &Range<usize>,
) -> Option<Range<usize>> {
    use super::PathStep;
    match path.0.as_slice() {
        // These are the grammar rule's own result or line of results. A
        // recursively contained node needs its own production: a predefined
        // token or an implicit choice doesn't spell all its inherited AST.
        [] | [PathStep::Index(_)] => Some(source.clone()),
        [PathStep::Variant(variant), PathStep::Field(field)]
            if kind == DisplayNodeKind::Ability
                && variant == "WithPresentation"
                && field == "ability" =>
        {
            Some(source.clone())
        }
        _ => None,
    }
}

type Targets<'a> = FxHashMap<Vec<WireStep>, (String, &'a Value, super::AstPath)>;

fn ability_wire<'a>(
    raw: &'a Value,
    bound: &Value,
    wire: &[WireStep],
) -> Option<(&'a Value, Vec<WireStep>)> {
    match wire {
        [WireStep::Field(field), rest @ ..] if field == "abilities" => bound_path(raw, bound, rest),
        _ => None,
    }
}

fn operand_target<'a>(
    raw: &Value,
    abilities: &Value,
    targets: &'a Targets<'a>,
    nodes: &[DisplayNode],
    bytes: &Range<usize>,
    mark: &Mark,
) -> Option<(&'a super::AstPath, &'a Value)> {
    let Role::Text(role) = &mark.role else {
        return None;
    };
    let [WireStep::Field(first), wire @ ..] = mark.wire.as_slice() else {
        return None;
    };
    if first != "abilities" {
        return None;
    }
    let (prefix, original) = bound_prefix(raw, abilities, wire);
    if let Some(original) = original
        && let Some((ty, value, path)) = targets.get(&prefix)
        && Vocabulary::matches_role(ty, value, role)
        && (original == *value || role == &DisplayRole::SourceName)
    {
        return Some((path, value));
    }
    if let Some((original, moved)) =
        target_move(raw, abilities, wire).or_else(|| spell_move(raw, abilities, wire))
        && let Some((ty, value, path)) = targets.get(&moved)
        && Vocabulary::matches_role(ty, value, role)
        && (original == *value || role == &DisplayRole::SourceName)
    {
        return Some((path, value));
    }
    if original.is_none() && !prefix.is_empty() {
        let mut local = targets.iter().filter(|(wire, (ty, value, _))| {
            wire.starts_with(&prefix) && Vocabulary::matches_role(ty, value, role)
        });
        if let Some((_, (_, value, path))) = local.next() {
            return local.next().is_none().then_some((path, value));
        }
    }
    // When a target's filter moves from the phrase into its announcement,
    // constrain the match to the innermost source node containing its words.
    // A second equal operand in that scope makes the move unproved.
    let owner = nodes
        .iter()
        .filter(|node| node.bytes.start <= bytes.start && node.bytes.end >= bytes.end)
        .max_by_key(|node| node.path.0.len())?;
    let mut candidates = targets.values().filter(|(ty, value, path)| {
        path.0.starts_with(&owner.path.0) && Vocabulary::matches_role(ty, value, role)
    });
    let (_, value, path) = candidates.next()?;
    candidates.next().is_none().then_some((path, value))
}

fn merge_alternatives(prior: &mut Vec<Mark>, other: Vec<Mark>) -> Result<(), DisplayError> {
    if *prior == other {
        return Ok(());
    }
    // A closed literal alias may omit evidence supplied by a compositional
    // alternative. Absence of an annotation is not another attachment. When
    // both identify an operand, compare the complete set of paths it spells.
    let operands = |marks: &[Mark]| {
        let mut out = FxHashMap::<_, Vec<_>>::default();
        for mark in marks {
            if let Role::Text(
                role @ (DisplayRole::Color { .. }
                | DisplayRole::BasicLandType { .. }
                | DisplayRole::CreatureType { .. }),
            ) = &mark.role
            {
                out.entry((mark.tokens.start, mark.tokens.end))
                    .or_default()
                    .push((mark.wire.clone(), role.clone()));
            }
        }
        out
    };
    let left = operands(prior);
    let right = operands(&other);
    for (span, marks) in &left {
        if let Some(other) = right.get(span)
            && !compatible(marks, other)
        {
            return Err(DisplayError::ConflictingAttribution(format!(
                "tokens {}..{}, {marks:?} and {other:?}",
                span.0, span.1,
            )));
        }
    }
    prior.extend(other);
    normalize(prior);
    Ok(())
}

fn compatible<P: PartialEq>(a: &[(P, DisplayRole)], b: &[(P, DisplayRole)]) -> bool {
    // A literal route may witness only a subset of the uses witnessed by a
    // compositional route. Disjoint or contradictory positive evidence is
    // not resolved by derivation order.
    let subset = |less: &[(P, DisplayRole)], more: &[(P, DisplayRole)]| {
        less.iter().all(|(path, role)| {
            more.iter()
                .any(|(other, proof)| path == other && Vocabulary::refines(proof, role))
        })
    };
    subset(a, b) || subset(b, a)
}

pub(crate) fn merge_faces(
    prior: &mut FaceTemplate,
    next: FaceTemplate,
) -> Result<(), DisplayError> {
    debug_assert_eq!(prior.text, next.text);
    if *prior == next {
        return Ok(());
    }
    let claims = |template: &FaceTemplate| {
        let mut claims = FxHashMap::<_, Vec<_>>::default();
        for span in &template.spans {
            if span.operands.is_empty() {
                continue;
            }
            claims
                .entry((span.bytes.start, span.bytes.end))
                .or_default()
                .extend(
                    span.operands
                        .iter()
                        .map(|path| (path.clone(), span.role.clone())),
                );
        }
        claims
    };
    let left = claims(prior);
    let right = claims(&next);
    for (span, marks) in &left {
        if let Some(other) = right.get(span)
            && !compatible(marks, other)
            && !names_agree(marks, other)
        {
            return Err(DisplayError::ConflictingAttribution(format!(
                "bytes {}..{}, {marks:?} and {other:?}",
                span.0, span.1,
            )));
        }
    }
    prior.spans.extend(next.spans);
    prior.nodes.extend(next.nodes);
    finish(prior);
    Ok(())
}

fn names_agree(
    left: &[(super::AstPath, DisplayRole)],
    right: &[(super::AstPath, DisplayRole)],
) -> bool {
    // One written holder name can supply several references to that same
    // named object after binding. Combine witnesses when the name's role agrees.
    let Some((_, role @ (DisplayRole::SourceName | DisplayRole::GrantingName))) = left.first()
    else {
        return false;
    };
    left.iter().chain(right).all(|(_, other)| role == other)
}

pub(crate) fn verify_gaps(
    template: &FaceTemplate,
    gaps: Vec<Gap>,
    selected: Option<&Range<usize>>,
) -> Result<(), DisplayError> {
    for gap in gaps {
        if selected
            .is_some_and(|range| gap.bytes.end <= range.start || gap.bytes.start >= range.end)
        {
            continue;
        }
        // A different equivalent derivation can prove the same occurrence.
        // Grammatically recognized names and presentation may contain these
        // words without making them operative display substitutions.
        let covered = template
            .spans
            .iter()
            .take_while(|span| span.bytes.start <= gap.bytes.start)
            .any(|span| {
                (span.bytes == gap.bytes
                    && (Vocabulary::refines(&span.role, &gap.role)
                        || span.role == DisplayRole::GrantingName
                            && gap.role == DisplayRole::SourceName)
                    && !span.operands.is_empty())
                    || (span.bytes.end >= gap.bytes.end
                        && matches!(
                            span.role,
                            DisplayRole::ProtectedName | DisplayRole::Reminder | DisplayRole::Label
                        ))
            });
        if !covered {
            return Err(DisplayError::UnsupportedAttribution(gap.detail));
        }
    }
    Ok(())
}

fn charge(work: &mut usize) -> Result<(), DisplayError> {
    *work = work
        .checked_sub(1)
        .ok_or_else(|| DisplayError::LimitExceeded("source projection work limit".into()))?;
    Ok(())
}

fn normalize(marks: &mut Vec<Mark>) {
    marks.sort_by(|a, b| {
        (&a.wire, a.tokens.start, a.tokens.end, &a.role).cmp(&(
            &b.wire,
            b.tokens.start,
            b.tokens.end,
            &b.role,
        ))
    });
    marks.dedup_by(|later, earlier| {
        earlier.wire == later.wire && earlier.tokens == later.tokens
            && (earlier.role == later.role || matches!((&earlier.role, &later.role),
                (Role::Text(stronger), Role::Text(weaker)) if Vocabulary::refines(stronger, weaker)))
    });
}

fn finish(out: &mut FaceTemplate) {
    out.nodes.sort_by(|a, b| {
        (&a.path, a.bytes.start, a.bytes.end).cmp(&(&b.path, b.bytes.start, b.bytes.end))
    });
    out.nodes.dedup();
    out.spans.sort_by(|a, b| {
        (a.bytes.start, a.bytes.end, &a.role).cmp(&(b.bytes.start, b.bytes.end, &b.role))
    });
    let mut merged: Vec<DisplaySpan> = Vec::new();
    for span in out.spans.drain(..) {
        if let Some(prior) = merged.last_mut().filter(|prior| {
            prior.bytes == span.bytes && Vocabulary::refines(&prior.role, &span.role)
        }) {
            prior.operands.extend(span.operands);
            prior.operands.sort_unstable();
            prior.operands.dedup();
        } else {
            merged.push(span);
        }
    }
    out.spans = merged;
}

fn byte_span(spans: &[Span], tokens: Range<usize>) -> Option<Range<usize>> {
    let mut visible = spans.get(tokens)?.iter().filter(|span| !span.is_empty());
    let first = visible.next()?;
    Some(first.start..visible.next_back().map_or(first.end, |span| span.end))
}
