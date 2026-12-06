use std::collections::VecDeque;

use burn::{
    Tensor,
    nn::loss::{MseLoss, Reduction},
    optim::{AdamConfig, GradientsParams, ModuleOptimizer},
    tensor::{Device, TensorData},
};
use rand::seq::IteratorRandom;

use crate::{
    blackjack::{Action, game::Game},
    player::{Player, PlayerView},
    rl::{encoding::encode_state, model::Model},
};

pub struct SampleBatch {
    board_batch_tensor: Tensor<2>,
    action_batch_tensor: Tensor<2>,
    result_batch_tensor: Tensor<2>,
}

pub struct Trainer {
    pub model: Model,
    device: Device,
    history: VecDeque<(Vec<f32>, Action, f32)>,
    current_epsilon: f32,
    current_game_moves_ungraded: Vec<(Vec<f32>, Action)>,
    history_length: usize,
    batch_size: usize,
    optimizer: ModuleOptimizer,
}

impl Player for Trainer {
    fn ask_user(&mut self, view: &PlayerView<'_>) -> Action {
        //epsilon here is wrong
        self.pick_move_or_random(self.current_epsilon, view)
    }
}

impl Trainer {
    pub fn new(device: Device) -> Self {
        Self {
            model: Model::new(&device),
            device,
            history: VecDeque::with_capacity(5000),
            current_epsilon: 0.,
            current_game_moves_ungraded: Vec::with_capacity(3),
            history_length: 5000,
            batch_size: 128,
            optimizer: AdamConfig::new().init(),
        }
    }

    pub fn train(&mut self, iterations: i32, epsilon_function: fn(i32) -> f32, progress_function: fn(i32)) {
        //warm up history
        while self.history.len() < 1000 {
            let game_result = self.play_one_game();
            self.grade_and_store(game_result);
        }

        let mut i = 0;
        while i < iterations {
            let game_result = self.play_one_game();
            self.grade_and_store(game_result);
            self.train_step();

            //update epsilon
            if i % 1000 == 0 {
                self.current_epsilon = epsilon_function(i);
            }

            if i % (iterations / 100) == 0 {
                progress_function(i * 100 / iterations)
            }

            i += 1;
        }
    }

    fn pick_move_or_random(&mut self, epsilon: f32, player_view: &PlayerView) -> Action {
        let game_view_vec = encode_state(player_view);
        let result = if epsilon > rand::random_range(0.0..=1.0) {
            *player_view.legal_moves.iter().choose(&mut rand::rng()).unwrap()
        } else {
            self.model.pick_move(&game_view_vec, &player_view.legal_moves)
        };

        //store so we can grade and train later
        self.current_game_moves_ungraded.push((game_view_vec, result));

        result
    }

    fn play_one_game(&mut self) -> f32 {
        let mut game = Game::new();

        //this should call model.valid?
        game.game_loop(self)
    }

    fn grade_and_store(&mut self, grade: f32) {
        for (game_view, action) in self.current_game_moves_ungraded.drain(..) {
            if self.history.len() == self.history_length {
                self.history.pop_front();
            }

            self.history.push_back((game_view, action, grade));
        }
    }

    fn smaple_batch(&self) -> SampleBatch {
        let mut boards = Vec::new();
        let mut actions = Vec::new();
        let mut results = Vec::new();

        let indices = rand::seq::index::sample(&mut rand::rng(), self.history.len(), self.batch_size);

        for i in indices {
            let (board, action, result) = &self.history[i];

            boards.extend_from_slice(board);

            let mut action_vec = vec![0.; Action::ALL.len()];
            *action_vec.get_mut(*action as usize).unwrap() += 1.;

            actions.append(&mut action_vec);

            results.push(*result);
        }

        SampleBatch {
            board_batch_tensor: Tensor::<2>::from_data(TensorData::new(boards, [self.batch_size, 28]), &self.device),
            action_batch_tensor: Tensor::<2>::from_data(
                TensorData::new(actions, [self.batch_size, Action::ALL.len()]),
                &self.device,
            ),
            result_batch_tensor: Tensor::<2>::from_data(TensorData::new(results, [self.batch_size, 1]), &self.device),
        }
    }

    fn train_step(&mut self) {
        let batch = self.smaple_batch();

        let results = self.model.forward(batch.board_batch_tensor);

        let chosen_scores = (results * batch.action_batch_tensor).sum_dim(1);

        let mse_loss = MseLoss::new().forward(chosen_scores, batch.result_batch_tensor, Reduction::Auto);

        let grads = GradientsParams::from_grads(mse_loss.backward(), &self.model);
        self.model = self.optimizer.step(0.001, self.model.clone(), grads)
    }
}
