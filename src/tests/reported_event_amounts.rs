//! Reported readings of tapped groups, prevented damage, damage grouping, damaged players,
//! changed targets, shared qualities and replaced creature types (#83 to #88).
use super::reported_reader_corrections::{found, read};
use crate::model::value::{Value, node};

const CREATURE: &str = "Creature — Hydra";

/// The only node with this tag.
fn only<'a>(value: &'a Value, tag: &str) -> &'a Value {
    let nodes = found(value, tag);
    assert_eq!(nodes.len(), 1, "{tag}: {value}");
    nodes[0]
}

#[test]
fn a_tapped_group_includes_what_was_tapped_already() {
    // "The second part of Sleep's ability affects all creatures the targeted player controls as
    // Sleep resolves, not only the ones that Sleep actually caused to become tapped."
    for (name, type_line, text) in [
        (
            "Sleep",
            "Sorcery",
            "Tap all creatures target player controls. Those creatures don't untap during that player's next untap step.",
        ),
        (
            "Breaching Leviathan",
            "Creature — Leviathan",
            "When this creature enters, if you cast it from your hand, tap all nonblue creatures. Those creatures don't untap during their controllers' next untap steps.",
        ),
        (
            "Clinging Mists",
            "Instant",
            "Prevent all combat damage that would be dealt this turn.\nFateful hour — If you have 5 or less life, tap all attacking creatures. Those creatures don't untap during their controller's next untap step.",
        ),
        (
            "Kill Switch",
            "Artifact",
            "{2}, {T}: Tap all other artifacts. They don't untap during their controllers' untap steps for as long as this artifact remains tapped.",
        ),
        (
            "Joven's Ferrets",
            "Creature — Ferret",
            "At end of combat, tap all creatures that blocked this creature this turn. They don't untap during their controller's next untap step.",
        ),
        (
            "Triton Tactics",
            "Instant",
            "Up to two target creatures each get +0/+3 until end of turn. Untap those creatures. At this turn's next end of combat, tap each creature that was blocked by one of those creatures this turn and it doesn't untap during its controller's next untap step.",
        ),
    ] {
        let abilities = read(name, type_line, "{2}{U}{U}", text);
        assert_eq!(only(&abilities, "NoteObjects")["objects"]["kind"], "Zone");
        let taps = found(&abilities, "SetTapped");
        let noted = &taps.last().unwrap()["objects"];
        assert_eq!(noted["kind"], "Selected", "{name}: {abilities}");
        let effects = found(&abilities, "CreateContinuousEffect");
        let locked = &effects.last().unwrap()["affected"]["Objects"];
        assert_eq!(locked, noted, "{name}: {abilities}");
        assert!(found(&abilities, "Transition").is_empty(), "{name}");
    }
}

#[test]
fn a_counter_goes_on_each_of_the_tapped_group() {
    let abilities = read(
        "Monstrosity of the Lake",
        "Creature — Kraken",
        "{3}{U}{U}",
        "When Monstrosity of the Lake enters, you may pay {5}. If you do, tap all creatures your opponents control, then put a stun counter on each of those creatures.",
    );
    let noted = &only(&abilities, "SetTapped")["objects"];
    assert_eq!(noted["kind"], "Selected");
    let placed = &only(&abilities, "PutCounters")["placements"][0]["recipients"]["args"];
    assert_eq!(placed, noted);
}

#[test]
fn tapped_this_way_names_only_what_became_tapped() {
    let abilities = read(
        "Angel's Trumpet",
        "Artifact",
        "{3}",
        "At the beginning of each player's end step, tap all untapped creatures that player controls that didn't attack this turn. This artifact deals damage to the player equal to the number of creatures tapped this way.",
    );
    assert!(found(&abilities, "NoteObjects").is_empty());
    assert_eq!(found(&abilities, "Transition").len(), 1);
}

