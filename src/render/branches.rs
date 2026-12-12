//! Keep ability and condition producers visible through typed program wrappers.
//! Reserving only a wrapper's first text can hide every other production below
//! it, even when a wider beam could hold a representative of each one.
use crate::derivation::{Derivation, Node};
use crate::grammar::{Grammar, RuleId};
use crate::model::ir_schema::Ty;
use crate::pattern::Pattern;
use smallvec::SmallVec;
use std::rc::{Rc, Weak};

/// Beam cuts visit the same immutable nodes through aliases and parents.
/// Only complete walks are cached. The weak handle keeps the allocation's
/// address unique without retaining the subtree after the beam drops it.
#[derive(Default)]
pub(super) struct Cache(rustc_hash::FxHashMap<*const Node, Summary>);

struct Summary {
    _identity: Weak<Node>,
    roots: Roots,
    visits: u64,
    pending: usize,
}

#[derive(Default)]
struct Walk {
    visits: u64,
    saved: u64,
    pending: usize,
}

type Roots = SmallVec<[RuleId; 4]>;

#[derive(Hash, PartialEq, Eq)]
pub(super) enum Branch {
    Alternative(usize),
    Semantic(Roots),
}

pub(super) fn of(
    grammar: &Grammar,
    rule: RuleId,
    alternative: usize,
    derivation: &Derivation,
    cache: Option<&mut Cache>,
) -> (Branch, u64) {
    let supported = |ty: &Ty| matches!(ty, Ty::Named(name) if matches!(name.as_str(), "Ability" | "Condition" | "Instruction" | "Program"));
    // Pass-through rules do not own a type or a node. Their derivation carries
    // the semantic production below the aliases, including its checked type.
    crate::print_trace::rule(rule);
    let ty = grammar.rules[rule as usize].ty.as_ref().or_else(|| {
        let Node::Rule { rule, .. } = derivation.node.as_deref()? else {
            return None;
        };
        crate::print_trace::rule(*rule);
        grammar.rules[*rule as usize].ty.as_ref()
    });
    let legacy_ability = |ty: &Ty| matches!(ty, Ty::Named(name) if name == "Ability");
    let legacy = match ty {
        Some(Ty::Vec(inner)) => legacy_ability(inner),
        Some(ty) => legacy_ability(ty),
        _ => false,
    };
    let complete = match ty {
        Some(Ty::Vec(inner)) => supported(inner),
        Some(ty) => supported(ty),
        _ => false,
    };
    let mut roots = Roots::new();
    let mut walk = Walk::default();
    if complete && let Some(node) = derivation.node.as_ref() {
        let mut original = Roots::new();
        if legacy && !semantic_roots(grammar, node, &mut original, &mut walk, false, None) {
            original.clear();
        }
        let start = walk.visits;
        walk.pending = 1;
        if !semantic_roots(grammar, node, &mut roots, &mut walk, true, cache.as_deref()) {
            roots = original;
        } else if let Some(cache) = cache
            && cache.0.len() < 2048
            && walk.visits - start >= 4
        {
            cache.0.entry(Rc::as_ptr(node)).or_insert_with(|| Summary {
                _identity: Rc::downgrade(node),
                roots: roots.clone(),
                visits: walk.visits - start,
                pending: walk.pending,
            });
        }
    }
    let branch = if roots.is_empty() {
        Branch::Alternative(alternative)
    } else {
        Branch::Semantic(roots)
    };
    (branch, walk.visits - walk.saved)
}

