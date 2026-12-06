use burn::{
    Tensor,
    module::Module,
    nn::{Linear, LinearConfig, Relu},
    tensor::{Device, TensorData},
};

use crate::{
    blackjack::Action,
    rl::encoding::VIEW_INPUT_SIZE,
};

#[derive(Module, Debug)]
pub struct Model {
    input_layer: Linear,
    activation_1: Relu,
    hidden_layer_1: Linear,
    activation_2: Relu,
    output_layer: Linear,
}

impl Model {
    pub fn new(device: &Device) -> Self {
        Self {
            //Input has to be the same as my game input.
            input_layer: LinearConfig::new(VIEW_INPUT_SIZE, 128).init(device),
            activation_1: Relu::new(),
            hidden_layer_1: LinearConfig::new(128, 128).init(device),
            activation_2: Relu,
            output_layer: LinearConfig::new(128, Action::ALL.len()).init(device),
            //Output has to be the same as possible moves (not only legal)
        }
    }

    pub fn forward(&self, game_view_tensor: Tensor<2>) -> Tensor<2> {
        let a = self.input_layer.forward(game_view_tensor);
        let a_relu = self.activation_1.forward(a);
        let b = self.hidden_layer_1.forward(a_relu);
        let b_relu = self.activation_2.forward(b);
        self.output_layer.forward(b_relu)
    }

    pub fn pick_move(&mut self, game_view_vec: &[f32], legal_moves: &[Action]) -> Action {
        //the 1 here is the batch
        let game_view_tensor = Tensor::<2>::from_data(
            TensorData::new(game_view_vec.to_vec(), [1, VIEW_INPUT_SIZE]),
            &self.input_layer.weight.device(),
        );

        let result_tensor = self.forward(game_view_tensor).to_data();

        result_tensor
            .try_to_vec::<f32>()
            .expect("result_tensor could not be converted to vec! huh? ")
            .iter()
            .enumerate()
            .map(|(index, float)| (Action::ALL[index], float))
            .filter(|(action, _)| legal_moves.contains(action))
            .max_by(|(_, float), (_, float2)| float.total_cmp(float2))
            .unwrap()
            .0
    }
}
