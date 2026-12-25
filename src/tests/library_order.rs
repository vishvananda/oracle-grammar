//! CR 401.4 supplies the default ordering player. An explicit instruction to
//! order someone else's cards can give that choice to the ability controller.
use super::*;

const MISINFORMATION: &str = "Put up to three target cards from an opponent's graveyard on top of their library in any order.";

fn library(frame: &mut Value) -> &mut Value {
    &mut frame[0]["args"]["body"]["instructions"][0]["args"]["operation"]["args"]["destination"]["Library"]
}

#[test]
fn explicit_order_preserves_the_controller_and_the_graveyard_owner() {
    for (text, ty, slot) in [
        (MISINFORMATION, "Instant", 0),
        (
            "Put any number of target artifact cards from target player's graveyard on top of their library in any order.",
            "Sorcery",
            1,
        ),
        (
            "{1}, {T}, Sacrifice this artifact: Put up to four target basic land cards from a player's graveyard on top of their library in any order. That player draws a card at the beginning of the next turn's upkeep.",
            "Artifact",
            0,
        ),
    ] {
        let mut frame = compositional(text);
        assert_eq!(
            library(&mut frame)["order"],
            node!({"By":{"kind":"AbilityController"}})
        );
        let mut moves = vec![];
        visit(&frame, "Move", &mut moves);
        assert_eq!(moves[0]["objects"], node!({"kind":"Targets","args":slot}));
        assert!(
            engine()
                .renders_to("Context example", &frame, text)
                .unwrap()
        );
        printed_types(&frame, &[ty]);
        if ty == "Artifact" {
            let mut draws = vec![];
            visit(&frame, "Draw", &mut draws);
            assert_eq!(
                draws[0]["players"]["args"],
                node!({"kind":"OwnerOf","args":{"kind":"Target","args":{"slot":0,"index":0}}})
            );
        }
    }
    let mut own = compositional(
        "Put two target creature cards from your graveyard on top of your library in any order.",
    );
    assert_eq!(library(&mut own)["order"], "DestinationDefault");
}

#[test]
fn order_uses_current_operands_and_needs_a_bound_player() {
    let mut frame = compositional(MISINFORMATION);
    frame[0]["args"]["announcement"]["targets"][0]["count"]["UpTo"]["args"] = node!(2);
    library(&mut frame)["position"] = node!("Bottom");
    let printed = printed_types(&frame, &["Instant"]);
    assert!(
        printed.contains("up to two") && printed.contains("on the bottom"),
        "{printed}"
    );

    let mut frame = compositional(MISINFORMATION);
    library(&mut frame)["order"]["By"] = node!({"kind":"Active"});
    validate_abilities(&frame).unwrap();
    assert!(
        !engine()
            .renders_to("Context example", &frame, MISINFORMATION)
            .unwrap()
    );
    library(&mut frame)["order"]["By"] = node!({"kind":"Target","args":{"slot":7,"index":0}});
    assert!(validate_abilities(&frame).is_err());

    let mut frame = compositional(MISINFORMATION);
    for position in ["Shuffled", "BottomRandom"] {
        library(&mut frame)["position"] = node!(position);
        assert!(
            validate_abilities(&frame)
                .unwrap_err()
                .contains("random library order")
        );
    }
}
