use std::{cell::RefCell, rc::Rc};

use crate::{
    blackjack::{
        Action,
        card::Card,
        card_source::{CardSource, RandomDeck},
        game_config::{GameConfig, Soft17Rule},
        hand::{Hand, PlayerHand},
    },
    player::Player,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum HandResult {
    Bust,
    DealerBust,
    Win,
    DealerWin,
    Tie,
    BlackjackWin,
    Surrender,
}

impl HandResult {
    pub fn score(&self) -> f32 {
        match self {
            HandResult::Bust | HandResult::DealerWin => -1.0,
            HandResult::Tie => 0.0,
            HandResult::Surrender => -0.5,
            HandResult::Win | HandResult::DealerBust => 1.0,
            HandResult::BlackjackWin => 1.5,
        }
    }
}

pub struct Game {
    //TODO I don't like the card source or player ref. Maybe move to Generics?
    // Also then we can use Testuser.isDone() after every test
    card_source: Rc<RefCell<dyn CardSource>>,
    player: Rc<RefCell<dyn Player>>,
    pub dealer_hand: Hand,
    pub player_hands: Vec<PlayerHand>,
    insurance: bool,
    config: GameConfig,
}

impl Game {
    pub fn new(user: impl Player + 'static) -> Self {
        let mut deck = RandomDeck;
        Self {
            dealer_hand: Hand {
                cards: vec![deck.draw()],
            },
            player_hands: vec![PlayerHand {
                hand: Hand {
                    cards: vec![deck.draw(), deck.draw()],
                },
                doubled: false,
                from_split: false,
                surrendered: false,
            }],
            insurance: false,
            config: GameConfig::default(),
            card_source: Rc::new(RefCell::new(deck)),
            player: Rc::new(RefCell::new(user)),
        }
    }

    #[cfg(test)]
    fn with_deck(
        deck: impl CardSource + 'static,
        user: impl Player + 'static,
        dealer_hand: Hand,
        player_hands: Vec<PlayerHand>,
    ) -> Self {
        Self {
            dealer_hand,
            player_hands,
            insurance: false,
            config: GameConfig::default(),
            card_source: Rc::new(RefCell::new(deck)),
            player: Rc::new(RefCell::new(user)),
        }
    }
}

impl Game {
    pub fn game_loop(&mut self) -> f32 {
        self.player_loop();

        if !self.player_hands.iter().any(|h| h.surrendered) && !self.player_hands.iter().all(|h| h.hand.is_bust()) {
            self.dealer_loop();
        }

        self.calculate_outcome()
    }

    fn player_loop(&mut self) {
        let mut i = 0;
        while i < self.player_hands.len() {
            self.play_hand(i);

            //Short circuit on surrender
            if self.player_hands[i].surrendered {
                return;
            }

            i += 1;
        }
    }

    fn play_hand(&mut self, i: usize) {
        let mut next_split_hand = None;

        loop {
            if let Some(hand) = next_split_hand {
                self.player_hands.push(hand);
                next_split_hand = None;
            }

            let legal_moves = self.calc_legal_moves(i);

            if legal_moves == [Action::Stand] {
                return;
            }

            let action = self.player.borrow_mut().ask_user(self, &legal_moves);
            let player_hand = &mut self.player_hands[i];

            match action {
                Action::Hit => {
                    player_hand.hand.cards.push(self.card_source.borrow_mut().draw());
                }
                Action::Stand => return,
                Action::DoubleDown => {
                    player_hand.doubled = true;
                    player_hand.hand.cards.push(self.card_source.borrow_mut().draw());
                    return;
                }
                Action::Split => {
                    let moved_card = player_hand.hand.cards.pop().unwrap();
                    player_hand.from_split = true;
                    player_hand.hand.cards.push(self.card_source.borrow_mut().draw());
                    next_split_hand = Some(PlayerHand {
                        hand: Hand {
                            cards: vec![moved_card, self.card_source.borrow_mut().draw()],
                        },
                        doubled: player_hand.doubled,
                        from_split: true,
                        surrendered: false,
                    });
                }
                Action::Surrender => {
                    player_hand.surrendered = true;
                    return;
                }
                Action::Insurance => {
                    self.insurance = true;
                    self.dealer_hand.cards.push(self.card_source.borrow_mut().draw());
                    if self.dealer_hand.is_blackjack() {
                        return;
                    }
                }
            }
        }
    }

    fn calc_legal_moves(&self, i: usize) -> Vec<Action> {
        let player_hand = &self.player_hands[i];
        let is_first_decision = player_hand.hand.cards.len() == 2;
        let mut legal_moves = vec![Action::Stand];

        if is_first_decision
            && !player_hand.from_split
            && self.dealer_hand.cards.len() == 1
            && *self.dealer_hand.cards.first().unwrap() == Card::Ace
        {
            //dealer has only one card, insurance allowed
            legal_moves.push(Action::Insurance);
        }

        if player_hand.hand.calc_points_best_possible() < 21 {
            legal_moves.push(Action::Hit);
            if is_first_decision {
                legal_moves.push(Action::DoubleDown);
                if !player_hand.from_split {
                    legal_moves.push(Action::Surrender);
                }
                if player_hand.hand.cards[0].card_to_score_ace_as_var(11)
                    == player_hand.hand.cards[1].card_to_score_ace_as_var(11)
                {
                    legal_moves.push(Action::Split);
                }
            }
        }

        legal_moves
    }

    fn dealer_loop(&mut self) {
        //Hit until 17
        while (self.dealer_hand.calc_points_best_possible() < 17)
            || (self.config.action_on_17 == Soft17Rule::Hit && self.dealer_hand.is_soft_17())
        {
            self.dealer_hand.cards.push(self.card_source.borrow_mut().draw());
        }
    }

    fn calculate_outcome(&mut self) -> f32 {
        let mut i = 0;
        let mut running_total = 0.;

        while i < self.player_hands.len() {
            let hand_outcome = self.calculate_result_for_hand(i);
            running_total += hand_outcome.score() * if self.player_hands[i].doubled { 2.0 } else { 1.0 };
            i += 1;
        }

        if self.insurance {
            if self.dealer_hand.is_blackjack() {
                running_total += 1.0;
            } else {
                running_total += -0.5;
            }
        }

        running_total
    }

    fn calculate_result_for_hand(&mut self, i: usize) -> HandResult {
        if self.player_hands.iter().any(|c| c.surrendered) {
            return HandResult::Surrender;
        }

        //If you hit blackjack after a split, it's considered a regular 21
        if (self.player_hands[i].hand.is_blackjack() && !self.player_hands[i].from_split)
            && !self.dealer_hand.is_blackjack()
        {
            return HandResult::BlackjackWin;
        }

        if self.player_hands[i].hand.is_bust() {
            return HandResult::Bust;
        }

        if self.dealer_hand.is_bust() {
            return HandResult::DealerBust;
        }

        if self.dealer_hand.calc_points_best_possible() == self.player_hands[i].hand.calc_points_best_possible() {
            if (!self.player_hands[i].hand.is_blackjack() || self.player_hands[i].from_split)
                && self.dealer_hand.is_blackjack()
            {
                return HandResult::DealerWin;
            }

            return HandResult::Tie;
        }

        if self.dealer_hand.calc_points_best_possible() < self.player_hands[i].hand.calc_points_best_possible() {
            return HandResult::Win;
        }

        HandResult::DealerWin
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        blackjack::{card_source::FixedDeck, game_config::Soft17Rule},
        player::test_user::TestUser,
    };

    use super::*;

    fn single_hand(cards: Vec<Card>) -> Vec<PlayerHand> {
        vec![PlayerHand {
            hand: Hand { cards },
            doubled: false,
            from_split: false,
            surrendered: false,
        }]
    }

    #[test]
    fn dealer_bust() {
        let deck = FixedDeck::new(vec![Card::Jack]);
        let mut game = Game::with_deck(
            deck,
            TestUser::default(),
            Hand {
                cards: vec![Card::King, Card::Two],
            },
            single_hand(vec![]),
        );
        game.dealer_loop();
        assert!(game.dealer_hand.cards.contains(&Card::Jack));

        assert_eq!(game.calculate_result_for_hand(0), HandResult::DealerBust);
        assert_eq!(game.calculate_outcome(), 1.0);
    }

    #[test]
    fn dealer_hit_until_17() {
        let deck = FixedDeck::new(vec![Card::King, Card::Three, Card::Two, Card::Nine]);
        let mut game = Game::with_deck(deck, TestUser::default(), Hand { cards: vec![] }, single_hand(vec![]));
        game.dealer_loop();

        assert_eq!(
            game.dealer_hand.cards,
            vec![Card::King, Card::Three, Card::Two, Card::Nine]
        );
    }

    #[test]
    fn dealer_hit_on_17_when_soft_17() {
        let deck = FixedDeck::new(vec![Card::Six, Card::Ace, Card::Ace]);
        let mut game = Game::with_deck(deck, TestUser::default(), Hand { cards: vec![] }, single_hand(vec![]));
        game.config.action_on_17 = Soft17Rule::Hit;
        game.dealer_loop();

        assert_eq!(game.dealer_hand.cards, vec![Card::Six, Card::Ace, Card::Ace]);
    }

    #[test]
    fn dealer_stand_on_17_when_soft_17() {
        let deck = FixedDeck::new(vec![Card::Six, Card::Ace, Card::Ace]);
        let mut game = Game::with_deck(deck, TestUser::default(), Hand { cards: vec![] }, single_hand(vec![]));
        game.config.action_on_17 = Soft17Rule::Stand;
        game.dealer_loop();

        assert_eq!(game.dealer_hand.cards, vec![Card::Six, Card::Ace]);
    }

    #[test]
    fn dealer_stand_on_17_when_no_soft_17() {
        let deck = FixedDeck::new(vec![Card::Five, Card::Two, Card::Ace, Card::Two]);
        let mut game = Game::with_deck(deck, TestUser::default(), Hand { cards: vec![] }, single_hand(vec![]));
        game.config.action_on_17 = Soft17Rule::Hit;
        game.dealer_loop();

        assert_eq!(game.dealer_hand.cards, vec![Card::Five, Card::Two, Card::Ace]);
    }

    #[test]
    fn player_should_bust_over_21() {
        let deck = FixedDeck::new(vec![Card::Four, Card::Five, Card::Six, Card::Seven, Card::Eight]);
        let test_user = TestUser::new(vec![Action::Hit; 10]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![] },
            single_hand(vec![Card::Two, Card::Three]),
        );
        game.player_loop();

        assert_eq!(
            game.player_hands[0].hand.cards,
            vec![Card::Two, Card::Three, Card::Four, Card::Five, Card::Six, Card::Seven]
        );
        game.calculate_outcome();
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Bust);
    }

    #[test]
    fn player_should_bust_even_when_dealer_would_bust() {
        let deck = FixedDeck::new(vec![
            Card::Four,
            Card::Five,
            Card::Six,
            Card::Seven,
            Card::Ten,
            Card::Ten,
        ]);
        let test_user = TestUser::new(vec![Action::Hit; 10]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Six] },
            single_hand(vec![Card::Two, Card::Three]),
        );

        let result = game.game_loop();

        assert_eq!(
            game.player_hands[0].hand.cards,
            vec![Card::Two, Card::Three, Card::Four, Card::Five, Card::Six, Card::Seven]
        );
        // dealer doesn't play once the player has busted
        assert_eq!(game.dealer_hand.cards, vec![Card::Six]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Bust);
        assert_eq!(result, -1.0)
    }

    #[test]
    fn player_can_not_hit_at_21() {
        let deck = FixedDeck::new(vec![Card::Four, Card::Five, Card::Seven, Card::Eight, Card::Ace]);
        let test_user = TestUser::new(vec![Action::Hit; 10]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![] },
            single_hand(vec![Card::Two, Card::Three]),
        );
        game.player_loop();

        assert_eq!(
            game.player_hands[0].hand.cards,
            vec![Card::Two, Card::Three, Card::Four, Card::Five, Card::Seven]
        );
    }

    #[test]
    fn player_should_be_able_to_stand() {
        let deck = FixedDeck::new(vec![Card::Queen]);
        let test_user = TestUser::new(vec![Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand {
                cards: vec![Card::Eight],
            },
            single_hand(vec![Card::Jack, Card::Nine]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Jack, Card::Nine]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Eight, Card::Queen]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Win);
        assert_eq!(result, 1.0)
    }

    #[test]
    fn player_should_win_by_higher_score() {
        let deck = FixedDeck::new(vec![Card::Ace, Card::Seven, Card::Six]);
        let test_user = TestUser::new(vec![Action::Hit, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand {
                cards: vec![Card::Five],
            },
            single_hand(vec![Card::Five, Card::Five]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Five, Card::Five, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Five, Card::Seven, Card::Six]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Win);
        assert_eq!(result, 1.0)
    }

    #[test]
    fn player_should_lose_by_lower_score() {
        let deck = FixedDeck::new(vec![Card::Five, Card::Seven, Card::Six]);
        let test_user = TestUser::new(vec![Action::Hit, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand {
                cards: vec![Card::Five],
            },
            single_hand(vec![Card::Five, Card::Five]),
        );
        let result = game.game_loop();

        assert_eq!(
            game.player_hands[0].hand.cards,
            vec![Card::Five, Card::Five, Card::Five]
        );
        assert_eq!(game.dealer_hand.cards, vec![Card::Five, Card::Seven, Card::Six]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::DealerWin);
        assert_eq!(result, -1.0)
    }

    #[test]
    fn player_should_win_by_dealer_bust() {
        let deck = FixedDeck::new(vec![Card::Five, Card::Seven, Card::Four, Card::Six]);
        let test_user = TestUser::new(vec![Action::Hit, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand {
                cards: vec![Card::Five],
            },
            single_hand(vec![Card::Five, Card::Five]),
        );
        let result = game.game_loop();

        assert_eq!(
            game.player_hands[0].hand.cards,
            vec![Card::Five, Card::Five, Card::Five]
        );
        assert_eq!(
            game.dealer_hand.cards,
            vec![Card::Five, Card::Seven, Card::Four, Card::Six]
        );
        assert_eq!(game.calculate_result_for_hand(0), HandResult::DealerBust);
        assert_eq!(result, 1.0)
    }

    #[test]
    fn player_should_win_with_blackjack_vs_21() {
        let deck = FixedDeck::new(vec![Card::Five, Card::Six, Card::Five]);
        let test_user = TestUser::new(vec![]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand {
                cards: vec![Card::Five],
            },
            single_hand(vec![Card::Ace, Card::Jack]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ace, Card::Jack]);
        assert_eq!(
            game.dealer_hand.cards,
            vec![Card::Five, Card::Five, Card::Six, Card::Five]
        );
        assert_eq!(game.calculate_result_for_hand(0), HandResult::BlackjackWin);
        assert_eq!(result, 1.5)
    }

    #[test]
    fn player_should_be_able_double_down_and_win() {
        let deck = FixedDeck::new(vec![Card::Ace, Card::Five, Card::Seven]);
        let test_user = TestUser::new(vec![Action::DoubleDown]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand {
                cards: vec![Card::Five],
            },
            single_hand(vec![Card::Five, Card::Five]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Five, Card::Five, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Five, Card::Five, Card::Seven]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Win);
        assert_eq!(result, 2.0)
    }

    #[test]
    fn player_should_be_able_double_down_and_lose() {
        let deck = FixedDeck::new(vec![Card::Ten, Card::Five, Card::Ace]);
        let test_user = TestUser::new(vec![Action::DoubleDown]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand {
                cards: vec![Card::Five],
            },
            single_hand(vec![Card::Five, Card::Five]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Five, Card::Five, Card::Ten]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Five, Card::Five, Card::Ace]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::DealerWin);
        assert_eq!(result, -2.0)
    }

    #[test]
    fn player_should_be_able_double_down_and_bust() {
        let deck = FixedDeck::new(vec![Card::Ten, Card::Five, Card::Eight]);
        let test_user = TestUser::new(vec![Action::DoubleDown]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand {
                cards: vec![Card::Five],
            },
            single_hand(vec![Card::Five, Card::Nine]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Five, Card::Nine, Card::Ten]);
        // dealer doesn't play once the player has busted
        assert_eq!(game.dealer_hand.cards, vec![Card::Five]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Bust);
        assert_eq!(result, -2.0)
    }

    #[test]
    fn player_should_be_able_double_down_and_tie() {
        let deck = FixedDeck::new(vec![Card::Ace, Card::Five, Card::Ace]);
        let test_user = TestUser::new(vec![Action::DoubleDown]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand {
                cards: vec![Card::Five],
            },
            single_hand(vec![Card::Five, Card::Five]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Five, Card::Five, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Five, Card::Five, Card::Ace]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Tie);
        assert_eq!(result, 0.0)
    }

    #[test]
    fn player_buys_insurance_dealer_no_blackjack_hits_and_busts() {
        let deck = FixedDeck::new(vec![Card::Nine, Card::Ten]);
        let test_user = TestUser::new(vec![Action::Insurance, Action::Hit]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Ten, Card::Five]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Five, Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Bust);
        assert_eq!(result, -1.5);
    }

    #[test]
    fn player_buys_insurance_dealer_no_blackjack_player_doubles_down_and_wins() {
        let deck = FixedDeck::new(vec![Card::Six, Card::Ten]);
        let test_user = TestUser::new(vec![Action::Insurance, Action::DoubleDown]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Six, Card::Five]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Six, Card::Five, Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Win);
        assert_eq!(result, 1.5);
    }

    #[test]
    fn player_buys_insurance_and_ties_dealer() {
        let deck = FixedDeck::new(vec![Card::Ten]);
        let test_user = TestUser::new(vec![Action::Insurance, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Ten, Card::Ace]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ace, Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Tie);
        assert_eq!(result, 1.0);
    }

    #[test]
    fn player_declines_insurance_dealer_no_blackjack_player_hits_and_stands() {
        let deck = FixedDeck::new(vec![Card::Five, Card::Six, Card::Three]);
        let test_user = TestUser::new(vec![Action::Hit, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Ten, Card::Six]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Six, Card::Five]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Win);
        assert_eq!(result, 1.0);
    }

    #[test]
    fn player_declines_insurance_dealer_blackjack_player_hits_and_stands() {
        let deck = FixedDeck::new(vec![Card::Five, Card::Ten]);
        let test_user = TestUser::new(vec![Action::Hit, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Ten, Card::Six]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Six, Card::Five]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::DealerWin);
        assert_eq!(result, -1.0);
    }

    #[test]
    fn player_buys_insurance_dealer_reveals_blackjack_round_ends() {
        let deck = FixedDeck::new(vec![Card::Ten]);
        let test_user = TestUser::new(vec![Action::Insurance]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Ten, Card::Six]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Six]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ace, Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::DealerWin);
        assert_eq!(result, 0.0);
    }

    #[test]
    fn player_wins_three_to_two_on_blackjack() {
        let deck = FixedDeck::new(vec![Card::Ten]);
        let test_user = TestUser::new(vec![]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand {
                cards: vec![Card::Nine],
            },
            single_hand(vec![Card::Ace, Card::Jack]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ace, Card::Jack]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Nine, Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::BlackjackWin);
        assert_eq!(result, 1.5);
    }

    #[test]
    fn player_wins_tree_to_two_on_blackjack_when_dealer_has_21() {
        let deck = FixedDeck::new(vec![Card::Six, Card::Five]);
        let test_user = TestUser::new(vec![]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Ace, Card::Jack]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ace, Card::Jack]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten, Card::Six, Card::Five]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::BlackjackWin);
        assert_eq!(result, 1.5);
    }

    #[test]
    fn player_loses_one_21_when_dealer_blackjack() {
        let deck = FixedDeck::new(vec![Card::Five, Card::Jack]);
        let test_user = TestUser::new(vec![Action::Hit]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Ten, Card::Six]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Six, Card::Five]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ace, Card::Jack]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::DealerWin);
        assert_eq!(result, -1.0);
    }

    #[test]
    fn player_ties_on_both_blackjack() {
        let deck = FixedDeck::new(vec![Card::Jack]);
        let test_user = TestUser::new(vec![Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Ace, Card::Jack]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ace, Card::Jack]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ace, Card::Jack]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Tie);
        assert_eq!(result, 0.0);
    }

    #[test]
    fn player_ties_on_both_21() {
        let deck = FixedDeck::new(vec![Card::Five, Card::Three, Card::Eight]);
        let test_user = TestUser::new(vec![Action::Hit, Action::Hit]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Ten, Card::Six]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Six, Card::Five]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten, Card::Three, Card::Eight]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Tie);
        assert_eq!(result, 0.0);
    }

    #[test]
    #[should_panic(expected = "Player wanted to choose DoubleDown, but it was not offered")]
    fn player_should_not_be_able_to_doubledown_after_hitting() {
        let deck = FixedDeck::new(vec![Card::Five]);
        let test_user = TestUser::new(vec![Action::Hit, Action::DoubleDown]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Three, Card::Six]),
        );
        game.game_loop();
    }

    #[test]
    #[should_panic(expected = "Player wanted to choose Insurance, but it was not offered")]
    fn player_should_not_be_able_to_choose_insurace_after_hitting() {
        let deck = FixedDeck::new(vec![Card::Five]);
        let test_user = TestUser::new(vec![Action::Hit, Action::Insurance]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Three, Card::Six]),
        );
        game.game_loop();
    }

    #[test]
    fn player_should_not_be_able_to_choose_insurace_after_doubledown() {
        let deck = FixedDeck::new(vec![Card::Five, Card::Ten]);
        let test_user = TestUser::new(vec![Action::DoubleDown, Action::Insurance]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Three, Card::Six]),
        );
        let result = game.game_loop();

        assert!(game.player_hands[0].doubled);
        assert!(!game.insurance);
        assert_eq!(
            game.player_hands[0].hand.cards,
            vec![Card::Three, Card::Six, Card::Five]
        );
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten, Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::DealerWin);
        assert_eq!(result, -2.0);
    }

    #[test]
    #[should_panic(expected = "Player wanted to choose Surrender, but it was not offered")]
    fn player_should_not_be_able_to_choose_surrender_after_hitting() {
        let deck = FixedDeck::new(vec![Card::Five]);
        let test_user = TestUser::new(vec![Action::Hit, Action::Surrender]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Three, Card::Six]),
        );
        game.game_loop();
    }

    #[test]
    fn player_should_not_be_able_to_choose_surrender_after_doubledown() {
        let deck = FixedDeck::new(vec![Card::Five, Card::Ten]);
        let test_user = TestUser::new(vec![Action::DoubleDown, Action::Surrender]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Three, Card::Six]),
        );
        let result = game.game_loop();

        assert!(game.player_hands[0].doubled);
        assert!(!game.insurance);
        assert_eq!(
            game.player_hands[0].hand.cards,
            vec![Card::Three, Card::Six, Card::Five]
        );
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten, Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::DealerWin);
        assert_eq!(result, -2.0);
    }

    #[test]
    #[should_panic(expected = "Player wanted to choose Insurance, but it was not offered")]
    fn player_should_not_be_able_to_choose_insurace_if_dealer_does_not_have_an_ace() {
        let deck = FixedDeck::new(vec![Card::Five]);
        let test_user = TestUser::new(vec![Action::Hit, Action::Insurance]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Three, Card::Six]),
        );
        game.game_loop();
    }

    #[test]
    #[should_panic(expected = "Player wanted to choose Split, but it was not offered")]
    fn player_should_not_be_able_to_choose_split_if_cards_are_not_same_value() {
        let deck = FixedDeck::new(vec![Card::Five]);
        let test_user = TestUser::new(vec![Action::Hit, Action::Split]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Six] },
            single_hand(vec![Card::Three, Card::Six]),
        );
        game.game_loop();
    }

    #[test]
    fn player_should_win_with_downgraded_ace() {
        let deck = FixedDeck::new(vec![Card::Nine, Card::Three, Card::Five]);
        let test_user = TestUser::new(vec![Action::Hit, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Nine, Card::Ace]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Nine, Card::Ace, Card::Nine]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten, Card::Three, Card::Five]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Win);
        assert_eq!(result, 1.0);
    }

    #[test]
    fn player_should_lose_with_downgraded_ace() {
        let deck = FixedDeck::new(vec![Card::Two, Card::Three, Card::Five]);
        let test_user = TestUser::new(vec![Action::Hit, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Nine, Card::Ace]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Nine, Card::Ace, Card::Two]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten, Card::Three, Card::Five]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::DealerWin);
        assert_eq!(result, -1.0);
    }

    #[test]
    fn player_should_win_with_double_ace() {
        let deck = FixedDeck::new(vec![Card::Ace, Card::Three, Card::Five]);
        let test_user = TestUser::new(vec![Action::Hit, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Eight, Card::Ace]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Eight, Card::Ace, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten, Card::Three, Card::Five]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Win);
        assert_eq!(result, 1.0);
    }

    #[test]
    fn player_should_be_able_to_surrender() {
        let deck = FixedDeck::new(vec![]);
        let test_user = TestUser::new(vec![Action::Surrender]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Eight, Card::Ace]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Eight, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Surrender);
        assert_eq!(result, -0.5);
    }

    #[test]
    fn player_should_be_able_to_surrender_even_when_dealer_would_bust() {
        let deck = FixedDeck::new(vec![Card::Six, Card::Jack]);
        let test_user = TestUser::new(vec![Action::Surrender]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Eight, Card::Ace]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Eight, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Surrender);
        assert_eq!(result, -0.5);
    }

    #[test]
    fn player_should_not_be_able_to_surrender_on_blackjack() {
        let deck = FixedDeck::new(vec![Card::Eight]);
        let test_user = TestUser::new(vec![Action::Surrender]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Ten, Card::Ace]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten, Card::Eight]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::BlackjackWin);
        assert_eq!(result, 1.5);
    }

    #[test]
    fn game_should_end_after_insurance_pays_and_player_does_not_have_blackjack() {
        let deck = FixedDeck::new(vec![Card::Ten]);
        let test_user = TestUser::new(vec![Action::Insurance]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Six, Card::Nine]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Six, Card::Nine]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ace, Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::DealerWin);
        assert_eq!(result, 0.0);
    }

    #[test]
    fn player_should_be_able_to_surrender_after_insurance_does_not_pay_and_player_does_not_have_blackjack() {
        let deck = FixedDeck::new(vec![Card::Two]);
        let test_user = TestUser::new(vec![Action::Insurance, Action::Surrender]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Six, Card::Nine]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Six, Card::Nine]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ace, Card::Two]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Surrender);
        assert_eq!(result, -1.0);
    }

    #[test]
    fn game_should_end_after_insurance_pays_and_player_has_blackjack() {
        let deck = FixedDeck::new(vec![Card::Ten]);
        let test_user = TestUser::new(vec![Action::Insurance]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Ten, Card::Ace]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ace, Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Tie);
        assert_eq!(result, 1.0);
    }

    #[test]
    fn game_should_end_after_insurance_loses_and_player_has_blackjack() {
        let deck = FixedDeck::new(vec![Card::Eight]);
        let test_user = TestUser::new(vec![Action::Insurance]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Ten, Card::Ace]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ace, Card::Eight]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::BlackjackWin);
        assert_eq!(result, 1.0);
    }

    #[test]
    fn game_should_double_rewards_on_split() {
        // Split draws: hand 0 gets Nine, hand 1 gets Eight. Dealer then draws Nine.
        let deck = FixedDeck::new(vec![Card::Nine, Card::Eight, Card::Nine]);
        let test_user = TestUser::new(vec![Action::Split, Action::Stand, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand {
                cards: vec![Card::Eight],
            },
            single_hand(vec![Card::Ten, Card::Ten]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands.len(), 2);
        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Nine]);
        assert_eq!(game.player_hands[1].hand.cards, vec![Card::Ten, Card::Eight]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Eight, Card::Nine]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Win);
        assert_eq!(game.calculate_result_for_hand(1), HandResult::Win);
        assert_eq!(result, 2.0);
    }

    #[test]
    fn game_should_win_one_lose_one_on_split() {
        // Split draws: hand 0 gets Six, hand 1 gets Nine.
        // Hand 0 hits Ten and busts, hand 1 stands. Dealer then draws Ten.
        let deck = FixedDeck::new(vec![Card::Six, Card::Nine, Card::Ten, Card::Ten]);
        let test_user = TestUser::new(vec![Action::Split, Action::Hit, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand {
                cards: vec![Card::Eight],
            },
            single_hand(vec![Card::Ten, Card::Ten]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands.len(), 2);
        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Six, Card::Ten]);
        assert_eq!(game.player_hands[1].hand.cards, vec![Card::Ten, Card::Nine]);
        // dealer still plays, because hand 1 is still alive
        assert_eq!(game.dealer_hand.cards, vec![Card::Eight, Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Bust);
        assert_eq!(game.calculate_result_for_hand(1), HandResult::Win);
        assert_eq!(result, 0.0);
    }

    #[test]
    fn game_should_not_pay_3_to_2_after_split_blackjack() {
        // Split draws: hand 0 gets Ace (21, not a natural), hand 1 gets Seven. Dealer then draws Eight.
        let deck = FixedDeck::new(vec![Card::Ace, Card::Seven, Card::Eight]);
        let test_user = TestUser::new(vec![Action::Split, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand {
                cards: vec![Card::Nine],
            },
            single_hand(vec![Card::Ten, Card::Ten]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands.len(), 2);
        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Ace]);
        assert_eq!(game.player_hands[1].hand.cards, vec![Card::Ten, Card::Seven]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Nine, Card::Eight]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Win);
        assert_eq!(game.calculate_result_for_hand(1), HandResult::Tie);
        assert_eq!(result, 1.0);
    }

    #[test]
    fn players_blackjack_should_lose_to_dealers_blackjack_after_split() {
        // Split draws: hand 0 gets Ace (21, not a natural), hand 1 gets Nine.
        // Dealer then draws Ace, making a natural blackjack.
        let deck = FixedDeck::new(vec![Card::Ace, Card::Nine, Card::Ace]);
        let test_user = TestUser::new(vec![Action::Split, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            test_user,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Ten, Card::Ten]),
        );
        let result = game.game_loop();

        assert_eq!(game.player_hands.len(), 2);
        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Ace]);
        assert_eq!(game.player_hands[1].hand.cards, vec![Card::Ten, Card::Nine]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten, Card::Ace]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::DealerWin);
        assert_eq!(game.calculate_result_for_hand(1), HandResult::DealerWin);
        assert_eq!(result, -2.0);
    }
    //TODO: Test Split
}
