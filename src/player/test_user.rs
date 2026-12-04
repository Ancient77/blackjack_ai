use crate::{
    blackjack::{Action, game::Game},
    player::Player,
};

#[derive(Default)]
pub struct TestUser {
    actions_to_do: Vec<Action>,
}

impl TestUser {
    pub fn new(mut actions_to_do: Vec<Action>) -> Self {
        actions_to_do.reverse();
        TestUser { actions_to_do }
    }

    pub fn is_done(&self) -> bool {
        self.actions_to_do.is_empty()
    }
}

impl Player for TestUser {
    fn ask_user(&mut self, _game: &Game, legal_moves: &[Action]) -> Action {
        let result = self.actions_to_do.pop().expect("TestUser: No actions left");

        if !legal_moves.contains(&result) {
            panic!("Player wanted to choose {:?}, but it was not offered", result)
        }

        result
    }
}
