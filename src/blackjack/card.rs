use rand::{
    RngExt,
    distr::{Distribution, StandardUniform},
};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Card {
    Two,
    Three,
    Four,
    Five,
    Six,
    Seven,
    Eight,
    Nine,
    Ten,
    Jack,
    Queen,
    King,
    Ace,
}

impl Card {
    pub const ALL: [Card; 13] = [
        Card::Two,
        Card::Three,
        Card::Four,
        Card::Five,
        Card::Six,
        Card::Seven,
        Card::Eight,
        Card::Nine,
        Card::Ten,
        Card::Jack,
        Card::Queen,
        Card::King,
        Card::Ace,
    ];

    pub fn card_to_score_ace_as_var(&self, ace_as: i32) -> i32 {
        match self {
            Card::Two => 2,
            Card::Three => 3,
            Card::Four => 4,
            Card::Five => 5,
            Card::Six => 6,
            Card::Seven => 7,
            Card::Eight => 8,
            Card::Nine => 9,
            Card::Ten | Card::Jack | Card::Queen | Card::King => 10,
            Card::Ace => ace_as,
        }
    }

    pub fn is_ten_value(&self) -> bool {
        matches!(self, Card::Ten | Card::Jack | Card::Queen | Card::King)
    }
}

impl Distribution<Card> for StandardUniform {
    fn sample<R: rand::Rng + ?Sized>(&self, rng: &mut R) -> Card {
        Card::ALL[rng.random_range(0..Card::ALL.len())]
    }
}
