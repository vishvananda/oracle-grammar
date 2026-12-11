//! Parse-local semantic values. Tuples and records hold handles to shared
//! children, so filling a structural pattern copies no child subtree.
use crate::model::value::Value;
use crate::pattern::{Item, Pattern, fill_extended_symbol};
use crate::semantic_values::{SemanticValues, structural_symbol};
use rustc_hash::{FxHashMap, FxHasher};
use smallvec::SmallVec;
use std::borrow::Cow;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

const MAX_NODES: usize = 1_048_576;
const MAX_EDGES: usize = 2_097_152;
const MAX_TEXT_BYTES: usize = 8 * 1024 * 1024;
const MAX_EXPANDED_BYTES: u32 = 32 * 1024 * 1024;
const MAX_VALUE_DEPTH: u16 = 512;
const NODE_BYTES: u32 = 32;
const SHARED: u32 = 1 << 31;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct ValueId(u32);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum OwnedPlace {
    Field(*const Value),
    Text(*const u8),
}

impl OwnedPlace {
    fn of(value: &Value) -> Option<Self> {
        match value {
            Value::Object(fields) => fields
                .values()
                .next()
                .map(|v| Self::Field(std::ptr::from_ref(v))),
            Value::String(text) if !text.is_empty() => Some(Self::Text(text.as_ptr())),
            _ => None,
        }
    }
}

type OwnedOrigins = FxHashMap<OwnedPlace, ValueId>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct TextId(u32);

#[derive(Clone, Copy, Debug)]
struct Span {
    start: u32,
    len: u32,
}

impl Span {
    fn new(start: usize, len: usize, prefix: u32) -> Self {
        Self {
            start: start as u32 | prefix,
            len: len as u32,
        }
    }

    fn get<T>(self, values: &[T]) -> &[T] {
        let start = (self.start & !SHARED) as usize;
        &values[start..start + self.len as usize]
    }
}

#[derive(Clone, Copy, Debug)]
enum Node {
    Null,
    Bool(bool),
    Signed(i64),
    Unsigned(u64),
    Float(f64),
    Text(TextId),
    List(Span),
    Record(Span),
}

#[derive(Clone, Copy, Debug)]
struct Weight {
    bytes: u32,
    depth: u16,
}

impl Weight {
    const LEAF: Self = Self {
        bytes: NODE_BYTES,
        depth: 1,
    };

    fn add(&mut self, nested: Self, field_bytes: u32) {
        self.bytes = self
            .bytes
            .saturating_add(nested.bytes)
            .saturating_add(field_bytes);
        self.depth = self.depth.max(nested.depth.saturating_add(1));
    }
}

pub(super) type Hole<'a> = (&'a str, ValueId);

#[derive(Debug)]
pub(crate) struct Arena {
    base: Option<Arc<Self>>,
    prefix: u32,
    nodes: Vec<Node>,
    hashes: Vec<u64>,
    weights: Vec<Weight>,
    children: Vec<ValueId>,
    fields: Vec<(TextId, ValueId)>,
    words: Vec<Arc<str>>,
    word_ids: FxHashMap<Arc<str>, TextId>,
    word_bytes: usize,
}

impl Default for Arena {
    fn default() -> Self {
        Self {
            base: None,
            prefix: 0,
            nodes: vec![Node::Null],
            hashes: vec![hash(0u8)],
            weights: vec![Weight::LEAF],
            children: Vec::new(),
            fields: Vec::new(),
            words: Vec::new(),
            word_ids: FxHashMap::default(),
            word_bytes: 0,
        }
    }
}

#[derive(Debug)]
pub(crate) enum FillError {
    Refused,
    Limit,
}

fn hash(value: impl Hash) -> u64 {
    let mut hasher = FxHasher::default();
    value.hash(&mut hasher);
    hasher.finish()
}

impl Arena {
    pub(crate) fn shared() -> Self {
        Self {
            prefix: SHARED,
            ..Self::default()
        }
    }

    pub(crate) fn using(base: Option<&Arc<Self>>) -> Self {
        Self {
            base: base.cloned(),
            ..Self::default()
        }
    }

    pub(super) fn shares_constants(&self, other: &Self) -> bool {
        match (&self.base, &other.base) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }

    fn storage(&self, id: u32) -> &Self {
        if id & SHARED != 0 {
            self.base.as_deref().unwrap_or(self)
        } else {
            self
        }
    }

