use blackjack_ai::{blackjack::game::Game, player::command_line_user::CommandLineUser};
fn main() {
    let mut player = CommandLineUser;
    let _score = Game::new().game_loop(&mut player);
}
