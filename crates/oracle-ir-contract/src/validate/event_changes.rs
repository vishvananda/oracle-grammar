//! A replacement changes something about to happen, so the change must be one that event can
//! have: a coin flip has no destination, and a creature's death rolls no dice.
use super::*;

const ENTER: u32 = 1;
const MOVE: u32 = 1 << 1;
const DISCARD: u32 = 1 << 2;
const DAMAGE: u32 = 1 << 3;
const COUNTERS: u32 = 1 << 4;
const MANA: u32 = 1 << 5;
const TOKENS: u32 = 1 << 6;
const DICE: u32 = 1 << 7;
const COIN: u32 = 1 << 8;
const COPY: u32 = 1 << 9;
const SEARCH: u32 = 1 << 10;
const ADAPT: u32 = 1 << 11;
/// A player's own quantity: life, cards, energy.
const AMOUNT: u32 = 1 << 12;
/// An event with nothing to change but whether and how often it happens.
const PLAIN: u32 = 1 << 13;
const ANY: u32 = u32::MAX;

/// What kinds of event this one may turn out to be.
pub(super) fn kinds(event: &ReplacementEvent) -> u32 {
    match event {
        ReplacementEvent::Enter { .. } | ReplacementEvent::PutOntoBattlefield { .. } => ENTER,
        ReplacementEvent::ZoneChange { .. } | ReplacementEvent::Countered { .. } => MOVE,
        ReplacementEvent::Discard { .. } => DISCARD,
        ReplacementEvent::Damage(_) => DAMAGE,
        ReplacementEvent::Counters { .. } => COUNTERS,
        ReplacementEvent::ProduceMana { .. } | ReplacementEvent::ProduceColor { .. } => MANA,
        ReplacementEvent::Tokens { .. } => TOKENS,
        ReplacementEvent::CopySpell { .. } => COPY,
        ReplacementEvent::DrawCausedBy { .. } => PLAIN,
        ReplacementEvent::Player { event, .. } => player_kind(*event),
        ReplacementEvent::Object { event, .. } => match event {
            ReplacedObjectEvent::LeavesBattlefield => MOVE,
            ReplacedObjectEvent::Adapts => ADAPT,
            _ => PLAIN,
        },
        ReplacementEvent::Either(events) => events.iter().fold(0, |all, event| all | kinds(event)),
        ReplacementEvent::EachPoint(event)
        | ReplacementEvent::FirstEachTurn(event)
        | ReplacementEvent::Measured { event, .. }
        | ReplacementEvent::Caused { event, .. } => kinds(event),
        // A reviewed row names its event only by its own words.
        ReplacementEvent::Primitive { .. } => 0,
    }
}

fn player_kind(event: ReplacedPlayerEvent) -> u32 {
    use ReplacedPlayerEvent as Event;
    match event {
        Event::RollDice | Event::RollD6 | Event::RollPlanarDie => DICE,
        Event::FlipCoin => COIN,
        Event::SearchLibrary => SEARCH,
        Event::DrawCards
        | Event::GainLife
        | Event::GainLifeByEffect
        | Event::LoseLife
        | Event::PayLife
        | Event::ReduceLifeTotal
        | Event::GetEnergy
        | Event::Mill
        | Event::Scry
        | Event::EmpowerJace => AMOUNT,
        _ => PLAIN,
    }
}

/// The kinds of event a change can be made to.
fn changed_kinds(change: &EventChange) -> u32 {
    match change {
        EventChange::Cancel | EventChange::Then(_) | EventChange::Repeats(_) => ANY,
        EventChange::SetTapped(_) | EventChange::SetController(_) | EventChange::Entry(_) => {
            ENTER | TOKENS
        }
        EventChange::PhysicalEntry { .. } => ENTER,
        EventChange::AddCounters { .. } => ENTER | MOVE | DISCARD | TOKENS,
        EventChange::SetDestination(_) | EventChange::SetShuffledLibraryDestination(_) => {
            ENTER | MOVE | DISCARD
        }
        EventChange::PreventDamage(_)
        | EventChange::RedirectDamage { .. }
        | EventChange::DamageAsInfect
        | EventChange::LeaveLoyalty(_) => DAMAGE,
        EventChange::SetAmount(_) => DAMAGE | COUNTERS | MANA | TOKENS | AMOUNT,
        EventChange::AddMana(_)
        | EventChange::ReplaceMana { .. }
        | EventChange::ReplaceManaChoices(_) => MANA,
        EventChange::ReplaceTokens { .. } => TOKENS,
        EventChange::RollExtraDie(_) | EventChange::ExchangeDieResult { .. } => DICE,
        EventChange::FlipExtraCoin => COIN,
        EventChange::SearchTop(_) => SEARCH,
        EventChange::AddCopy { .. } => COPY,
        EventChange::IgnoreCounters(_) => ADAPT,
    }
}

/// Every event the replacement applies to must be able to change this way.
pub(super) fn fits(change: &EventChange, pending: u32) -> Result {
    if pending & !changed_kinds(change) != 0 {
        return Err("this change does not fit the event it replaces".into());
    }
    Ok(())
}
