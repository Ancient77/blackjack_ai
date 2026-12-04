pub mod card;
mod card_source;
pub mod game;
mod game_config;
pub mod hand;

// Even money not implemented
// Aces can be 11 or 1 in the same Hand
// Deck is infinite

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    Hit,
    Stand,
    DoubleDown,
    Split,
    Surrender,
    Insurance,
}
