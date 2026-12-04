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
    card_source: Box<dyn CardSource>,
    pub dealer_hand: Hand,
    pub player_hands: Vec<PlayerHand>,
    insurance: bool,
    config: GameConfig,
}

impl Game {
    pub fn new() -> Self {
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
            card_source: Box::new(deck),
        }
    }

    #[cfg(test)]
    fn with_deck(deck: impl CardSource + 'static, dealer_hand: Hand, player_hands: Vec<PlayerHand>) -> Self {
        Self {
            dealer_hand,
            player_hands,
            insurance: false,
            config: GameConfig::default(),
            card_source: Box::new(deck),
        }
    }
}

impl Game {
    pub fn game_loop(&mut self, player: &mut impl Player) -> f32 {
        self.player_loop(player);

        if !self.player_hands.iter().any(|h| h.surrendered) && !self.player_hands.iter().all(|h| h.hand.is_bust()) {
            self.dealer_loop();
        } else if self.insurance {
            //dealer needs to check for blackjack on insurance
            self.dealer_hand.cards.push(self.card_source.draw());
        }

        self.calculate_outcome()
    }

    fn player_loop(&mut self, player: &mut impl Player) {
        let mut i = 0;
        while i < self.player_hands.len() {
            self.play_hand(i, player);

            //Short circuit on surrender
            if self.player_hands[i].surrendered {
                return;
            }

            i += 1;
        }
    }

