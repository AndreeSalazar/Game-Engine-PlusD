//! Local fracture defaults, not engineering strength data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Masonry,
    Stone,
    Timber,
    Steel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Debris {
    BrickDust,
    StoneDust,
    WoodFibres,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint {
    Mortar,
    Bedding,
    Fastener,
}

impl Material {
    pub(crate) fn cohesion(self) -> f32 {
        match self {
            Self::Masonry => 0.85,
            Self::Stone => 1.52,
            Self::Timber => 0.64,
            Self::Steel => 1.24,
        }
    }

    pub fn bulk_density(self) -> f32 {
        // Hollow timber/metal workshop props use an effective bulk density.
        match self {
            Self::Masonry => 1750.0,
            Self::Stone => 2480.0,
            Self::Timber => 380.0,
            Self::Steel => 520.0,
        }
    }

    pub fn debris(self) -> Debris {
        match self {
            Self::Masonry => Debris::BrickDust,
            Self::Stone => Debris::StoneDust,
            Self::Timber => Debris::WoodFibres,
            Self::Steel => Debris::None,
        }
    }

    pub fn joint(self, other: Self) -> Joint {
        match (self, other) {
            (Self::Masonry, Self::Masonry) => Joint::Mortar,
            (Self::Stone, Self::Stone)
            | (Self::Masonry, Self::Stone)
            | (Self::Stone, Self::Masonry) => Joint::Bedding,
            _ => Joint::Fastener,
        }
    }
}

impl Joint {
    pub(crate) fn strength(self, a: Material, b: Material, tone: f32) -> f32 {
        let bond = match self {
            Self::Mortar => 0.85,
            Self::Bedding => 1.10,
            Self::Fastener => a.cohesion().min(b.cohesion()),
        };
        bond * (0.82 + 0.31 * tone)
    }
}