// This key affects only representative selection inside the existing beam.
// On overflow retain the old stop-at-Ability signature, not a partial condition key.
fn semantic_roots(
    grammar: &Grammar,
    node: &Node,
    roots: &mut Roots,
    walk: &mut Walk,
    conditions: bool,
    cache: Option<&Cache>,
) -> bool {
    let mut stack: SmallVec<[(&Node, bool); 32]> = smallvec::smallvec![(node, false)];
    while let Some((node, inside_ability)) = stack.pop() {
        if walk.visits >= 8192 {
            return false;
        }
        // A nested ability's own producer is hidden by its parent.
        // Descend normally there, retaining just its conditions.
        if !inside_ability
            && let Some(summary) = cache.and_then(|c| c.0.get(&std::ptr::from_ref(node)))
        {
            let peak = stack.len() + summary.pending;
            if peak > 1024
                || walk.visits + summary.visits > 8192
                || roots.len() + summary.roots.len() > 128
            {
                return false;
            }
            walk.pending = walk.pending.max(peak);
            walk.visits += summary.visits;
            walk.saved += summary.visits;
            roots.extend_from_slice(&summary.roots);
            continue;
        }
        walk.visits += 1;
        let Node::Rule { rule, kids, .. } = node else {
            continue;
        };
        crate::print_trace::rule(*rule);
        let definition = &grammar.rules[*rule as usize];
        let named = match &definition.ty {
            Some(Ty::Named(name)) => Some(name.as_str()),
            _ => None,
        };
        let owns = definition.sem.is_some() && !matches!(&definition.sem, Some(Pattern::Hole(..)));
        let ability = named == Some("Ability") && owns;
        if owns && (conditions && named == Some("Condition") || ability && !inside_ability) {
            if roots.len() >= 128 {
                return false;
            }
            roots.push(*rule);
        }
        if ability && !conditions {
            continue;
        }
        // Continue through the ability producer: its nested condition producer
        // is the distinction that must survive Program/If/list beam cuts.
        if stack.len().saturating_add(kids.len()) > 1024 {
            return false;
        }
        walk.pending = walk.pending.max(stack.len() + kids.len());
        for kid in kids.iter().rev() {
            stack.push((&kid.node, inside_ability || ability));
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::derivation::{Kid, Rope};
    use crate::grammar::Rule;
    use crate::model::value::node;
    use crate::render::Renderer;
    use crate::style::Model;
    use crate::tokens::Token;
    use std::rc::Rc;

    fn grammar() -> Grammar {
        let mut g = Grammar::default();
        for (name, ty) in [
            ("ability", "Ability"),
            ("program", "Program"),
            ("instruction", "Instruction"),
            ("condition_alias", "Condition"),
            ("generic", "Condition"),
            ("explicit", "Condition"),
        ] {
            g.rules.push(Rule {
                name: name.into(),
                alternatives: vec![],
                sem: if name.ends_with("alias") {
                    None
                } else {
                    Some(Pattern::Value(node!(null)))
                },
                ty: Some(Ty::Named(ty.into())),
                prefer: vec![],
            });
        }
        g
    }
    fn wrapped(root: RuleId, leaf: RuleId, word_id: u32, preferred: u32) -> Derivation {
        let mut node = Rc::new(Node::Rule {
            rule: leaf,
            alternative: 0,
            kids: vec![],
        });
        for rule in [3, 2, 1, 0].into_iter().filter(|rule| *rule >= root) {
            node = Rc::new(Node::Rule {
                rule,
                alternative: 0,
                kids: vec![Kid {
                    sym: 0,
                    offset: 0,
                    node,
                }],
            });
        }
        Derivation {
            tokens: Rope::leaf(crate::rtoken::RToken::Number(word_id)),
            node: Some(node),
            preferred,
            ..Derivation::default()
        }
    }
    #[test]
    fn condition_producer_survives_alias_instruction_program_and_ability_beams() {
        let g = grammar();
        let model = Model::default();
        for rule in [0, 1, 2, 3] {
            let mut renderer = Renderer::new(&g, &model, 4, vec![]);
            let mut found: Vec<_> = (0..5).map(|i| wrapped(rule, 4, i, 10)).collect();
            found.push(wrapped(rule, 5, 99, 0));
            let kept = renderer.best_of_each(rule, found, &[0]);
            assert_eq!(kept.len(), 4);
            assert!(
                kept.iter()
                    .any(|d| renderer.tokens_of(d) == vec![Token::Number(99)])
            );
            assert!(renderer.work.branch_nodes > 0);
        }
    }
    #[test]
    fn conditions_do_not_replace_the_owning_ability_key() {
        let g = grammar();
        let d = wrapped(0, 5, 99, 0);
        let (branch, _) = of(&g, 0, 0, &d, None);
        let Branch::Semantic(roots) = branch else {
            panic!("semantic roots")
        };
        assert_eq!(roots.as_slice(), &[0, 5]);
    }
    #[test]
    fn oversized_body_keeps_original_outer_ability_signature() {
        let g = grammar();
        let leaf = Rc::new(Node::Rule {
            rule: 5,
            alternative: 0,
            kids: vec![],
        });
        let node = Rc::new(Node::Rule {
            rule: 0,
            alternative: 0,
            kids: (0..1025)
                .map(|_| Kid {
                    sym: 0,
                    offset: 0,
                    node: Rc::clone(&leaf),
                })
                .collect(),
        });
        let d = Derivation {
            node: Some(node),
            ..Derivation::default()
        };
        let (branch, visited) = of(&g, 0, 0, &d, None);
        let Branch::Semantic(roots) = branch else {
            panic!("old ability signature")
        };
        assert_eq!(roots.as_slice(), &[0]);
        assert!(visited <= 8192);
    }
    #[test]
    fn actual_full_phoenix_native_prints_and_reparses_without_spelling_key() {
        let fixture: crate::model::value::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/additional-graveyard-trigger-native.json"
        ))
        .unwrap();
        let c = fixture["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| {
                c["name"]
                    .as_str()
                    .is_some_and(|name| name.contains("Phoenix"))
            })
            .unwrap();
        let engine = crate::test_support::engine();
        let expected = crate::bind::normal_form(&c["normal_expected_readings"][0]);
        let name = c["name"].as_str().unwrap();
        let got = engine.parse(name, c["text"].as_str().unwrap()).unwrap();
        assert!(got.readings.contains(&expected));
        let types: Vec<String> = crate::model::value::from_value(&c["types"]).unwrap();
        let printed = engine
            .print_keyed(name, &expected, &types, &[])
            .unwrap()
            .expect("native Phoenix default");
        assert!(
            engine
                .parse(name, &printed)
                .unwrap()
                .readings
                .contains(&expected)
        );
    }
}