    fn play_hand(&mut self, i: usize, player: &mut impl Player) {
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

            let action = player.ask_user(self, &legal_moves);
            let player_hand = &mut self.player_hands[i];

            match action {
                Action::Hit => {
                    player_hand.hand.cards.push(self.card_source.draw());
                }
                Action::Stand => return,
                Action::DoubleDown => {
                    player_hand.doubled = true;
                    player_hand.hand.cards.push(self.card_source.draw());
                    return;
                }
                Action::Split => {
                    let moved_card = player_hand.hand.cards.pop().unwrap();
                    player_hand.from_split = true;
                    player_hand.hand.cards.push(self.card_source.draw());
                    next_split_hand = Some(PlayerHand {
                        hand: Hand {
                            cards: vec![moved_card, self.card_source.draw()],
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
            && !self.insurance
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
            self.dealer_hand.cards.push(self.card_source.draw());
        }
    }

    fn calculate_outcome(&self) -> f32 {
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

    fn calculate_result_for_hand(&self, i: usize) -> HandResult {
        if self.player_hands[i].surrendered {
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
        let deck = FixedDeck::new(vec![Card::King, Card::Three, Card::Four]);
        let mut game = Game::with_deck(deck, Hand { cards: vec![] }, single_hand(vec![]));
        game.dealer_loop();

        assert_eq!(game.dealer_hand.cards, vec![Card::King, Card::Three, Card::Four]);
    }

    #[test]
    fn dealer_hit_on_17_when_soft_17() {
        let deck = FixedDeck::new(vec![Card::Six, Card::Ace, Card::Ace]);
        let mut game = Game::with_deck(deck, Hand { cards: vec![] }, single_hand(vec![]));
        game.config.action_on_17 = Soft17Rule::Hit;
        game.dealer_loop();

        assert_eq!(game.dealer_hand.cards, vec![Card::Six, Card::Ace, Card::Ace]);
    }

    #[test]
    fn dealer_stand_on_17_when_soft_17() {
        let deck = FixedDeck::new(vec![Card::Six, Card::Ace, Card::Ace]);
        let mut game = Game::with_deck(deck, Hand { cards: vec![] }, single_hand(vec![]));
        game.config.action_on_17 = Soft17Rule::Stand;
        game.dealer_loop();

        assert_eq!(game.dealer_hand.cards, vec![Card::Six, Card::Ace]);
    }

    #[test]
    fn dealer_stand_on_17_when_no_soft_17() {
        let deck = FixedDeck::new(vec![Card::Five, Card::Two, Card::Ten, Card::Two]);
        let mut game = Game::with_deck(deck, Hand { cards: vec![] }, single_hand(vec![]));
        game.config.action_on_17 = Soft17Rule::Hit;
        game.dealer_loop();

        assert_eq!(game.dealer_hand.cards, vec![Card::Five, Card::Two, Card::Ten]);
    }

    fn legal_moves_helper(dealer: Vec<Card>, hands: Vec<PlayerHand>, i: usize, insurance: bool) -> Vec<Action> {
        let mut game = Game::with_deck(FixedDeck::new(vec![]), Hand { cards: dealer }, hands);
        game.insurance = insurance;
        game.calc_legal_moves(i)
    }

    #[test]
    fn calc_legal_moves_normal_hand() {
        let dealer_cards = vec![];
        let player_cards = vec![Card::Ten, Card::Six];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: false,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand, Action::Hit, Action::DoubleDown, Action::Surrender];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

        #[test]
    fn calc_legal_moves_pair_offers_split() {
        let dealer_cards = vec![];
        let player_cards = vec![Card::Ten, Card::Ten];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: false,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand, Action::Hit, Action::DoubleDown, Action::Surrender, Action::Split];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

           #[test]
    fn calc_legal_moves_ten_king_offers_split() {
        let dealer_cards = vec![];
        let player_cards = vec![Card::Ten, Card::King];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: false,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand, Action::Hit, Action::DoubleDown, Action::Surrender, Action::Split];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

           #[test]
    fn calc_legal_moves_pair_of_aces_offers_split_and_hit() {
        let dealer_cards = vec![];
        let player_cards = vec![Card::Ace, Card::Ace];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: false,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand, Action::Hit, Action::DoubleDown, Action::Surrender, Action::Split];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

           #[test]
    fn calc_legal_moves_soft_hand_allows_hit_and_doubledown() {
        let dealer_cards = vec![];
        let player_cards = vec![Card::Ace, Card::Six];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: false,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand, Action::Hit, Action::DoubleDown, Action::Surrender];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

               #[test]
    fn calc_legal_moves_after_hit_only_hit_and_stand() {
        let dealer_cards = vec![];
        let player_cards = vec![Card::Two, Card::Three, Card::Four];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: false,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand, Action::Hit];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

    #[test]
    fn calc_legal_moves_after_hit_and_pair_no_split() {
        let dealer_cards = vec![];
        let player_cards = vec![Card::Two, Card::Two, Card::Seven];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: false,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand, Action::Hit];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

    #[test]
    fn calc_legal_moves_on_blackjack_only_stand() {
        let dealer_cards = vec![Card::Ten];
        let player_cards = vec![Card::Ace, Card::Ten];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: false,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

    #[test]
    fn calc_legal_moves_on_21_only_stand() {
        let dealer_cards = vec![Card::Ten];
        let player_cards = vec![Card::Six, Card::Ten, Card::Five];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: false,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

       #[test]
    fn calc_legal_moves_offers_insurance_on_first_move() {
        let dealer_cards = vec![Card::Ace];
        let player_cards = vec![Card::Six, Card::Ten];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: false,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand, Action::Hit, Action::DoubleDown, Action::Surrender, Action::Insurance];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

          #[test]
    fn calc_legal_moves_no_offers_insurance_if_already() {
        let dealer_cards = vec![Card::Ace];
        let player_cards = vec![Card::Six, Card::Ten];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: false,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, true);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand, Action::Hit, Action::DoubleDown, Action::Surrender];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

    #[test]
    fn calc_legal_moves_on_bust_only_stand() {
        let dealer_cards = vec![Card::Ten];
        let player_cards = vec![Card::Ten, Card::Six, Card::Nine];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: false,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

    #[test]
    fn calc_legal_moves_no_insurance_after_hit() {
        let dealer_cards = vec![Card::Ace];
        let player_cards = vec![Card::Two, Card::Three, Card::Four];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: false,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand, Action::Hit];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

    #[test]
    fn calc_legal_moves_no_insurance_on_split_hand() {
        let dealer_cards = vec![Card::Ace];
        let player_cards = vec![Card::Six, Card::Ten];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: true,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand, Action::Hit, Action::DoubleDown];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

    #[test]
    fn calc_legal_moves_no_insurance_if_dealer_has_no_ace() {
        let dealer_cards = vec![Card::Ten];
        let player_cards = vec![Card::Six, Card::Ten];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: false,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand, Action::Hit, Action::DoubleDown, Action::Surrender];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

    #[test]
    fn calc_legal_moves_blackjack_vs_dealer_ace_offers_insurance() {
        let dealer_cards = vec![Card::Ace];
        let player_cards = vec![Card::Ace, Card::Ten];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: false,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand, Action::Insurance];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

    #[test]
    fn calc_legal_moves_split_hand_no_surrender() {
        let dealer_cards = vec![Card::Ten];
        let player_cards = vec![Card::Ten, Card::Six];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: true,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand, Action::Hit, Action::DoubleDown];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

    #[test]
    fn calc_legal_moves_split_hand_pair_offers_split_again() {
        let dealer_cards = vec![Card::Ten];
        let player_cards = vec![Card::Eight, Card::Eight];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: true,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand, Action::Hit, Action::DoubleDown, Action::Split];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

    #[test]
    fn calc_legal_moves_split_hand_21_only_stand() {
        let dealer_cards = vec![Card::Ten];
        let player_cards = vec![Card::Ace, Card::Ten];
        let player_hand = PlayerHand {
            hand: Hand { cards: player_cards },
            doubled: false,
            from_split: true,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![player_hand], 0, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

    #[test]
    fn calc_legal_moves_uses_hand_at_index() {
        let dealer_cards = vec![Card::Ten];
        let first_hand = PlayerHand {
            hand: Hand {
                cards: vec![Card::Ten, Card::Six, Card::Five],
            },
            doubled: false,
            from_split: true,
            surrendered: false,
        };
        let second_hand = PlayerHand {
            hand: Hand {
                cards: vec![Card::Eight, Card::Eight],
            },
            doubled: false,
            from_split: true,
            surrendered: false,
        };

        let mut legal_moves = legal_moves_helper(dealer_cards, vec![first_hand, second_hand], 1, false);
        legal_moves.sort();
        let mut expected_moves = vec![Action::Stand, Action::Hit, Action::DoubleDown, Action::Split];
        expected_moves.sort();
        assert!(legal_moves== expected_moves)
    }

    #[test]
    fn player_should_bust_over_21() {
        let deck = FixedDeck::new(vec![Card::Four, Card::Five, Card::Six, Card::Seven, Card::Eight]);
        let mut test_user = TestUser::new(vec![Action::Hit; 4]);
        let mut game = Game::with_deck(deck, Hand { cards: vec![] }, single_hand(vec![Card::Two, Card::Three]));
        game.player_loop(&mut test_user);
        assert!(test_user.is_done());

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
        let mut test_user = TestUser::new(vec![Action::Hit; 4]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Six] },
            single_hand(vec![Card::Two, Card::Three]),
        );

        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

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
        let mut test_user = TestUser::new(vec![Action::Hit; 3]);
        let mut game = Game::with_deck(deck, Hand { cards: vec![] }, single_hand(vec![Card::Two, Card::Three]));
        game.player_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(
            game.player_hands[0].hand.cards,
            vec![Card::Two, Card::Three, Card::Four, Card::Five, Card::Seven]
        );
    }

    #[test]
    fn player_should_be_able_to_stand() {
        let deck = FixedDeck::new(vec![Card::Queen]);
        let mut test_user = TestUser::new(vec![Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            Hand {
                cards: vec![Card::Eight],
            },
            single_hand(vec![Card::Jack, Card::Nine]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Jack, Card::Nine]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Eight, Card::Queen]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Win);
        assert_eq!(result, 1.0)
    }

    #[test]
    fn player_should_win_by_higher_score() {
        let deck = FixedDeck::new(vec![Card::Ace, Card::Seven, Card::Six]);
        let mut test_user = TestUser::new(vec![Action::Hit]);
        let mut game = Game::with_deck(
            deck,
            Hand {
                cards: vec![Card::Five],
            },
            single_hand(vec![Card::Five, Card::Five]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Five, Card::Five, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Five, Card::Seven, Card::Six]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Win);
        assert_eq!(result, 1.0)
    }

    #[test]
    fn player_should_lose_by_lower_score() {
        let deck = FixedDeck::new(vec![Card::Five, Card::Seven, Card::Six]);
        let mut test_user = TestUser::new(vec![Action::Hit, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            Hand {
                cards: vec![Card::Five],
            },
            single_hand(vec![Card::Five, Card::Five]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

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
        let mut test_user = TestUser::new(vec![Action::Hit, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            Hand {
                cards: vec![Card::Five],
            },
            single_hand(vec![Card::Five, Card::Five]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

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
    fn player_should_be_able_double_down_and_win() {
        let deck = FixedDeck::new(vec![Card::Ace, Card::Five, Card::Seven]);
        let mut test_user = TestUser::new(vec![Action::DoubleDown]);
        let mut game = Game::with_deck(
            deck,
            Hand {
                cards: vec![Card::Five],
            },
            single_hand(vec![Card::Five, Card::Five]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Five, Card::Five, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Five, Card::Five, Card::Seven]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Win);
        assert_eq!(result, 2.0)
    }

    #[test]
    fn player_should_be_able_double_down_and_lose() {
        let deck = FixedDeck::new(vec![Card::Ten, Card::Five, Card::Ace]);
        let mut test_user = TestUser::new(vec![Action::DoubleDown]);
        let mut game = Game::with_deck(
            deck,
            Hand {
                cards: vec![Card::Five],
            },
            single_hand(vec![Card::Five, Card::Five]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Five, Card::Five, Card::Ten]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Five, Card::Five, Card::Ace]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::DealerWin);
        assert_eq!(result, -2.0)
    }

    #[test]
    fn player_should_be_able_double_down_and_bust() {
        let deck = FixedDeck::new(vec![Card::Ten, Card::Five, Card::Eight]);
        let mut test_user = TestUser::new(vec![Action::DoubleDown]);
        let mut game = Game::with_deck(
            deck,
            Hand {
                cards: vec![Card::Five],
            },
            single_hand(vec![Card::Five, Card::Nine]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Five, Card::Nine, Card::Ten]);
        // dealer doesn't play once the player has busted
        assert_eq!(game.dealer_hand.cards, vec![Card::Five]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Bust);
        assert_eq!(result, -2.0)
    }

    #[test]
    fn player_should_be_able_double_down_and_tie() {
        let deck = FixedDeck::new(vec![Card::Ace, Card::Five, Card::Ace]);
        let mut test_user = TestUser::new(vec![Action::DoubleDown]);
        let mut game = Game::with_deck(
            deck,
            Hand {
                cards: vec![Card::Five],
            },
            single_hand(vec![Card::Five, Card::Five]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Five, Card::Five, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Five, Card::Five, Card::Ace]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Tie);
        assert_eq!(result, 0.0)
    }

    #[test]
    fn player_buys_insurance_dealer_no_blackjack_hits_and_busts() {
        let deck = FixedDeck::new(vec![Card::Ten, Card::Nine]);
        let mut test_user = TestUser::new(vec![Action::Insurance, Action::Hit]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Ten, Card::Five]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.dealer_hand.cards, vec![Card::Ace, Card::Nine]);
        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Five, Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Bust);
        assert_eq!(result, -1.5);
    }

    #[test]
    fn player_buys_insurance_dealer_no_blackjack_player_doubles_down_and_wins() {
        let deck = FixedDeck::new(vec![Card::Ten, Card::Six]);
        let mut test_user = TestUser::new(vec![Action::Insurance, Action::DoubleDown]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Six, Card::Five]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Six, Card::Five, Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Win);
        assert_eq!(result, 1.5);
    }

    #[test]
    fn player_declines_insurance_dealer_no_blackjack_player_hits_and_done() {
        let deck = FixedDeck::new(vec![Card::Five, Card::Six, Card::Three]);
        let mut test_user = TestUser::new(vec![Action::Hit]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Ten, Card::Six]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Six, Card::Five]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Win);
        assert_eq!(result, 1.0);
    }

    #[test]
    fn player_buys_insurance_dealer_has_blackjack_player_can_still_hit() {
        let deck = FixedDeck::new(vec![Card::Nine, Card::Ten]);
        let mut test_user = TestUser::new(vec![Action::Insurance, Action::Hit]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Ten, Card::Six]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Six, Card::Nine]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ace, Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Bust);
        assert_eq!(result, 0.0);
    }

    #[test]
    fn player_wins_three_to_two_on_blackjack() {
        let deck = FixedDeck::new(vec![Card::Ten]);
        let mut test_user = TestUser::new(vec![]);
        let mut game = Game::with_deck(
            deck,
            Hand {
                cards: vec![Card::Nine],
            },
            single_hand(vec![Card::Ace, Card::Jack]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ace, Card::Jack]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Nine, Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::BlackjackWin);
        assert_eq!(result, 1.5);
    }

    #[test]
    fn player_wins_tree_to_two_on_blackjack_when_dealer_has_21() {
        let deck = FixedDeck::new(vec![Card::Six, Card::Five]);
        let mut test_user = TestUser::new(vec![]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Ace, Card::Jack]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ace, Card::Jack]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten, Card::Six, Card::Five]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::BlackjackWin);
        assert_eq!(result, 1.5);
    }

    #[test]
    fn player_loses_one_21_when_dealer_blackjack() {
        let deck = FixedDeck::new(vec![Card::Five, Card::Jack]);
        let mut test_user = TestUser::new(vec![Action::Hit]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Ten, Card::Six]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Six, Card::Five]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ace, Card::Jack]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::DealerWin);
        assert_eq!(result, -1.0);
    }

    #[test]
    fn player_ties_on_both_blackjack() {
        let deck = FixedDeck::new(vec![Card::Jack]);
        let mut test_user = TestUser::new(vec![Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Ace, Card::Jack]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ace, Card::Jack]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ace, Card::Jack]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Tie);
        assert_eq!(result, 0.0);
    }

    #[test]
    fn player_ties_on_both_21() {
        let deck = FixedDeck::new(vec![Card::Five, Card::Three, Card::Eight]);
        let mut test_user = TestUser::new(vec![Action::Hit]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Ten, Card::Six]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Six, Card::Five]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten, Card::Three, Card::Eight]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Tie);
        assert_eq!(result, 0.0);
    }

    #[test]
    #[should_panic(expected = "Player wanted to choose DoubleDown, but it was not offered")]
    fn player_should_not_be_able_to_doubledown_after_hitting() {
        let deck = FixedDeck::new(vec![Card::Five]);
        let mut test_user = TestUser::new(vec![Action::Hit, Action::DoubleDown]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Three, Card::Six]),
        );
        game.game_loop(&mut test_user);
        assert!(test_user.is_done());
    }

    #[test]
    #[should_panic(expected = "Player wanted to choose Insurance, but it was not offered")]
    fn player_should_not_be_able_to_choose_insurace_after_hitting() {
        let deck = FixedDeck::new(vec![Card::Five]);
        let mut test_user = TestUser::new(vec![Action::Hit, Action::Insurance]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Three, Card::Six]),
        );
        game.game_loop(&mut test_user);
        assert!(test_user.is_done());
    }

    #[test]
    fn player_is_not_asked_after_double_down() {
        let deck = FixedDeck::new(vec![Card::Five, Card::Ten]);
        let mut test_user = TestUser::new(vec![Action::DoubleDown]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Three, Card::Six]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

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
        let mut test_user = TestUser::new(vec![Action::Hit, Action::Surrender]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Three, Card::Six]),
        );
        game.game_loop(&mut test_user);
        assert!(test_user.is_done());
    }

    #[test]
    #[should_panic(expected = "Player wanted to choose Insurance, but it was not offered")]
    fn player_should_not_be_able_to_choose_insurace_if_dealer_does_not_have_an_ace() {
        let deck = FixedDeck::new(vec![Card::Five]);
        let mut test_user = TestUser::new(vec![Action::Insurance]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Three, Card::Six]),
        );
        game.game_loop(&mut test_user);
        assert!(test_user.is_done());
    }

    #[test]
    #[should_panic(expected = "Player wanted to choose Split, but it was not offered")]
    fn player_should_not_be_able_to_choose_split_if_cards_are_not_same_value() {
        let deck = FixedDeck::new(vec![Card::Five]);
        let mut test_user = TestUser::new(vec![Action::Split]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Six] },
            single_hand(vec![Card::Three, Card::Six]),
        );
        game.game_loop(&mut test_user);
        assert!(test_user.is_done());
    }

    #[test]
    fn player_should_win_with_downgraded_ace() {
        let deck = FixedDeck::new(vec![Card::Nine, Card::Three, Card::Five]);
        let mut test_user = TestUser::new(vec![Action::Hit, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Nine, Card::Ace]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Nine, Card::Ace, Card::Nine]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten, Card::Three, Card::Five]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Win);
        assert_eq!(result, 1.0);
    }

    #[test]
    fn player_should_lose_with_downgraded_ace() {
        let deck = FixedDeck::new(vec![Card::Two, Card::Three, Card::Five]);
        let mut test_user = TestUser::new(vec![Action::Hit, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Nine, Card::Ace]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Nine, Card::Ace, Card::Two]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten, Card::Three, Card::Five]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::DealerWin);
        assert_eq!(result, -1.0);
    }

    #[test]
    fn player_should_win_with_double_ace() {
        let deck = FixedDeck::new(vec![Card::Ace, Card::Three, Card::Five]);
        let mut test_user = TestUser::new(vec![Action::Hit, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Eight, Card::Ace]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Eight, Card::Ace, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten, Card::Three, Card::Five]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Win);
        assert_eq!(result, 1.0);
    }

    #[test]
    fn player_should_be_able_to_surrender() {
        let deck = FixedDeck::new(vec![]);
        let mut test_user = TestUser::new(vec![Action::Surrender]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Eight, Card::Ace]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Eight, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Surrender);
        assert_eq!(result, -0.5);
    }

    #[test]
    fn player_should_be_able_to_surrender_even_when_dealer_would_bust() {
        let deck = FixedDeck::new(vec![Card::Six, Card::Jack]);
        let mut test_user = TestUser::new(vec![Action::Surrender]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Eight, Card::Ace]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Eight, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Surrender);
        assert_eq!(result, -0.5);
    }

    #[test]
    fn player_should_not_be_able_to_do_anything_on_blackjack_if_dealer_no_ace() {
        let deck = FixedDeck::new(vec![Card::Eight]);
        let mut test_user = TestUser::new(vec![]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Ten, Card::Ace]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ten, Card::Eight]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::BlackjackWin);
        assert_eq!(result, 1.5);
    }

    #[test]
    fn game_should_continue_after_insurance_buy_and_player_does_not_have_blackjack() {
        let deck = FixedDeck::new(vec![Card::Ten]);
        let mut test_user = TestUser::new(vec![Action::Insurance, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Six, Card::Nine]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Six, Card::Nine]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ace, Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::DealerWin);
        assert_eq!(result, 0.0);
    }

    #[test]
    fn player_can_surrender_after_buying_insurance() {
        let deck = FixedDeck::new(vec![Card::Two]);
        let mut test_user = TestUser::new(vec![Action::Insurance, Action::Surrender]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Six, Card::Nine]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Six, Card::Nine]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ace, Card::Two]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Surrender);
        assert_eq!(result, -1.0);
    }

    #[test]
    fn game_should_end_after_insurance_pays_and_player_has_blackjack() {
        let deck = FixedDeck::new(vec![Card::Ten]);
        let mut test_user = TestUser::new(vec![Action::Insurance]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Ten, Card::Ace]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ace, Card::Ten]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::Tie);
        assert_eq!(result, 1.0);
    }

    #[test]
    fn game_should_end_after_insurance_loses_and_player_has_blackjack() {
        let deck = FixedDeck::new(vec![Card::Eight]);
        let mut test_user = TestUser::new(vec![Action::Insurance]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ace] },
            single_hand(vec![Card::Ten, Card::Ace]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

        assert_eq!(game.player_hands[0].hand.cards, vec![Card::Ten, Card::Ace]);
        assert_eq!(game.dealer_hand.cards, vec![Card::Ace, Card::Eight]);
        assert_eq!(game.calculate_result_for_hand(0), HandResult::BlackjackWin);
        assert_eq!(result, 1.0);
    }

    #[test]
    fn game_should_double_rewards_on_split() {
        // Split draws: hand 0 gets Nine, hand 1 gets Eight. Dealer then draws Nine.
        let deck = FixedDeck::new(vec![Card::Nine, Card::Eight, Card::Nine]);
        let mut test_user = TestUser::new(vec![Action::Split, Action::Stand, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            Hand {
                cards: vec![Card::Eight],
            },
            single_hand(vec![Card::Ten, Card::Ten]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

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
        let mut test_user = TestUser::new(vec![Action::Split, Action::Hit, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            Hand {
                cards: vec![Card::Eight],
            },
            single_hand(vec![Card::Ten, Card::Ten]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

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
        let mut test_user = TestUser::new(vec![Action::Split, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            Hand {
                cards: vec![Card::Nine],
            },
            single_hand(vec![Card::Ten, Card::Ten]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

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
        let mut test_user = TestUser::new(vec![Action::Split, Action::Stand]);
        let mut game = Game::with_deck(
            deck,
            Hand { cards: vec![Card::Ten] },
            single_hand(vec![Card::Ten, Card::Ten]),
        );
        let result = game.game_loop(&mut test_user);
        assert!(test_user.is_done());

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