    fn children(&self, span: Span) -> &[ValueId] {
        span.get(&self.storage(span.start).children)
    }

    fn fields(&self, span: Span) -> &[(TextId, ValueId)] {
        span.get(&self.storage(span.start).fields)
    }

    fn word(&self, id: TextId) -> &str {
        &self.storage(id.0).words[(id.0 & !SHARED) as usize]
    }

    fn word_id(&self, word: &str) -> Option<TextId> {
        self.word_ids
            .get(word)
            .copied()
            .or_else(|| self.base.as_ref()?.word_ids.get(word).copied())
    }

    fn digest(&self, id: ValueId) -> u64 {
        self.storage(id.0).hashes[(id.0 & !SHARED) as usize]
    }

    pub(super) fn nears_limit(&self) -> bool {
        self.nodes.len() >= MAX_NODES / 4
            || self.children.len() >= MAX_EDGES / 4
            || self.fields.len() >= MAX_EDGES / 4
            || self.word_bytes >= MAX_TEXT_BYTES / 4
    }

    fn weight(&self, id: ValueId) -> Weight {
        self.storage(id.0).weights[(id.0 & !SHARED) as usize]
    }

    pub(super) fn limit_materialization(
        &self,
        ids: impl Iterator<Item = ValueId>,
    ) -> Result<(), FillError> {
        ids.map(|id| self.weight(id).bytes)
            .try_fold(0u32, |total, bytes| {
                total
                    .checked_add(bytes)
                    .filter(|&sum| sum <= MAX_EXPANDED_BYTES)
                    .ok_or(FillError::Limit)
            })
            .map(|_| ())
    }

    fn push(&mut self, node: Node, hash: u64, weight: Weight) -> Result<ValueId, FillError> {
        if self.nodes.len() >= MAX_NODES
            || weight.bytes > MAX_EXPANDED_BYTES
            || weight.depth > MAX_VALUE_DEPTH
        {
            return Err(FillError::Limit);
        }
        let id = ValueId(self.nodes.len() as u32 | self.prefix);
        self.nodes.push(node);
        self.hashes.push(hash);
        self.weights.push(weight);
        Ok(id)
    }

    fn node(&self, id: ValueId) -> Node {
        self.storage(id.0).nodes[(id.0 & !SHARED) as usize]
    }

    fn intern(&mut self, word: &str) -> Result<TextId, FillError> {
        if let Some(id) = self.word_id(word) {
            return Ok(id);
        }
        if self.word_bytes.saturating_add(word.len().max(1)) > MAX_TEXT_BYTES
            || self.words.len() >= MAX_NODES
        {
            return Err(FillError::Limit);
        }
        let id = TextId(self.words.len() as u32 | self.prefix);
        let text: Arc<str> = Arc::from(word);
        self.word_bytes += word.len().max(1);
        self.word_ids.insert(Arc::clone(&text), id);
        self.words.push(text);
        Ok(id)
    }

    pub(super) fn text(&mut self, text: &str) -> Result<ValueId, FillError> {
        let id = self.intern(text)?;
        self.push(
            Node::Text(id),
            hash((1u8, id)),
            Weight {
                bytes: NODE_BYTES + text.len() as u32,
                ..Weight::LEAF
            },
        )
    }

    pub(super) fn signed(&mut self, number: i64) -> Result<ValueId, FillError> {
        self.push(Node::Signed(number), hash((2u8, number)), Weight::LEAF)
    }

    fn list(&mut self, items: &[ValueId]) -> Result<ValueId, FillError> {
        if self.children.len().saturating_add(items.len()) > MAX_EDGES {
            return Err(FillError::Limit);
        }
        let span = Span::new(self.children.len(), items.len(), self.prefix);
        let mut digest = FxHasher::default();
        let mut weight = Weight::LEAF;
        (3u8, items.len()).hash(&mut digest);
        for item in items {
            self.digest(*item).hash(&mut digest);
            weight.add(self.weight(*item), 0);
        }
        self.children.extend_from_slice(items);
        self.push(Node::List(span), digest.finish(), weight)
    }