#[test]
fn prevented_this_way_counts_the_prevented_damage() {
    for (name, text) in [
        (
            "Phyrexian Hydra",
            "If damage would be dealt to this creature, prevent that damage. Put a -1/-1 counter on this creature for each 1 damage prevented this way.",
        ),
        (
            "Stormwild Capridor",
            "If noncombat damage would be dealt to this creature, prevent that damage. Put a +1/+1 counter on this creature for each 1 damage prevented this way.",
        ),
        (
            "Vigor",
            "If damage would be dealt to another creature you control, prevent that damage. Put a +1/+1 counter on that creature for each 1 damage prevented this way.",
        ),
    ] {
        let abilities = read(name, CREATURE, "{3}{G}{G}", text);
        assert_eq!(
            found(&abilities, "Performed").len(),
            1,
            "{name}: {abilities}"
        );
        assert_eq!(found(&abilities, "EventAmount").len(), 0, "{name}");
    }
}

#[test]
fn that_many_after_a_prevention_counts_the_damage_that_would_be_dealt() {
    // Rule 615.12: the additional effect happens even if the damage can't be prevented.
    for (name, text) in [
        (
            "The Mindskinner",
            "If a source you control would deal damage to an opponent, prevent that damage and each opponent mills that many cards.",
        ),
        (
            "Gatta and Luzzu",
            "When Gatta and Luzzu enters, choose target creature you control. If damage would be dealt to that creature this turn, prevent that damage and put that many +1/+1 counters on it.",
        ),
        (
            "Bloatfly Swarm",
            "If damage would be dealt to this creature while it has a +1/+1 counter on it, prevent that damage, remove that many +1/+1 counters from it, then give each player a rad counter for each +1/+1 counter removed this way.",
        ),
        (
            "Protean Hydra",
            "If damage would be dealt to this creature, prevent that damage and remove that many +1/+1 counters from it.",
        ),
        (
            "Gloom Surgeon",
            "If combat damage would be dealt to this creature, prevent that damage and exile that many cards from the top of your library.",
        ),
    ] {
        let abilities = read(name, CREATURE, "{3}{G}{G}", text);
        assert_eq!(
            found(&abilities, "Performed").len(),
            0,
            "{name}: {abilities}"
        );
        assert_eq!(found(&abilities, "EventAmount").len(), 1, "{name}");
    }
}

#[test]
fn damage_dealt_to_a_recipient_is_one_event_whatever_its_sources() {
    // "If this creature would be dealt damage from multiple sources at the same time, all of the
    // damage is prevented and only one +1/+1 counter is removed."
    for (name, text, grouping) in [
        (
            "Phantom Centaur",
            "If damage would be dealt to this creature, prevent that damage. Remove a +1/+1 counter from this creature.",
            "Recipient",
        ),
        (
            "Unbreathing Horde",
            "If this creature would be dealt damage, prevent that damage and remove a +1/+1 counter from it.",
            "Recipient",
        ),
        (
            "Ironscale Hydra",
            "If a creature would deal combat damage to this creature, prevent that damage and put a +1/+1 counter on this creature.",
            "SourceRecipient",
        ),
        (
            "Uncle Istvan",
            "Prevent all damage that would be dealt to this creature by creatures.",
            "SourceRecipient",
        ),
    ] {
        let abilities = read(name, CREATURE, "{2}{G}{G}", text);
        assert_eq!(only(&abilities, "Damage")["grouping"], grouping, "{name}");
    }
    let nine_lives = read(
        "Nine Lives",
        "Enchantment",
        "{1}{W}{W}",
        "If a source would deal damage to you, prevent that damage and put an incarnation counter on this enchantment.",
    );
    assert_eq!(only(&nine_lives, "Damage")["grouping"], "SourceRecipient");
}

