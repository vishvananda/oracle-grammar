//! Announcement choices, movement and actor identity in reader reports #122–145.
use super::reported_reader_corrections::{found, read};
use super::{canonical_abilities, node, printed_types, validate_abilities};

#[test]
fn the_distribution_limit_is_distinct_from_the_number_of_targets() {
    let mut a = read(
        "Lathiel, the Bounteous Dawn",
        "Legendary Creature — Unicorn",
        "{2}{G}{W}",
        "Lifelink\nAt the beginning of each end step, if you gained life this turn, distribute up to that many +1/+1 counters among any number of other target creatures.",
    );
    let slot = &a[1]["args"]["announcement"]["targets"][0];
    assert_eq!(slot["distribute"]["kind"], "DistributionUpTo");
    assert_eq!(slot["distribute"]["args"], slot["count"]["UpTo"]);
    assert_eq!(slot["distribute"]["args"]["args"]["measure"], "TotalAmount");
    let mut open = a.clone();
    open[1]["args"]["announcement"]["targets"][0]["count"] = node!("AnyNumber");
    assert_eq!(canonical_abilities(&open).unwrap(), a);
    let cap = slot["distribute"].clone();
    a[1]["args"]["announcement"]["targets"][0]["count"]["UpTo"] = cap;
    assert!(validate_abilities(&a).is_err());
}

#[test]
fn only_the_comparison_is_frozen_when_choosing_an_opponent() {
    for a in [
        read(
            "Keeper of the Mind",
            "Creature — Human Wizard",
            "{U}{U}",
            "{U}, {T}: Choose target opponent who has at least two more cards in hand than you do as you activate this ability. Draw a card.",
        ),
        read(
            "Keeper of the Light",
            "Creature — Human Wizard",
            "{W}{W}",
            "{W}, {T}: Choose target opponent who has more life than you do as you activate this ability. You gain 3 life.",
        ),
        read(
            "Keeper of the Flame",
            "Creature — Human Wizard",
            "{R}{R}",
            "{R}, {T}: Choose target opponent who has more life than you do as you activate this ability. This creature deals 2 damage to that player.",
        ),
        read(
            "Keeper of the Beasts",
            "Creature — Human Wizard",
            "{G}{G}",
            "{G}, {T}: Choose target opponent who controls more creatures than you do as you activate this ability. Create a 2/2 green Beast creature token.",
        ),
        read(
            "Keeper of the Dead",
            "Creature — Human Wizard",
            "{B}{B}",
            "{B}, {T}: Choose target opponent who has at least two fewer creature cards in their graveyard than you do as you activate this ability. Destroy target nonblack creature that player controls.",
        ),
    ] {
        let players = &a[0]["args"]["announcement"]["targets"][0]["players"];
        let sets = found(players, "Intersection")[0];
        assert_eq!(
            sets[0],
            node!({"kind":"OpponentsOf","args":{"kind":"AbilityController"}})
        );
        assert_eq!(sets[1]["kind"], "AtAnnouncement");
        assert_eq!(sets[1]["args"]["kind"], "Matching");
        assert_eq!(sets[1]["args"]["args"]["condition"]["kind"], "Compare");
    }
    let mut draw = read(
        "Keeper of the Mind",
        "Creature — Human Wizard",
        "{U}{U}",
        "{U}, {T}: Choose target opponent who has at least two more cards in hand than you do as you activate this ability. Draw a card.",
    );
    draw[0]["args"]["body"]["instructions"][0]["args"]["operation"]["args"]["players"] =
        node!({"kind":"AtAnnouncement","args":{"kind":"All"}});
    assert!(validate_abilities(&draw).is_err());
}

