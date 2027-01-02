//! Original Oracle phrases with distinctions visible in the exported operands.
use super::reported_reader_corrections::{found, read};
use crate::model::value::{Value, node};

fn only<'a>(value: &'a Value, kind: &str) -> &'a Value {
    let matches = found(value, kind);
    assert_eq!(matches.len(), 1, "{kind}");
    matches[0]
}

#[test]
fn optional_payment_chooses_one_from_the_entering_group() {
    let a = read(
        "Frantic Scapegoat",
        "Creature — Goat",
        "{R}",
        "Haste\nWhen this creature enters, suspect it. (It has menace and can't block.)\nWhenever one or more other creatures you control enter, if this creature is suspected, you may suspect one of the other creatures. If you do, this creature is no longer suspected.",
    );
    let pay = only(&a, "PayCost");
    assert_eq!(pay["optional"], true);
    let part = only(pay, "ObjectAction");
    assert_eq!(
        part["choose"],
        node!({"Exactly":{"kind":"Constant","args":1}})
    );
    assert_eq!(part["action"], "Suspect");
    only(part, "EventGroup");
    assert_eq!(only(&a, "PaymentChosen"), &node!(0));
    let claim = read(
        "Claim Jumper",
        "Creature — Rabbit Mercenary",
        "{2}{W}",
        "Vigilance\nWhen this creature enters, if an opponent controls more lands than you, you may search your library for a Plains card and put it onto the battlefield tapped. Then if an opponent controls more lands than you, repeat this process once. If you search your library this way, shuffle.",
    );
    let limit = only(&claim, "RepeatableWithLimit");
    assert_eq!(limit["amount"], node!({"kind":"Constant","args":2}));
}

#[test]
fn copy_exceptions_constrain_card_types_as_well_as_subtypes() {
    for (a, ty) in [
        (
            read(
                "Taskmaster, Mercenary Mimic",
                "Legendary Creature — Human Mercenary Villain",
                "{2}{U}{B}",
                "Photographic Reflexes — At the beginning of your first main phase, until your next turn, Taskmaster becomes a copy of up to one target creature on the battlefield or creature card in a graveyard, except his name is Taskmaster, Mercenary Mimic and he's a legendary Human Mercenary Villain creature.",
            ),
            "Creature",
        ),
        (
            read(
                "The Countess of Counterspells",
                "Legendary Creature — Faerie Artist",
                "{1}{U}",
                "Flying\nWhenever you cast a permanent spell, you may counter it. If you do, create a token that's a copy of it, except the token is a Nail artifact. (The token isn't any of the spell's other types.)\n{U}{U}: Counter target spell. Activate this ability only if you control ten or more Nails.",
            ),
            "Artifact",
        ),
    ] {
        assert_eq!(only(&a, "SetCardTypes"), &node!([ty]));
        assert_eq!(only(&a, "SetTypes")["card_types"], node!([ty]));
    }
    let entry = read(
        "Vraska, the Silencer",
        "Legendary Creature — Gorgon Assassin",
        "{1}{B}{G}",
        "Deathtouch\nWhenever a nontoken creature an opponent controls dies, you may pay {1}. If you do, return that card to the battlefield tapped under your control. It's a Treasure artifact with \"{T}, Sacrifice this artifact: Add one mana of any color,\" and it loses all other card types.",
    );
    assert_eq!(
        only(&entry, "Subtypes"),
        &node!({"Replace":{"Artifact":["Treasure"]}})
    );
}

#[test]
fn an_extra_combat_keeps_its_main_phase_anchor() {
    for (a, phases) in [
        (
            read(
                "Last Night Together",
                "Sorcery",
                "{3}{R}{G}",
                "Choose two target creatures. Untap them. Put two +1/+1 counters on each of them. They gain vigilance, indestructible, and haste until end of turn. After this main phase, there is an additional combat phase. Only the chosen creatures can attack during that combat phase.",
            ),
            "Combat",
        ),
        (
            read(
                "Aggravated Assault",
                "Enchantment",
                "{2}{R}",
                "{3}{R}{R}: Untap all creatures you control. After this main phase, there is an additional combat phase followed by an additional main phase. Activate only as a sorcery.",
            ),
            "CombatAndMain",
        ),
    ] {
        let add = only(&a, "AddPhases");
        assert_eq!(add["anchor"], "AfterCurrentMainPhase");
        assert_eq!(add["phases"], phases);
        assert_eq!(add["count"], node!({"kind":"Constant","args":1}));
    }
}

