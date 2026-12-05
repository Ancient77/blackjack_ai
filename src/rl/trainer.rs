use std::collections::VecDeque;

use burn::{
    Tensor,
    tensor::{Device, TensorData},
};
use rand::seq::IteratorRandom;

use crate::{
    blackjack::{Action, card::Card},
    player::PlayerView,
    rl::model::Model,
};

pub struct Trainer {
    model: Model,
    device: Device,
    history: VecDeque<()>,
}

impl Trainer {
    pub fn new(device: Device) -> Self {
        Self {
            model: Model::new(&device),
            device,
            history: VecDeque::with_capacity(5000),
        }
    }


    //maybe this should just return the vec, not sure
    fn encode_state(&self, player_view: &PlayerView) -> Tensor<2> {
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

        //the 1 here is the batch
        Tensor::<2>::from_data(TensorData::new(hand_state, [1, 28]), &self.device)
    }

    fn pick_move(&self, epsilon: f32, player_view: &PlayerView) -> Action {
        if epsilon > rand::random_range(0.0..=1.0) {
            return *player_view.legal_moves.iter().choose(&mut rand::rng()).unwrap();
        }
        let game_view_tensor = self.encode_state(player_view);
        let result_tensor = self.model.forward(game_view_tensor).to_data();

        result_tensor
            .try_to_vec::<f32>()
            .expect("result_tensor could not be converted to vec! huh? ")
            .iter()
            .enumerate()
            .map(|(index, float)| (Action::ALL[index], float))
            .filter(|(action, _)| player_view.legal_moves.contains(action))
            .max_by(|(_, float), (_, float2)| float.total_cmp(float2))
            .unwrap()
            .0
    }

}
