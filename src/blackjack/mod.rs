pub mod card;
mod card_source;
pub mod game;
mod game_config;
pub mod hand;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    Hit,
    Stand,
    DoubleDown,
    Split,
    Surrender,
    Insurance,
}

impl Action {
    pub const ALL: [Action; 6] = [
        Action::Hit,
        Action::Stand,
        Action::DoubleDown,
        Action::Split,
        Action::Surrender,
        Action::Insurance,
    ];
}
