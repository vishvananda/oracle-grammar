use crate::change_lists::coalesce_creature_type_additions;
use crate::ir::{Change, SubtypeEdit};
use crate::mtg_types::{CustomSubtype, SubType, SubtypeDomain};

fn add(types: Vec<SubType>) -> Change {
    Change::Subtypes(SubtypeEdit::Add(types))
}

#[test]
fn deduplicates_every_addition_in_first_seen_order() {
    use SubType::{Blinkmoth, Phyrexian};

    for changes in [
        vec![add(vec![Phyrexian, Phyrexian, Blinkmoth])],
        vec![
            add(vec![Phyrexian, Phyrexian]),
            add(vec![Blinkmoth, Phyrexian, Blinkmoth]),
        ],
    ] {
        let actual = coalesce_creature_type_additions(changes);
        let [Change::Subtypes(SubtypeEdit::Add(types))] = actual.as_slice() else {
            panic!("expected one coalesced addition: {actual:?}");
        };
        assert!(
            matches!(types.as_slice(), [Phyrexian, Blinkmoth]),
            "{types:?}"
        );
    }
}

#[test]
fn keeps_distinct_custom_types_and_nested_change_boundaries() {
    let glider = CustomSubtype {
        domain: SubtypeDomain::Creature,
        name: "Glider".into(),
    };
    let walker = CustomSubtype {
        domain: SubtypeDomain::Creature,
        name: "Walker".into(),
    };
    let actual = coalesce_creature_type_additions(vec![
        add(vec![
            SubType::Custom(glider.clone()),
            SubType::Custom(glider.clone()),
        ]),
        Change::Copiable(vec![add(vec![
            SubType::Custom(glider.clone()),
            SubType::Custom(glider.clone()),
            SubType::Custom(walker.clone()),
        ])]),
        add(vec![
            SubType::Custom(glider.clone()),
            SubType::Custom(walker.clone()),
        ]),
    ]);
    let [
        Change::Subtypes(SubtypeEdit::Add(before)),
        Change::Copiable(inner),
        Change::Subtypes(SubtypeEdit::Add(after)),
    ] = actual.as_slice()
    else {
        panic!("expected separate changes on each side of the copy effect: {actual:?}");
    };
    let [Change::Subtypes(SubtypeEdit::Add(copied))] = inner.as_slice() else {
        panic!("expected one inner addition: {inner:?}");
    };
    assert!(matches!(before.as_slice(), [SubType::Custom(a)] if a == &glider));
    for types in [copied, after] {
        assert!(
            matches!(types.as_slice(), [SubType::Custom(a), SubType::Custom(b)]
                if a == &glider && b == &walker),
            "{types:?}"
        );
    }
}