#[test]
fn opponents_dealt_damage_are_counted_as_players() {
    let malcolm = read(
        "Malcolm, Keen-Eyed Navigator",
        "Legendary Creature — Siren Pirate",
        "{2}{U}",
        "Whenever one or more Pirates you control deal damage to your opponents, you create a Treasure token for each opponent dealt damage.",
    );
    let skaab = read(
        "Hordewing Skaab",
        "Creature — Zombie Horror",
        "{3}{U}",
        "Whenever one or more Zombies you control deal combat damage to one or more of your opponents, you may draw cards equal to the number of opponents dealt damage this way. If you do, discard that many cards.",
    );
    for (abilities, amounts) in [(malcolm, 1), (skaab, 2)] {
        let counted = found(&abilities, "CountPlayers");
        assert_eq!(counted.len(), amounts, "{abilities}");
        assert!(counted.iter().all(|set| set["kind"] == "DamageRecipients"));
        assert!(found(&abilities, "EventAmount").is_empty());
    }
}

#[test]
fn choosing_new_targets_differs_from_changing_them() {
    for (name, text, targets) in [
        (
            "Redirect",
            "You may choose new targets for target spell.",
            "May",
        ),
        (
            "Deflecting Swat",
            "You may choose new targets for target spell or ability.",
            "May",
        ),
        (
            "Wild Ricochet",
            "You may choose new targets for target instant or sorcery spell. Then copy that spell. You may choose new targets for the copy.",
            "May",
        ),
        (
            "Sideswipe",
            "You may change any targets of target Arcane spell.",
            "AnyNumber",
        ),
        (
            "Goblin Flectomancer",
            "You may change the targets of target instant or sorcery spell.",
            "Must",
        ),
    ] {
        let abilities = read(name, "Instant", "{1}{R}", text);
        assert_eq!(only(&abilities, "Retarget")["targets"], targets, "{name}");
    }
}

#[test]
fn sharing_with_each_object_is_not_sharing_with_any() {
    let gateway = read(
        "Cryptic Gateway",
        "Artifact",
        "{5}",
        "Tap two untapped creatures you control: You may put a creature card from your hand that shares a creature type with each creature tapped this way onto the battlefield.",
    );
    assert_eq!(
        only(&gateway, "SharesWithEach")["property"],
        node!("CreatureTypes")
    );
    assert!(found(&gateway, "SharesWithAny").is_empty());
    let volo = read(
        "Volo, Guide to Monsters",
        "Legendary Creature — Human Wizard",
        "{2}{G}{U}",
        "Whenever you cast a creature spell that doesn't share a creature type with a creature you control or a creature card in your graveyard, copy that spell.",
    );
    assert!(!found(&volo, "SharesWithAny").is_empty());
    assert!(found(&volo, "SharesWithEach").is_empty());
}

#[test]
fn becoming_a_creature_type_replaces_the_old_ones() {
    // Rule 205.1a. "The creature loses all other creature types, but it retains its abilities."
    let wild_shape = read(
        "Wild Shape",
        "Instant",
        "{G}",
        "Choose one. Until end of turn, target creature you control has that base power and toughness, becomes that creature type, and gains that ability.\n• 1/3 Turtle with hexproof.\n• 1/5 Spider with reach.\n• 3/3 Elephant with trample.",
    );
    let haakon = read(
        "Haakon, Stromgald Scourge Avatar",
        "Vanguard",
        "",
        "Whenever you cast a creature spell from your graveyard, it becomes a black Zombie Knight.",
    );
    for (abilities, types) in [
        (
            wild_shape,
            vec![node!(["Turtle"]), node!(["Spider"]), node!(["Elephant"])],
        ),
        (haakon, vec![node!(["Zombie", "Knight"])]),
    ] {
        let edits = found(&abilities, "Subtypes");
        let set: Vec<_> = edits
            .iter()
            .map(|edit| edit["Replace"]["Creature"].clone())
            .collect();
        assert_eq!(set, types, "{abilities}");
    }
    let addition = read(
        "Possessed Skaab",
        "Instant",
        "{G}",
        "Target creature becomes a Zombie in addition to its other types until end of turn.",
    );
    assert_eq!(only(&addition, "Subtypes")["Add"], node!(["Zombie"]));
}