#[test]
fn whose_turn_and_who_played_the_creature_are_explicit() {
    let a = read(
        "Blightwing Bandit",
        "Creature — Faerie Rogue",
        "{3}{B}",
        "Flying, deathtouch\nWhenever you cast your first spell during each opponent's turn, look at the top card of that player's library, then exile it face down. You may play that card for as long as it remains exiled, and mana of any type can be spent to cast it.",
    );
    let look = only(&a, "LookAt");
    assert_eq!(look["player"]["kind"], "AbilityController");
    assert_eq!(look["objects"], only(&a, "Move")["objects"]);
    assert_eq!(
        only(look, "Players")["players"],
        node!({"kind":"One","args":{"kind":"Active"}})
    );
    let b = read(
        "Uphill Battle",
        "Enchantment",
        "{2}{R}",
        "Creatures played by your opponents enter tapped.",
    );
    let played = only(&b, "AnyOf");
    assert_eq!(
        only(played, "Cast")["by"],
        only(played, "PlayedAsLand")["by"]
    );
    assert_eq!(only(played, "PlayedAsLand")["by"]["kind"], "OpponentsOf");
}

#[test]
fn costs_and_draw_counts_follow_the_player_who_performed_them() {
    let a = read(
        "Three Dog, Galaxy News DJ",
        "Legendary Creature — Human Bard",
        "{1}{R}{W}",
        "Whenever you attack, you may pay {2} and sacrifice an Aura attached to Three Dog. When you sacrifice an Aura this way, for each other attacking creature you control, create a token that's a copy of that Aura attached to that creature.",
    );
    let pay = only(&a, "PayCost");
    assert_eq!(pay["optional"], true);
    let parts = &pay["cost"]["parts"];
    assert!(parts[0].get("Mana").is_some());
    let sacrifice = &parts[1]["Sacrifice"];
    assert_eq!(sacrifice["choose"]["Exactly"]["args"], 1);
    assert_eq!(
        only(sacrifice, "ControlledBy")["args"]["kind"],
        "AbilityController"
    );
    let trigger = only(&a, "ReflexiveTrigger");
    let card = only(trigger, "CostObjects");
    assert_eq!(card["component"], node!([1]));
    assert_eq!(card["payment"]["Resolution"], trigger["performed"]);
    assert_eq!(card["phase"], "Before");
    let draw = read(
        "Cut a Deal",
        "Sorcery",
        "{2}{W}",
        "Each opponent draws a card, then you draw a card for each opponent who drew a card this way.",
    );
    let opponents = only(&draw, "CountPlayers");
    only(opponents, "OpponentsOf");
    assert_eq!(
        only(opponents, "MovedBy")["player"],
        node!({"kind":"Bound","args":0})
    );
}

#[test]
fn the_cast_and_the_hand_return_both_have_failure_outcomes() {
    let path = read(
        "Descendants' Path",
        "Enchantment",
        "{2}{G}",
        "At the beginning of your upkeep, reveal the top card of your library. If it's a creature card that shares a creature type with a creature you control, you may cast it without paying its mana cost. If you don't cast it, put it on the bottom of your library.",
    );
    let branches = found(&path, "If");
    assert_eq!(branches.len(), 2);
    assert_eq!(
        only(&branches[0]["otherwise"], "Move"),
        only(&branches[1]["then"], "Move")
    );
    for (a, stat) in [
        (
            read(
                "Foul Renewal",
                "Instant",
                "{3}{B}",
                "Return target creature card from your graveyard to your hand. Target creature gets -X/-X until end of turn, where X is the toughness of the card returned this way.",
            ),
            "Toughness",
        ),
        (
            read(
                "Morgue Burst",
                "Sorcery",
                "{4}{B}{R}",
                "Return target creature card from your graveyard to your hand. Morgue Burst deals damage to any target equal to the power of the card returned this way.",
            ),
            "Power",
        ),
    ] {
        let branch = only(&a, "If");
        let movement = only(&branch["condition"], "TransitionWhere");
        assert_eq!(movement["to"], "Hand");
        let values = found(&branch["then"], "ObjectProperty");
        assert!(!values.is_empty());
        for value in values {
            assert_eq!(value["property"], stat);
            let result = only(value, "Result");
            assert_eq!(result["phase"], "Before");
            assert_eq!(result["result"], movement["result"]);
        }
    }
}

