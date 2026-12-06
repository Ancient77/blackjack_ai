use crate::{
    blackjack::Action,
    player::{Player, PlayerView},
};

#[derive(Default)]
pub struct TestPlayer {
    actions_to_do: Vec<Action>,
}

impl TestPlayer {
    pub fn new(mut actions_to_do: Vec<Action>) -> Self {
        actions_to_do.reverse();
        TestPlayer { actions_to_do }
    }

    pub fn is_done(&self) -> bool {
        self.actions_to_do.is_empty()
    }
}

impl Player for TestPlayer {
    fn ask_user(&mut self, view: &PlayerView) -> Action {
        let result = self.actions_to_do.pop().expect("TestUser: No actions left");

        if !view.legal_moves.contains(&result) {
            panic!("Player wanted to choose {:?}, but it was not offered", result)
        }

        result
    }
}
