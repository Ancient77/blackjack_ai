use blackjack_ai::{blackjack::game::Game, player::random_player::RandomPlayer};
use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;

fn criterion_benchmark(c: &mut Criterion) {
    c.bench_function("blackjack", |b| {
        let mut player = RandomPlayer {};
        b.iter(|| black_box(Game::new().game_loop(&mut player)))
    });
}

criterion_group!(benches, criterion_benchmark);
criterion_main!(benches);