    fn record(&mut self, fields: &[(TextId, ValueId)]) -> Result<ValueId, FillError> {
        if self.fields.len().saturating_add(fields.len()) > MAX_EDGES {
            return Err(FillError::Limit);
        }
        let span = Span::new(self.fields.len(), fields.len(), self.prefix);
        let mut weight = Weight::LEAF;
        let digest = fields.iter().fold(0u64, |digest, (key, child)| {
            weight.add(
                self.weight(*child),
                NODE_BYTES + self.word(*key).len() as u32,
            );
            digest.wrapping_add(hash((key, self.digest(*child))))
        });
        self.fields.extend_from_slice(fields);
        self.push(Node::Record(span), hash((4u8, digest)), weight)
    }

    pub(super) fn same(&self, a: ValueId, b: ValueId) -> bool {
        if a == b {
            return true;
        }
        if self.digest(a) != self.digest(b) {
            return false;
        }
        match (self.node(a), self.node(b)) {
            (Node::Null, Node::Null) => true,
            (Node::Bool(a), Node::Bool(b)) => a == b,
            (Node::Signed(a), Node::Signed(b)) => a == b,
            (Node::Unsigned(a), Node::Unsigned(b)) => a == b,
            (Node::Float(a), Node::Float(b)) => a == b,
            (Node::Text(a), Node::Text(b)) => a == b,
            (Node::List(a), Node::List(b)) => {
                a.len == b.len
                    && self
                        .children(a)
                        .iter()
                        .zip(self.children(b))
                        .all(|(&a, &b)| self.same(a, b))
            }
            (Node::Record(a), Node::Record(b)) => {
                a.len == b.len
                    && self.fields(a).iter().all(|&(key, child)| {
                        self.fields(b)
                            .iter()
                            .find(|&&(other, _)| key == other)
                            .is_some_and(|&(_, other)| self.same(child, other))
                    })
            }
            _ => false,
        }
    }

    pub(crate) fn import(&mut self, value: &Value) -> Result<ValueId, FillError> {
        self.import_owned::<false>(value, &OwnedOrigins::default())
    }

    fn import_owned<const TRACE: bool>(
        &mut self,
        value: &Value,
        origins: &OwnedOrigins,
    ) -> Result<ValueId, FillError> {
        if TRACE && let Some(id) = OwnedPlace::of(value).and_then(|place| origins.get(&place)) {
            return Ok(*id);
        }
        match value {
            Value::Null => Ok(ValueId::default()),
            Value::Bool(value) => self.push(Node::Bool(*value), hash((5u8, value)), Weight::LEAF),
            Value::Number(number) => {
                if let Some(signed) = number.as_i64() {
                    self.signed(signed)
                } else if let Some(unsigned) = number.as_u64() {
                    self.push(
                        Node::Unsigned(unsigned),
                        hash((6u8, unsigned)),
                        Weight::LEAF,
                    )
                } else if let Some(float) = number.as_f64() {
                    let normalized = if float == 0.0 { 0.0 } else { float };
                    self.push(
                        Node::Float(float),
                        hash((7u8, normalized.to_bits())),
                        Weight::LEAF,
                    )
                } else {
                    Err(FillError::Refused)
                }
            }
            Value::String(text) => self.text(text),
            Value::Array(items) => {
                let children = items
                    .iter()
                    .map(|item| self.import_owned::<TRACE>(item, origins))
                    .collect::<Result<SmallVec<[ValueId; 8]>, _>>()?;
                self.list(&children)
            }
            Value::Object(fields) => {
                let fields = fields
                    .iter()
                    .map(|(name, child)| {
                        Ok((
                            self.intern(name)?,
                            self.import_owned::<TRACE>(child, origins)?,
                        ))
                    })
                    .collect::<Result<SmallVec<[(TextId, ValueId); 8]>, _>>()?;
                self.record(&fields)
            }
        }
    }

    /// Copy one shared literal into occurrence-local handles. The resulting
    /// parse trace can distinguish equal spellings at different positions
    /// without roundtripping through owned values or reinterning field names.
    pub(super) fn literal_occurrence(&mut self, value: ValueId) -> Result<ValueId, FillError> {
        match self.node(value) {
            Node::List(span) => {
                let children = SmallVec::<[ValueId; 8]>::from_slice(self.children(span));
                let children = children
                    .into_iter()
                    .map(|child| self.literal_occurrence(child))
                    .collect::<Result<SmallVec<[_; 8]>, _>>()?;
                self.list(&children)
            }
            Node::Record(span) => {
                let fields = SmallVec::<[(TextId, ValueId); 8]>::from_slice(self.fields(span));
                let fields = fields
                    .into_iter()
                    .map(|(field, child)| Ok((field, self.literal_occurrence(child)?)))
                    .collect::<Result<SmallVec<[_; 8]>, _>>()?;
                self.record(&fields)
            }
            Node::Null => Ok(ValueId::default()),
            leaf => self.push(leaf, self.digest(value), self.weight(value)),
        }
    }

