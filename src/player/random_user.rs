use crate::{
    blackjack::Action,
    player::{Player, PlayerView},
};
use rand::seq::IteratorRandom;

#[derive(Default)]
pub struct RandomUser {}

impl Player for RandomUser {
    fn ask_user(&mut self, view: &PlayerView) -> Action {
        *view
            .legal_moves
            .iter()
            .choose(&mut rand::rng())
            .unwrap()
    }
}
