//! Decode legacy entry flags at the source boundary.
use super::*;

pub(super) fn entry_from_source(flags: &[Operand]) -> EntrySpec {
    let mut entry = EntrySpec::default();
    let mut destination = Destination::OwnersBattlefield;
    let mut hidden = false;
    // Countered into exile with counters and a granted ability, as on Delay.
    if let [Operand::Number(amount), kind, Operand::List(effects)] = flags
        && let Some(kind) = crate::semantics::counter_kind(kind)
    {
        entry.counters.push((kind, amount.clone()));
        for effect in effects {
            entry_flag(effect, &mut destination, &mut entry, &mut hidden);
        }
        return entry;
    }
    for flag in flags {
        entry_flag(flag, &mut destination, &mut entry, &mut hidden);
    }
    if hidden
        && !entry
            .states
            .iter()
            .any(|state| matches!(state, EntryState::FaceDown))
    {
        entry.states.push(EntryState::FaceDown);
    }
    entry
}

fn descriptor(operand: &Operand) -> Option<(&str, &str, &[Operand])> {
    match operand {
        Operand::Vocabulary { family, form } => Some((family, form, &[])),
        Operand::Term {
            family,
            form,
            operands,
        } => Some((family, form, operands)),
        Operand::Form(named) => Some((&named.source_type, &named.form, &named.operands)),
        _ => None,
    }
}

fn entry_flag(
    flag: &Operand,
    destination: &mut Destination,
    entry: &mut EntrySpec,
    hidden: &mut bool,
) {
    if let Operand::List(flags) = flag {
        for flag in flags {
            entry_flag(flag, destination, entry, hidden);
        }
        return;
    }
    let Some((family, form, args)) = descriptor(flag) else {
        entry.states.push(EntryState::Draft {
            name: "MovementEntry::Unclassified".into(),
            operands: vec![flag.clone()],
        });
        return;
    };
    if family == "CounterType"
        && let Some(kind) = crate::semantics::counter_kind(flag)
    {
        entry.counters.push((kind, Expr::Constant(1)));
        return;
    }
    match (family, form, args) {
        ("EnterFlag", "EntersNormally", []) => {}
        ("EnterFlag", "EntersTapped", []) => entry.tapped = true,
        ("EnterFlag", "EntersUnderPlayersControl", [Operand::Player(player)]) => {
            *destination = Destination::Battlefield(player.clone());
            entry.controller = Some(EntryController::Player(player.clone()));
        }
        ("EnterFlag", "EntersUnderAPlayersControl", [Operand::Players(players)]) => {
            *destination = Destination::Battlefield(PlayerRef::OneOf(Box::new(players.clone())));
            entry.controller = Some(EntryController::Player(PlayerRef::OneOf(Box::new(
                players.clone(),
            ))));
        }
        ("EnterFlag", "EntersUnderOwnersControl", []) => {
            *destination = Destination::OwnersBattlefield;
            entry.controller = Some(EntryController::Owner);
        }
        ("EnterFlag", "EntersAttachedToPermanent", [Operand::Object(host)]) => {
            entry.states.push(EntryState::AttachedTo(host.clone()))
        }
        ("EnterFlag", "EntersAttachedToAPermanent", [Operand::Objects(objects)]) => entry
            .states
            .push(EntryState::AttachedToChosen(ObjectFilter::InSet(Box::new(
                objects.clone(),
            )))),
        ("EnterFlag", "EntersAttachedToPlayer", [Operand::Player(player)]) => entry
            .states
            .push(EntryState::AttachedToPlayer(player.clone())),
        ("EnterFlag", "EntersWithACounter", [kind]) => match crate::semantics::counter_kind(kind) {
            Some(kind) => entry.counters.push((kind, Expr::Constant(1))),
            None => entry.states.push(crate::semantics::reduce_entry_flag(
                format!("{family}::{form}"),
                args.to_vec(),
            )),
        },
        ("EnterFlag", "EntersWithNumberCounters", [Operand::Number(amount), kind]) => {
            match crate::semantics::counter_kind(kind) {
                Some(kind) => entry.counters.push((kind, amount.clone())),
                None => entry.states.push(crate::semantics::reduce_entry_flag(
                    format!("{family}::{form}"),
                    args.to_vec(),
                )),
            }
        }
        ("EnterFlag", "EntersTransformed" | "EntersConverted", []) => {
            entry.states.push(EntryState::Transformed)
        }
        ("EnterFlag", "EntersFaceDown", []) => entry.states.push(EntryState::FaceDown),
        ("EntryState", "FaceDown", []) => entry.states.push(EntryState::FaceDown),
        ("ExiledCardEffect", "AddAbility", [Operand::Ability(ability)]) => {
            entry
                .states
                .push(EntryState::Changes(vec![Change::GrantAbility(
                    ability.clone(),
                )]));
        }
        ("EnterFlag", "EntersFlipped", []) => entry.states.push(EntryState::Flipped),
        ("EnterFlag", "EntersAttacking", []) => entry.states.push(EntryState::Attacking {
            player: None,
            or_planeswalker: false,
        }),
        ("EnterFlag", "EntersAttackingPlayer", [Operand::Player(player)]) => {
            entry.states.push(EntryState::Attacking {
                player: Some(player.clone()),
                or_planeswalker: false,
            })
        }
        (
            "EnterFlag",
            "EntersAttackingPlayerOrPlaneswalkerControlledBy",
            [Operand::Player(player)],
        ) => entry.states.push(EntryState::Attacking {
            player: Some(player.clone()),
            or_planeswalker: true,
        }),
        ("EnterFlag", "EntersBlockingAttacker", [Operand::Object(host)]) => {
            entry.states.push(EntryState::Blocking(host.clone()))
        }
        ("ExileFlag", "ExilesIntoShuffledFaceDownPile", []) => {
            *hidden = true;
            entry.states.push(EntryState::ExilePile { shuffled: true });
        }
        ("ExileFlag", "FaceDownPile" | "ExilesIntoFaceDownPile", []) => {
            *hidden = true;
            entry.states.push(EntryState::ExilePile { shuffled: false });
        }
        ("ExileFlag", "FaceUpPile" | "ExilesIntoFaceUpPile", []) => {
            entry.states.push(EntryState::ExilePile { shuffled: false })
        }
        ("ExileFlag", "ExilesFaceDown", []) => *hidden = true,
        ("ExileFlag", "ExilesFaceUp", []) => *hidden = false,
        _ => entry.states.push(crate::semantics::reduce_entry_flag(
            format!("{family}::{form}"),
            args.to_vec(),
        )),
    }
}
