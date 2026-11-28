//! Physical card actions and the facts their execution supplies.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum PhysicalAction {
    /// Physically flip the card representing this object. The receipt records
    /// full turnovers, landing orientation, and the objects touched or landed on.
    FlipCard {
        card: ObjectRef,
        minimum_height: PhysicalDistance,
        surface: Option<PhysicalSurface>,
    },
    /// The receipt identifies the fragments of this exact card after tearing.
    TearCard { card: ObjectRef },
    /// Throw all fragments from the identified tear in one toss. Measure the
    /// distance horizontally. The receipt records which objects any fragment
    /// touched.
    ThrowPieces {
        pieces: ResultId,
        minimum_distance: PhysicalDistance,
        surface: PhysicalSurface,
    },
    /// Remove those physical fragments from the game. Fragments aren't cards
    /// that could be moved to exile and later recovered by card effects.
    RemovePiecesFromGame { pieces: ResultId },
    /// Throw the card representing this object. Measure distance horizontally.
    /// The receipt retains all contacts, including those made in flight.
    ThrowCard {
        card: ObjectRef,
        minimum_distance: PhysicalDistance,
        surface: PhysicalSurface,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum PhysicalDistance {
    Feet(Expr),
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum PhysicalSurface {
    Battlefield,
    PlayingArea,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum PhysicalFlipTest {
    /// Count complete 360° turnovers during the flip.
    FullTurnsAtLeast(u32),
    LandedFaceUp,
    LandedFaceDown,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum PhysicalContact {
    Touches,
    LandsOn,
}