    pub(super) fn materialize(&self, id: ValueId) -> Value {
        self.materialize_owned::<false>(id, &mut OwnedOrigins::default())
    }

    fn materialize_owned<const TRACE: bool>(
        &self,
        id: ValueId,
        origins: &mut OwnedOrigins,
    ) -> Value {
        let value = match self.node(id) {
            Node::Null => Value::Null,
            Node::Bool(value) => Value::Bool(value),
            Node::Signed(value) => Value::from(value),
            Node::Unsigned(value) => Value::from(value),
            Node::Float(value) => Value::from(value),
            Node::Text(word) => Value::String(self.word(word).to_owned()),
            Node::List(items) => Value::Array(
                self.children(items)
                    .iter()
                    .map(|&index| self.materialize_owned::<TRACE>(index, origins))
                    .collect(),
            ),
            Node::Record(fields) => Value::Object(
                self.fields(fields)
                    .iter()
                    .map(|&(key, child)| {
                        (
                            self.word(key).to_owned(),
                            self.materialize_owned::<TRACE>(child, origins),
                        )
                    })
                    .collect(),
            ),
        };
        if TRACE && let Some(place) = OwnedPlace::of(&value) {
            origins.insert(place, id);
        }
        value
    }

    pub(super) fn source_handle(
        &self,
        mut id: ValueId,
        path: &[crate::display::path::WireStep],
    ) -> Option<ValueId> {
        use crate::display::path::WireStep;
        for step in path {
            id = match (self.node(id), step) {
                (Node::List(span), WireStep::Index(index)) => *self.children(span).get(*index)?,
                (Node::Record(span), WireStep::Field(field)) => {
                    let field = self.word_id(field)?;
                    self.fields(span).iter().find(|(key, _)| *key == field)?.1
                }
                _ => return None,
            };
        }
        Some(id)
    }

