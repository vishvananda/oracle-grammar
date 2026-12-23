//! "They" and "those creatures" after an instruction that settled a group.
use super::*;

/// The sets that every instruction after the first acts on, by the kind it uses to name them.
fn later(reading: &Value) -> Vec<Value> {
    let mut sets = Vec::new();
    for kind in ["Affected", "Transition", "Zone"] {
        let mut found = Vec::new();
        visit(reading, kind, &mut found);
        sets.extend(
            found
                .into_iter()
                .map(|args| node!({"kind": kind, "args": args})),
        );
    }
    sets
}

fn readings(text: &str) -> usize {
    engine()
        .parse("Context example", text)
        .map_or(0, |parsed| parsed.readings.len())
}

#[test]
fn any_later_clause_names_the_group_any_earlier_effect_settled() {
    for first in [
        "Creatures you control get +1/+1 until end of turn.",
        "Attacking creatures gain trample until end of turn.",
        "Gain control of all creatures until end of turn.",
    ] {
        for (second, uses) in [
            ("Untap those creatures.", 1),
            ("They gain haste until end of turn.", 1),
            ("Put a +1/+1 counter on each of them.", 1),
            // The untap names the same group, so "they" is still that group.
            (
                "Untap those creatures. They gain haste until end of turn.",
                2,
            ),
        ] {
            let text = format!("{first} {second}");
            let sets = later(&compositional(&text));
            let affected = node!({"kind": "Affected", "args": 0});
            let named = sets.iter().filter(|set| **set == affected).count();
            assert_eq!(named, uses, "{text}");
            let queried = sets.iter().filter(|set| set["kind"] == "Zone").count();
            assert_eq!(queried, 1, "{text}");
        }
    }
}

#[test]
fn a_mass_return_leaves_the_permanents_that_arrived() {
    let text = "Return all creature cards from your graveyard to the battlefield. \
                They gain haste until end of turn.";
    let arrived = node!({"kind": "Transition", "args": {"result": 0, "phase": "After"}});
    assert!(later(&compositional(text)).contains(&arrived));
}

#[test]
fn a_condition_does_not_hide_the_group() {
    let text = "Creatures you control get +2/+0 until end of turn. If you control an artifact, \
                those creatures gain trample until end of turn.";
    assert!(later(&compositional(text)).contains(&node!({"kind": "Affected", "args": 0})));
}

#[test]
fn a_group_nothing_settled_stays_unread() {
    for text in [
        // The untap's result leaves out creatures that were untapped already.
        "Untap all creatures you control. Put a +1/+1 counter on each of them.",
        // The population never said that these are artifacts.
        "Creatures you control get +1/+1 until end of turn. Untap those artifacts.",
        // Another action has the focus.
        "Creatures you control get +1/+1 until end of turn. Destroy all artifacts. \
         Untap those creatures.",
        "Untap those creatures.",
    ] {
        assert_eq!(readings(text), 0, "{text}");
    }
}

#[test]
fn they_takes_only_a_plural_verb() {
    for (group, changes) in [
        ("Untap up to two target creatures.", "gain haste"),
        (
            "Untap up to two target creatures.",
            "get an additional +1/+1",
        ),
        ("Untap up to two target creatures.", "become blue"),
        (
            "Creatures you control gain flying until end of turn.",
            "get +1/+1 and gain trample, vigilance, and haste",
        ),
    ] {
        compositional(&format!("{group} They {changes} until end of turn."));
        let verb = changes.split(' ').next().unwrap();
        let singular = changes.replacen(verb, &format!("{verb}s"), 1);
        let text = format!("{group} They {singular} until end of turn.");
        assert_eq!(readings(&text), 0, "{text}");
    }
}
