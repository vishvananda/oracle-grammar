//! What happened, who acted, and which objects a later instruction can use.
use super::reported_reader_corrections::found;
use super::{Value, compositional, node};

fn checks_result(steps: &Value, effect: &Value) {
    assert_eq!(effect["kind"], "Effect");
    assert_eq!(steps[1]["kind"], "If");
    assert_eq!(
        steps[1]["args"]["condition"],
        node!({"kind":"Compare","args":{
            "left":{"kind":"Performed","args":effect["args"]["result"]},
            "test":{"kind":"Compare","args":{"comparison":"Greater","value":{"kind":"Constant","args":0}}}
        }})
    );
    assert!(found(steps, "PayCost").is_empty());
}

#[test]
fn destruction_is_optional_but_life_depends_on_success_even_after_redirection() {
    let frame = compositional(
        "When this creature enters, you may destroy another target creature. If a creature is destroyed this way, you gain life equal to its toughness.",
    );
    let steps = &frame[0]["args"]["body"]["instructions"];
    assert_eq!(steps[0]["kind"], "Optional");
    assert_eq!(steps[0]["args"]["decider"]["kind"], "AbilityController");
    let effect = &steps[0]["args"]["body"]["instructions"][0];
    checks_result(steps, effect);
    let destroy = &effect["args"]["operation"];
    assert_eq!(destroy["kind"], "Destroy");
    let stat = found(&steps[1], "ObjectProperty")[0];
    assert_eq!(stat["information"], "CurrentOrLastKnown");
    assert_eq!(stat["property"], "Toughness");
    assert_eq!(stat["object"], destroy["args"]["objects"]["args"]);

    let choice = compositional(
        "Whenever this creature attacks and isn't blocked, you may destroy target artifact defending player controls. If you do, this creature assigns no combat damage this turn.",
    );
    assert_eq!(found(&choice, "PaymentChosen").len(), 1);
    assert!(found(&choice, "Performed").is_empty());
}

#[test]
fn only_the_countered_spells_controller_gets_the_offer() {
    let frame = compositional(
        "Counter target spell. If that spell is countered this way, its controller may put a creature card from their hand onto the battlefield.",
    );
    let steps = &frame[0]["args"]["body"]["instructions"];
    checks_result(steps, &steps[0]);
    let counter = &steps[0]["args"]["operation"];
    assert_eq!(counter["kind"], "Counter");
    let offer = &steps[1]["args"]["then"]["instructions"][0];
    assert_eq!(offer["kind"], "Optional");
    let who = &offer["args"]["decider"];
    assert_eq!(who["kind"], "ControllerOf");
    assert_eq!(who["args"], counter["args"]["objects"]["args"]);
    let choose = found(offer, "ChooseObjects")[0];
    assert_eq!(&choose["player"], who);
    assert_eq!(
        &choose["objects"]["args"]["scope"]["Players"]["players"]["args"],
        who
    );
    let put = found(offer, "Move")[0];
    assert_eq!(
        &put["destination"]["Battlefield"]["controller"]["Player"],
        who
    );
}
