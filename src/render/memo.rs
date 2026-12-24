//! Within-face memoization shared across default, round-trip, productions,
//! widened, and keyed prints of the same face within a single trace scope.
//!
//! Only cycle-free subtrees (`min_cycle == usize::MAX`) are stored. Each entry
//! records the exact sorted set of rules consulted (with a 64-bit bloom prefilter),
//! whether any consulted rule has a native literal/conjunction inverse, and the
//! beam-cap range `[cap_min, cap_max]` over which its derivations are exact.
//! A later print reuses an entry when it has the same ranking policy, its cap
//! and native mode fit, and no consulted rule is keyed or open on the stack.
use crate::derivation::Derivation;
use crate::grammar::RuleId;
use crate::heads::Values;
use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use std::rc::Rc;

/// Wider beams and alternative layouts can propose exactly the same text.
/// This verifier belongs to one immutable target and source context. Once
/// either bound is reached, new candidates are simply checked as usual.
pub(crate) fn remember_rejections(
    mut verify: impl FnMut(&str) -> bool,
) -> impl FnMut(&str) -> bool {
    let mut rejected = Rejections::default();
    move |text| {
        if rejected.contains(text) {
            return false;
        }
        let accepted = verify(text);
        if !accepted {
            rejected.remember(text);
        }
        accepted
    }
}

/// The texts [`remember_rejections`] keeps, up to its bounds.
pub(crate) struct Rejections {
    texts: HashSet<String>,
    remaining: usize,
}

impl Default for Rejections {
    fn default() -> Self {
        Self {
            texts: HashSet::default(),
            remaining: 512 * 1024,
        }
    }
}

impl Rejections {
    pub(crate) fn contains(&self, text: &str) -> bool {
        self.texts.contains(text)
    }

    pub(crate) fn remember(&mut self, text: &str) {
        if self.texts.len() < 1024 && text.len() <= self.remaining {
            self.remaining -= text.len();
            self.texts.insert(text.to_owned());
        }
    }
}

pub(crate) type Found = Rc<Vec<Derivation>>;
/// Rule, value ID, context ID, and whether bundled default weights were used.
pub(crate) type SharedKey = (RuleId, u32, usize, bool);

/// Cap on tracked consulted rules per cached subtree; larger roots skip key-disjoint
/// and nested-stack sharing while remaining shareable at the top level when unkeyed.
pub(crate) const MAX_CONSULTED: usize = 256;

#[derive(Clone)]
pub(crate) struct SharedEntry {
    pub(crate) found: Found,
    pub(crate) truncated: bool,
    /// Minimum beam `cap` for which `found` is exact.
    pub(crate) cap_min: usize,
    /// Maximum beam `cap` (`None` when untruncated -> valid for all `cap >= cap_min`).
    pub(crate) cap_max: Option<usize>,
    /// `None` when no consulted rule has a native inverse (valid for both `native` modes).
    pub(crate) native: Option<bool>,
    /// 64-bit bloom filter of `consulted` rule IDs.
    pub(crate) bloom: u64,
    /// Exact sorted consulted rule IDs (when `<= MAX_CONSULTED`); `None` means overflowed.
    pub(crate) consulted: Option<Rc<[RuleId]>>,
}

impl SharedEntry {
    #[inline]
    pub(crate) fn fits_cap(&self, cap: usize) -> bool {
        cap >= self.cap_min && self.cap_max.is_none_or(|max| cap <= max)
    }

    #[inline]
    pub(crate) fn fits_native(&self, native: bool) -> bool {
        self.native.is_none_or(|n| n == native)
    }

    #[inline]
    pub(crate) fn disjoint_from(&self, key_bloom: u64, keyed_rules: &HashSet<RuleId>) -> bool {
        if keyed_rules.is_empty() {
            return true;
        }
        let Some(rules) = &self.consulted else {
            return false;
        };
        if (self.bloom & key_bloom) == 0 {
            return true;
        }
        rules.iter().all(|r| !keyed_rules.contains(r))
    }

    #[inline]
    pub(crate) fn disjoint_from_open(&self, open_bloom: u64, open_stack: &[RuleId]) -> bool {
        if open_stack.is_empty() {
            return true;
        }
        let Some(rules) = &self.consulted else {
            return false;
        };
        if (self.bloom & open_bloom) == 0 {
            return true;
        }
        open_stack.iter().all(|r| rules.binary_search(r).is_err())
    }
}

/// Per-face cache shared across repeated prints of one card face within a single
/// `print_trace::record` scope.
#[derive(Default)]
pub struct FaceMemo {
    pub(crate) values: Values,
    pub(crate) contexts: Vec<Vec<String>>,
    pub(crate) best: Vec<u32>,
    pub(crate) dyn_words: Vec<String>,
    pub(crate) dyn_ids: HashMap<String, u32>,
    pub(crate) unkeyed: HashMap<SharedKey, SharedEntry>,
    pub(crate) parse: crate::parse::ParseMemo,
    pub(crate) card_name: Option<String>,
    pub(crate) self_name: u8,
}

impl FaceMemo {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn align(&mut self, card_name: Option<&str>, self_name: u8) {
        if self.card_name.as_deref() != card_name || self.self_name != self_name {
            self.unkeyed.clear();
            if self.card_name.as_deref() != card_name {
                self.parse = crate::parse::ParseMemo::default();
            }
            self.card_name = card_name.map(str::to_string);
            self.self_name = self_name;
        }
    }
}

#[inline]
pub(crate) fn rule_bit(rule: RuleId) -> u64 {
    1u64 << (rule & 63)
}
