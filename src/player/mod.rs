pub mod ai_player;
pub mod command_line_player;
pub mod random_player;
#[cfg(test)]
pub mod test_player;

use crate::blackjack::{
    Action,
    hand::{Hand, PlayerHand},
};

pub struct PlayerView<'a> {
    pub current_hand: &'a PlayerHand,
    pub dealer_hand: &'a Hand,
    pub legal_moves: Vec<Action>,
    pub insurance_taken: bool,
}

pub trait Player {
    fn ask_user(&mut self, view: &PlayerView<'_>) -> Action;
}
