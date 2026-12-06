use std::any::type_name;

use crate::{blackjack::game::Game, player::Player};

pub struct Evaluator<P: Player> {
    player: P,
    game_results: Vec<f32>,
}

impl<P: Player> Evaluator<P> {
    pub fn new(player: P) -> Self {
        Self {
            player,
            game_results: Vec::new(),
        }
    }

    pub fn play_games(&mut self, mut iterations: usize) {
        self.game_results.reserve(iterations);

        while iterations > 0 {
            let result = Game::new().game_loop(&mut self.player);
            self.game_results.push(result);
            iterations -= 1;
        }
    }

    pub fn evaluate(&self) -> String {
        "Evaluation for Player: ".to_owned()
            + (type_name::<P>().split("::").last().unwrap())
            + "\n"
            + "Played "
            + &self.game_results.len().to_string()
            + " Games\n"
            + "Average score: "
            + &(self.game_results.iter().sum::<f32>() / self.game_results.len() as f32).to_string()
            + "\n"
            + "Standard deviation: "
            //+ &self.calc_standard_deviation().to_string()
    }

    fn calc_standard_deviation(&self) -> i32 {
        todo!()
    }
}