#[test]
fn passive_cast_history_follows_the_card_across_casters() {
    for (a, reference) in [
        (
            read(
                "Study Hall",
                "Land",
                "",
                "{T}: Add {C}.\n{1}, {T}: Add one mana of any color. When you spend this mana to cast your commander, scry X, where X is the number of times it's been cast from the command zone this game.",
            ),
            "EventSubject",
        ),
        (
            read(
                "Opal Palace",
                "Land",
                "",
                "{T}: Add {C}.\n{1}, {T}: Add one mana of any color in your commander's color identity. If you spend this mana to cast your commander, it enters with a number of additional +1/+1 counters on it equal to the number of times it's been cast from the command zone this game.",
            ),
            "Affected",
        ),
        (
            read(
                "Myth Unbound",
                "Enchantment",
                "{2}{G}",
                "Your commander costs {1} less to cast for each time it's been cast from the command zone this game.\nWhenever your commander is put into the command zone from anywhere, draw a card.",
            ),
            "Affected",
        ),
    ] {
        let filtered = &found(&a, "EventHistory")[0]["event"]["Filtered"];
        let casts = &filtered["event"]["Spell"];
        assert_eq!(casts["players"], node!({"kind":"All"}));
        assert_eq!(
            casts["spells"],
            node!({"kind":"SameCard","args":{"kind":reference}})
        );
        assert_eq!(
            filtered["condition"]["args"]["object"]["kind"],
            "EventSubject"
        );
        assert_eq!(filtered["condition"]["args"]["zone"], "Command");
    }
    let active = read(
        "Commander's Insignia",
        "Enchantment",
        "{2}{W}{W}",
        "Creatures you control get +1/+1 for each time you've cast your commander from the command zone this game.",
    );
    let casts = &found(&active, "EventHistory")[0]["event"]["Filtered"]["event"]["Spell"];
    assert_eq!(casts["players"]["args"]["kind"], "AbilityController");
    assert_eq!(casts["spells"], node!({"kind":"State","args":"Commander"}));
    let mut invalid = active.clone();
    crate::traverse::replace(
        &mut invalid,
        &casts["spells"],
        &node!({"kind":"SameCard","args":{"kind":"Target","args":{"slot":99,"index":0}}}),
    );
    assert!(validate_abilities(&invalid).is_err());
}

#[test]
fn permission_to_play_milled_cards_follows_the_actual_arrival() {
    for a in [
        read(
            "Tablet of Discovery",
            "Artifact",
            "{2}{R}",
            "When this artifact enters, mill a card. You may play that card this turn. (To mill a card, put the top card of your library into your graveyard.)\n{T}: Add {R}.\n{T}: Add {R}{R}. Spend this mana only to cast instant and sorcery spells.",
        ),
        read(
            "Ark of Hunger",
            "Artifact",
            "{2}{R}{W}",
            "Whenever one or more cards leave your graveyard, this artifact deals 1 damage to each opponent and you gain 1 life.\n{T}: Mill a card. You may play that card this turn.",
        ),
        read(
            "Locke, Treasure Hunter",
            "Legendary Creature — Human Rogue",
            "{1}{B}{R}",
            "Locke can't be blocked by creatures with greater power.\nMug — Whenever Locke attacks, each player mills a card. If a land card was milled this way, create a Treasure token. Until end of turn, you may cast a spell from among those cards.",
        ),
    ] {
        let p = found(&a, "PlayPermission")[0];
        assert_eq!(p["origins"], node!(["Exile", "Graveyard"]));
        let arrival = found(&p["cards"], "Result")
            .into_iter()
            .chain(found(&p["cards"], "Transition"))
            .next()
            .unwrap();
        assert_eq!(arrival["phase"], "After");
        assert_eq!(arrival["result"], 0);
    }
    let emry = read(
        "Emry, Lurker of the Loch",
        "Legendary Creature — Merfolk Wizard",
        "{2}{U}",
        "Affinity for artifacts (This spell costs {1} less to cast for each artifact you control.)\nWhen Emry enters, mill four cards.\n{T}: Choose target artifact card in your graveyard. You may cast that card this turn. (You still pay its costs. Timing rules still apply.)",
    );
    assert_eq!(
        found(&emry, "PlayPermission")[0]["origins"],
        node!(["Graveyard"])
    );
}

#[test]
fn a_declined_permanent_can_still_go_on_the_bottom() {
    let a = read(
        "Aid from the Cowl",
        "Enchantment",
        "{3}{G}{G}",
        "Revolt — At the beginning of your end step, if a permanent left the battlefield under your control this turn, reveal the top card of your library. If it's a permanent card, you may put it onto the battlefield. Otherwise, you may put it on the bottom of your library.",
    );
    let steps = &found(&a, "Triggered")[0]["body"]["instructions"];
    let first = &steps[1]["args"];
    assert_eq!(first["otherwise"]["instructions"], node!([]));
    assert_eq!(first["then"]["instructions"][0]["kind"], "Optional");
    let fallback = &steps[2]["args"];
    assert_eq!(
        *found(&fallback["condition"], "InZone")[0],
        node!({"objects":{"kind":"Observed","args":0},"zone":"Library"})
    );
    assert_eq!(fallback["then"]["instructions"][0]["kind"], "Optional");
    let bottom = found(&fallback["then"], "Move")[0];
    assert_eq!(bottom["objects"], node!({"kind":"Observed","args":0}));
    assert_eq!(bottom["destination"]["Library"]["position"], "Bottom");
}

