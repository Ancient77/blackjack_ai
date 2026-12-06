use blackjack_ai::{
    evaluator::Evaluator,
    player::{ai_player::AiPlayer, random_player::RandomPlayer},
    rl::trainer::Trainer,
};
use burn::{module::Module, tensor::Device};
fn main() {
    let device = Device::flex().autodiff();
    let mut trainer = Trainer::new(device);

    let epsilon_fn = |_| 0.05;
    let progress_fn = |i| println!("{i}% done");

    trainer.train(100_000, epsilon_fn, progress_fn);

    let mut evaluator_random = Evaluator::new(RandomPlayer::default());

    evaluator_random.play_games(1_000_000);

    println!("{}", evaluator_random.evaluate());

    let mut evaluator_model = Evaluator::new(AiPlayer { model: trainer.model.valid() });

    evaluator_model.play_games(1_000_000);

    println!("{}", evaluator_model.evaluate());
}