#[test]
fn other_creature_excludes_self_damage_without_suppressing_the_trigger() {
    for a in [
        read(
            "Venomous Fangs",
            "Enchantment — Aura",
            "{2}{G}",
            "Enchant creature\nWhenever enchanted creature deals damage to a creature, destroy the other creature.",
        ),
        read(
            "Charisma",
            "Enchantment — Aura",
            "{U}{U}{U}",
            "Enchant creature\nWhenever enchanted creature deals damage to a creature, gain control of the other creature for as long as this Aura remains on the battlefield.",
        ),
        read(
            "Greven il-Vec",
            "Vanguard",
            "",
            "Whenever a creature you control deals damage to a creature, destroy the other creature. It can't be regenerated.",
        ),
    ] {
        let trigger = only(&a, "Triggered");
        assert_eq!(trigger["event"]["Damage"]["subject"], "Source");
        let different = only(&trigger["body"], "Difference");
        assert_eq!(only(&different["objects"], "Damage"), &node!("Recipient"));
        assert_eq!(different["excluding"]["args"]["kind"], "EventSubject");
    }
}

#[test]
fn conditional_counter_placements_share_one_event() {
    let a = read(
        "Forge of Heroes",
        "Land",
        "",
        "{T}: Add {C}.\n{T}: Choose target commander that entered this turn. Put a +1/+1 counter on it if it's a creature and a loyalty counter on it if it's a planeswalker.",
    );
    let placements = &only(&a, "PutCounters")["placements"];
    assert_eq!(placements.as_array().unwrap().len(), 2);
    for (i, ty) in ["Creature", "Planeswalker"].iter().enumerate() {
        let matches = only(&placements[i], "Matching");
        assert_eq!(only(matches, "CardType"), &node!(ty));
        assert_eq!(only(matches, "Target")["slot"], 0);
    }
}

#[test]
fn the_assignment_uses_actual_arrivals_and_one_chooser() {
    let a = read(
        "Dack Fayden, Helping Hand",
        "Legendary Creature — Human Advisor",
        "{4}{W}{W}",
        "When Dack Fayden enters, reveal cards from the top of your library until you reveal X creature cards, where X is the number of opponents you have. Put those creature cards onto the battlefield, then shuffle. They're goaded for the rest of the game. For each of those permanents, choose a different opponent. Each opponent gains control of the permanent for which they were chosen.",
    );
    let assignment = only(&a, "CreateContinuousEffect");
    let objects = only(&assignment["affected"], "TransitionWhere");
    assert_eq!(objects["to"], "Battlefield");
    assert_eq!(objects, only(only(&a, "KeywordEach"), "TransitionWhere"));
    let control = only(assignment, "AssignDistinctControllers");
    assert_eq!(control["chooser"]["kind"], "AbilityController");
    assert_eq!(control["players"]["kind"], "OpponentsOf");
}

#[test]
fn signed_tripling_and_shadow_distinguish_the_printed_operations() {
    let stats = read(
        "Tifa's Limit Break",
        "Instant",
        "{G}",
        "Tiered (Choose one additional cost.)\n• Somersault — {0} — Target creature gets +2/+2 until end of turn.\n• Meteor Strikes — {2} — Double target creature's power and toughness until end of turn.\n• Final Heaven — {6}{G} — Triple target creature's power and toughness until end of turn.",
    );
    only(&stats, "DoubleStats");
    only(&stats, "TriplePowerAndToughness");
    let blocker = read(
        "Heartwood Dryad",
        "Creature — Dryad",
        "{1}{G}",
        "This creature can block creatures with shadow as though it had shadow.",
    );
    let attacker = read(
        "Aetherflame Wall",
        "Creature — Wall",
        "{1}{R}",
        "Defender\nThis creature can block creatures with shadow as though they didn't have shadow.\n{R}: This creature gets +1/+0 until end of turn.",
    );
    assert_eq!(only(&blocker, "BlocksAsThoughHas")["evasion"], "Shadow");
    assert_eq!(only(&attacker, "BlocksDespite")["evasion"], "Shadow");
}

#[test]
fn a_graveyard_trigger_returns_its_source_on_a_roll_of_one() {
    let a = read(
        "Arden Angel",
        "Creature — Angel",
        "{4}{W}{W}",
        "Flying\nAt the beginning of your upkeep, if Arden Angel is in your graveyard, roll a four-sided die. If the result is 1, return Arden Angel from your graveyard to the battlefield.",
    );
    assert_eq!(only(&a, "Scoped")["zones"], node!(["Graveyard"]));
    let trigger = only(&a, "Triggered");
    assert_eq!(
        trigger["intervening_if"]["args"]["object"]["kind"],
        "Source"
    );
    assert_eq!(only(trigger, "RollDie")["sides"], 4);
    let branch = only(trigger, "If");
    assert_eq!(only(&branch["condition"], "DieResult"), &node!(0));
    assert_eq!(
        branch["condition"]["args"]["test"]["args"]["value"],
        node!({"kind":"Constant","args":1})
    );
    assert_eq!(
        only(&branch["then"], "Move")["objects"]["args"]["kind"],
        "Source"
    );
}
