use crate::{
    blackjack::Action,
    player::{Player, PlayerView},
};

pub struct Ai;

impl Player for Ai {
    fn ask_user(&mut self, _view: &PlayerView) -> Action {
        todo!()
    }
}