#[test]
fn a_reveal_can_trigger_a_separate_choice_about_the_observed_card() {
    let a = read(
        "Priority Boarding",
        "Enchantment",
        "{2}{R}",
        "Whenever you roll a die, you may reveal the top card of your library. Do this only once each turn. Whenever you reveal a card with mana value less than the result this way, you may exile it. If you do, you may play it this turn.",
    );
    let trigger = found(&a, "ReflexiveTrigger")[0];
    assert_eq!(trigger["performed"], 0);
    assert_eq!(found(&trigger["condition"], "Dice")[0], "Result");
    assert_eq!(*found(&trigger["condition"], "Observed")[0], 0);
    let move_cost = found(&trigger["body"], "Move")[0];
    assert_eq!(
        move_cost["selections"][0]["objects"],
        node!({"kind":"Observed","args":0})
    );
    assert!(found(trigger, "Take").is_empty());
    assert_eq!(
        found(&trigger["body"], "CreateContinuousEffect")[0]["duration"],
        "EndOfTurn"
    );
}

#[test]
fn a_mixed_search_shuffles_the_chosen_set_in_once_and_holds_out_the_rest() {
    let a = read(
        "Ecological Appreciation",
        "Sorcery",
        "{X}{2}{G}",
        "Search your library and graveyard for up to four creature cards with different names that each have mana value X or less and reveal them. An opponent chooses two of those cards. Shuffle the chosen cards into your library and put the rest onto the battlefield. Exile Ecological Appreciation.",
    );
    let moves = found(&a, "Move");
    assert_eq!(moves[0]["objects"], node!({"kind":"Selected","args":1}));
    let library = &moves[0]["destination"]["Library"];
    assert_eq!(library["position"], "Shuffled");
    let held = &library["order"]["ShuffleExcluding"]["objects"];
    assert_eq!(*held, node!({"kind":"Unselected","args":1}));
    assert_eq!(*held, moves[1]["objects"]);
    assert!(found(&a, "Shuffle").is_empty());
    for (original, replacement) in [
        (library["position"].clone(), node!("Top")),
        (held.clone(), node!({"kind":"Unselected","args":999})),
    ] {
        let mut edited = a.clone();
        crate::traverse::replace(&mut edited, &original, &replacement);
        assert!(validate_abilities(&edited).is_err());
    }
    let library_only = read(
        "Threats Undetected",
        "Sorcery",
        "{2}{G}",
        "Search your library for up to four creature cards with different powers and reveal them. An opponent chooses two of those cards. Shuffle the chosen cards into your library and put the rest into your hand.",
    );
    assert_eq!(found(&library_only, "Shuffle").len(), 1);
    assert!(found(&library_only, "ShuffleExcluding").is_empty());
}

#[test]
fn a_declining_targets_controller_is_the_damage_recipient() {
    let mut a = read(
        "Star Athlete",
        "Creature — Human Warrior",
        "{1}{R}{R}",
        "Menace\nWhenever this creature attacks, choose up to one target nonland permanent. Its controller may sacrifice it. If they don't, this creature deals 5 damage to that player.\nBlitz {3}{R} (If you cast this spell for its blitz cost, it gains haste and \"When this creature dies, draw a card.\" Sacrifice it at the beginning of the next end step.)",
    );
    let payer = &found(&a, "PayCost")[0]["player"];
    assert_eq!(
        *payer,
        node!({"kind":"ControllerOf","args":{"kind":"Target","args":{"slot":0,"index":0}}})
    );
    assert_eq!(
        found(&a, "DealDamage")[0]["recipients"]["args"]["args"],
        *payer
    );
    let mut trigger = node!([a[1].take()]);
    let amount = &mut trigger[0]["args"]["body"]["instructions"][1]["args"]["then"]["instructions"]
        [0]["args"]["operation"]["args"]["amount"];
    *amount = node!({"kind":"Constant","args":7});
    let text = printed_types(&trigger, &["Creature"]);
    assert!(text.contains("7 damage to that player"), "{text}");
}
