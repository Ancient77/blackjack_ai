use burn::{
    Tensor,
    module::Module,
    nn::{Linear, LinearConfig, Relu},
    tensor::Device,
};

use crate::blackjack::{Action, card::Card};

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
            input_layer: LinearConfig::new(Card::ALL.len() * 2 + 2, 128).init(device),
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
}