    pub(super) fn source_children<'a, E>(
        &'a self,
        id: ValueId,
        mut emit: impl FnMut(crate::display::path::WireRef<'a>, ValueId) -> Result<(), E>,
    ) -> Result<(), E> {
        use crate::display::path::WireRef;
        match self.node(id) {
            Node::List(span) => {
                for (index, &child) in self.children(span).iter().enumerate() {
                    emit(WireRef::Index(index), child)?;
                }
            }
            Node::Record(span) => {
                for &(field, child) in self.fields(span) {
                    emit(WireRef::Field(self.word(field)), child)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn lookup(holes: &[Hole<'_>], name: &str) -> Result<ValueId, FillError> {
        holes
            .iter()
            .rev()
            .find(|(key, _)| *key == name)
            .map(|&(_, index)| index)
            .ok_or(FillError::Refused)
    }

    pub(super) fn fill<const TRACE: bool>(
        &mut self,
        pattern: &Pattern,
        holes: &[Hole<'_>],
        at: usize,
    ) -> Result<ValueId, FillError> {
        match pattern {
            Pattern::Value(value) => self.import(value),
            Pattern::Hole(name, _) => Self::lookup(holes, name),
            Pattern::Object(fields) => {
                let mut filled = SmallVec::<[(TextId, ValueId); 8]>::new();
                for (name, child) in fields {
                    let name = self.intern(name)?;
                    let child = self.fill::<TRACE>(child, holes, at)?;
                    if let Some(previous) =
                        filled.iter_mut().find(|(previous, _)| *previous == name)
                    {
                        previous.1 = child;
                    } else {
                        filled.push((name, child));
                    }
                }
                self.record(&filled)
            }
            Pattern::List(items) => self.fill_list::<TRACE>(items, holes, at),
            Pattern::Symbol(name, args) => {
                let children = args
                    .iter()
                    .map(|arg| self.fill::<TRACE>(arg, holes, at))
                    .collect::<Result<SmallVec<[ValueId; 4]>, _>>()?;
                self.symbol::<TRACE>(name, children, at)
            }
        }
    }

    fn fill_list<const TRACE: bool>(
        &mut self,
        items: &[Item],
        holes: &[Hole<'_>],
        at: usize,
    ) -> Result<ValueId, FillError> {
        let mut filled = SmallVec::<[ValueId; 8]>::new();
        for item in items {
            match item {
                Item::One(child) => filled.push(self.fill::<TRACE>(child, holes, at)?),
                Item::Splice(name, _) => {
                    let Node::List(list) = self.node(Self::lookup(holes, name)?) else {
                        return Err(FillError::Refused);
                    };
                    if filled.len().saturating_add(list.len as usize) > MAX_EDGES {
                        return Err(FillError::Limit);
                    }
                    filled.extend_from_slice(self.children(list));
                }
            }
        }
        self.list(&filled)
    }

    fn symbol<const TRACE: bool>(
        &mut self,
        name: &str,
        mut args: SmallVec<[ValueId; 4]>,
        at: usize,
    ) -> Result<ValueId, FillError> {
        if crate::pattern::binding_marker(name) {
            return self.deferred(name, &args, at);
        }
        if let Some(value) = structural_symbol(self, name, &mut args, at)? {
            return Ok(value);
        }
        self.limit_materialization(args.iter().copied())?;
        if let [value, explanation] = args.as_slice()
            && crate::functions::contextual_reminder::is_symbol(name)
        {
            use crate::functions::contextual_reminder::{Attachment, apply_attachment, attachment};
            return match attachment(
                name,
                &self.materialize(*value),
                &self.materialize(*explanation),
            )
            .map_err(|_| FillError::Refused)?
            {
                Attachment::Unchanged => Ok(*value),
                Attachment::Present(claim) => {
                    let claim = claim.as_ref().map(|claim| self.import(claim)).transpose()?;
                    apply_attachment(self, value, claim)
                }
            };
        }
        let mut origins = OwnedOrigins::default();
        let operands: SmallVec<[_; 4]> = args
            .iter()
            .map(|&arg| self.materialize_owned::<TRACE>(arg, &mut origins))
            .collect();
        let result = if let ("where", [body, amount], [body_id, amount_id]) =
            (name, operands.as_slice(), args.as_slice())
        {
            use crate::functions::{number_condition, value_snapshot};
            if !value_snapshot::required(body, amount).map_err(|_| FillError::Refused)? {
                return number_condition::inline_where(self, body_id, amount_id);
            }
            Some(number_condition::snapshot_where(body, amount, at))
        } else {
            fill_extended_symbol(name, &operands, at)
        };
        if let Some(result) = result {
            // The input allocations are still alive here. Unchanged records
            // share their backing fields through Arc clones, and edited
            // records use copy-on-write. Reuse the source handle only when
            // the callback retained that storage, even for equal operands.
            let result =
                self.import_owned::<TRACE>(&result.map_err(|_| FillError::Refused)?, &origins);
            drop(operands);
            return result;
        }
        self.deferred(name, &args, at)
    }

    fn deferred(&mut self, name: &str, args: &[ValueId], at: usize) -> Result<ValueId, FillError> {
        let symbol = self.text(name)?;
        let args = self.list(args)?;
        let at = self.signed(at as i64)?;
        self.object([("$sym", symbol), ("args", args), ("at", at)])
    }
}

impl SemanticValues for Arena {
    type Item = ValueId;
    type Error = FillError;

    fn field<'a>(&'a self, item: &'a ValueId, field: &str) -> Option<&'a ValueId> {
        let Node::Record(fields) = self.node(*item) else {
            return None;
        };
        let key = self.word_id(field)?;
        self.fields(fields)
            .iter()
            .find_map(|(name, value)| (*name == key).then_some(value))
    }

    fn fields<'a>(
        &'a self,
        item: &'a ValueId,
    ) -> Option<impl Iterator<Item = (&'a str, &'a ValueId)> + 'a> {
        let Node::Record(fields) = self.node(*item) else {
            return None;
        };
        Some(
            self.fields(fields)
                .iter()
                .map(|(key, item)| (self.word(*key), item)),
        )
    }

    fn items<'a>(&'a self, item: &'a ValueId) -> Option<&'a [ValueId]> {
        let Node::List(items) = self.node(*item) else {
            return None;
        };
        Some(self.children(items))
    }

    fn take_field(&self, item: ValueId, key: &str) -> Option<ValueId> {
        self.field(&item, key).copied()
    }

    fn take_items(&self, item: ValueId) -> Option<impl Iterator<Item = ValueId> + '_> {
        let Node::List(items) = self.node(item) else {
            return None;
        };
        Some(self.children(items).iter().copied())
    }

    fn unsigned(&self, item: &ValueId) -> Option<u64> {
        match self.node(*item) {
            Node::Unsigned(value) => Some(value),
            Node::Signed(value) => value.try_into().ok(),
            _ => None,
        }
    }

    fn boolean(&self, item: &ValueId) -> Option<bool> {
        match self.node(*item) {
            Node::Bool(flag) => Some(flag),
            _ => None,
        }
    }

    fn str<'a>(&'a self, item: &'a ValueId) -> Option<&'a str> {
        let Node::Text(word) = self.node(*item) else {
            return None;
        };
        Some(self.word(word))
    }

    fn equal(&self, a: &ValueId, b: &ValueId) -> bool {
        self.same(*a, *b)
    }

    fn owned<'a>(&self, item: &'a ValueId) -> Cow<'a, Value> {
        Cow::Owned(self.materialize(*item))
    }

    fn null(&self) -> ValueId {
        ValueId::default()
    }

    fn flag(&mut self, flag: bool) -> Result<ValueId, FillError> {
        self.push(Node::Bool(flag), hash((5u8, flag)), Weight::LEAF)
    }

    fn number(&mut self, number: i64) -> Result<ValueId, FillError> {
        self.signed(number)
    }

    fn set_field(
        &mut self,
        object: &ValueId,
        field: &str,
        replacement: ValueId,
    ) -> Result<ValueId, FillError> {
        let Node::Record(span) = self.node(*object) else {
            return Err(FillError::Refused);
        };
        let key = self.intern(field)?;
        let mut fields: SmallVec<[(TextId, ValueId); 12]> =
            self.fields(span).iter().copied().collect();
        if let Some((_, value)) = fields.iter_mut().find(|(name, _)| *name == key) {
            *value = replacement;
        } else {
            fields.push((key, replacement));
        }
        self.record(&fields)
    }

    fn text(&mut self, text: &str) -> Result<ValueId, FillError> {
        Arena::text(self, text)
    }

    fn list(&mut self, values: impl IntoIterator<Item = ValueId>) -> Result<ValueId, FillError> {
        let values = values.into_iter().collect::<SmallVec<[ValueId; 8]>>();
        Arena::list(self, &values)
    }

    fn object<const N: usize>(
        &mut self,
        fields: [(&str, ValueId); N],
    ) -> Result<ValueId, FillError> {
        let interned = fields
            .into_iter()
            .map(|(name, value)| Ok((self.intern(name)?, value)))
            .collect::<Result<SmallVec<[(TextId, ValueId); 4]>, _>>()?;
        self.record(&interned)
    }

    fn children_edit(
        &mut self,
        item: &ValueId,
        mut edit: impl FnMut(&mut Self, &ValueId, bool) -> Result<Option<ValueId>, FillError>,
    ) -> Result<Option<ValueId>, FillError> {
        match self.node(*item) {
            Node::List(span) => {
                let mut updated = None;
                for index in 0..span.len as usize {
                    let child = self.children(span)[index];
                    if let Some(next) = edit(self, &child, false)? {
                        let items: &mut SmallVec<[ValueId; 8]> = updated
                            .get_or_insert_with(|| self.children(span).iter().copied().collect());
                        items[index] = next;
                    }
                }
                updated.map(|items| self.list(&items)).transpose()
            }
            Node::Record(span) => {
                let mut updated = None;
                for index in 0..span.len as usize {
                    let (_, child) = self.fields(span)[index];
                    if let Some(next) = edit(self, &child, true)? {
                        let fields: &mut SmallVec<[(TextId, ValueId); 8]> = updated
                            .get_or_insert_with(|| self.fields(span).iter().copied().collect());
                        fields[index].1 = next;
                    }
                }
                updated.map(|fields| self.record(&fields)).transpose()
            }
            _ => Ok(None),
        }
    }

    fn fits_bytes(&self, item: &ValueId, limit: usize) -> bool {
        let weight = self.weight(*item).bytes as usize;
        weight.saturating_mul(6) <= limit || self.materialize(*item).encoded_len() <= limit
    }

    fn refused(_: &'static str) -> FillError {
        FillError::Refused
    }
}
