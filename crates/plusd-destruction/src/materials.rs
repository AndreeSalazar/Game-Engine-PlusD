//! Local fracture defaults, not engineering strength data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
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

#[derive(Clone, Copy, Debug)]
pub struct Profile {
    pub density: f32,
    pub cohesion: f32,
    pub chip_at: f32,
    pub cuts: u8,
    pub depth: f32,
    pub interior: [f32; 3],
}

impl Profile {
    pub fn valid(self) -> bool {
        (100.0..=8000.0).contains(&self.density)
            && (0.15..=4.0).contains(&self.cohesion)
            && (0.2..=8.0).contains(&self.chip_at)
            && self.cuts <= 4
            && (0.0..=0.52).contains(&self.depth)
            && (self.cuts == 0 || self.depth >= 0.06)
            && self.interior.into_iter().all(|v| (0.0..=1.0).contains(&v))
    }
}

#[derive(Clone, Copy)]
pub struct Profiles {
    entries: [Profile; 4],
    joints: [f32; 3],
}
impl Profiles {
    pub fn new(entries: [Profile; 4], joints: [f32; 3]) -> Option<Self> {
        (entries.iter().all(|p| p.valid()) && joints.iter().all(|x| (0.25..=3.0).contains(x)))
            .then_some(Self { entries, joints })
    }
    pub fn for_material(self, m: Material) -> Profile {
        self.entries[m as usize]
    }
    pub fn checkpoint_signature(self) -> u64 {
        let bits = self
            .entries
            .into_iter()
            .flat_map(|p| {
                [
                    p.density.to_bits(),
                    p.cohesion.to_bits(),
                    p.chip_at.to_bits(),
                    u32::from(p.cuts),
                    p.depth.to_bits(),
                    p.interior[0].to_bits(),
                    p.interior[1].to_bits(),
                    p.interior[2].to_bits(),
                ]
            })
            .chain(self.joints.map(f32::to_bits));
        bits.fold(0xcbf2_9ce4_8422_2325_u64, |h, v| {
            (h ^ u64::from(v)).wrapping_mul(0x100_0000_01b3)
        })
    }

    pub(crate) fn bond(self, a: Material, b: Material, tone: f32) -> f32 {
        let value = match a.joint(b) {
            Joint::Mortar => 0.85 * self.joints[0],
            Joint::Bedding => 1.10 * self.joints[1],
            Joint::Fastener => {
                self.for_material(a)
                    .cohesion
                    .min(self.for_material(b).cohesion)
                    * self.joints[2]
            }
        };
        value * (0.82 + 0.31 * tone)
    }
}
impl Default for Profiles {
    fn default() -> Self {
        Self {
            entries: [
                Profile {
                    density: 1750.,
                    cohesion: 0.85,
                    chip_at: 1.30,
                    cuts: 3,
                    depth: 0.44,
                    interior: [0.67, 0.26, 0.13],
                },
                Profile {
                    density: 2480.,
                    cohesion: 1.52,
                    chip_at: 1.60,
                    cuts: 4,
                    depth: 0.42,
                    interior: [0.50, 0.55, 0.62],
                },
                Profile {
                    density: 380.,
                    cohesion: 0.64,
                    chip_at: 1.40,
                    cuts: 3,
                    depth: 0.34,
                    interior: [0.68, 0.43, 0.19],
                },
                Profile {
                    density: 520.,
                    cohesion: 1.24,
                    chip_at: 4.0,
                    cuts: 0,
                    depth: 0.0,
                    interior: [0.24, 0.28, 0.30],
                },
            ],
            joints: [1.0; 3],
        }
    }
}

impl Material {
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
