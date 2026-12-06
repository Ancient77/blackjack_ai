# Blackjack AI

Training a small neural network to learn Blackjack.

The game is written from scratch in Rust, the network uses [burn](https://burn.dev).
The network is not given any strategy. It should learn everything itself.

## Run

``cargo run --release``

Trains the network and evaluates it.

``cargo test``

A lot of the tests are for checking specific rules or edge cases.

## Status

Work in progress.

Average score per game (1,000,000 games each, 1 = one bet):

| Player         |  Score |
|----------------|-------:|
| Random         | -0.439 |
| Neural network | -0.176 |

Negative scores are expected, since on average you lose in blackjack.

TODO:
- improve model
- add card counting
- parallelize
- different kinds of blackjack rules (holecard, resplitting etc)

## License

Licensed under either of

 * Apache License, Version 2.0
   ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
 * MIT license
   ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.
