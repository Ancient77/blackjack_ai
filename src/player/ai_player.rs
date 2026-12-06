use crate::{
    blackjack::Action,
    player::{Player, PlayerView},
    rl::{encoding::encode_state, model::Model},
};

pub struct AiPlayer {
    pub model: Model,
}

impl Player for AiPlayer {
    fn ask_user(&mut self, view: &PlayerView<'_>) -> Action {
        self.model.pick_move(&encode_state(view), &view.legal_moves)
    }
}
