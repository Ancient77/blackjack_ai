use crate::{
    blackjack::Action,
    player::{Player, PlayerView},
};
use std::io;
pub struct CommandLinePlayer;

impl Player for CommandLinePlayer {
    fn ask_user(&mut self, view: &PlayerView) -> Action {
        println!("Dealer Hand: {:?}", view.dealer_hand);
        println!("Your Hand: {:?}", view.current_hand);

        println!("Legal Actions: {:?}", view.legal_moves);

        let mut input = String::new();

        // 4. Read from standard input into the string
        io::stdin().read_line(&mut input).expect("Failed to read line");

        view.legal_moves[input.trim().parse::<usize>().expect("Couldnt Parse String")]
    }
}
