use crate::{blackjack::card::Card, player::PlayerView};

// all cards for player + dealer + from_split and insurance_take
pub const VIEW_INPUT_SIZE: usize = Card::ALL.len() * 2 + 2;

pub fn encode_state(player_view: &PlayerView) -> Vec<f32> {
    // first 13 = count of card
    // 1 from_split (since cant resplit right now)
    // 1 from is insurance_taken
    // 13 dealer card
    let mut hand_state = vec![0.; Card::ALL.len()];
    for card in &player_view.current_hand.hand.cards {
        let index = *card as usize;
        hand_state[index] += 1.;
    }
    hand_state.push(f32::from(player_view.current_hand.from_split));
    hand_state.push(f32::from(player_view.insurance_taken));

    let mut dealer_state = vec![0.; Card::ALL.len()];
    for card in &player_view.dealer_hand.cards {
        let index = *card as usize;
        dealer_state[index] += 1.;
    }

    hand_state.append(&mut dealer_state);

    hand_state
}
