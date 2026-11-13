#[derive(Clone, Copy)]
pub struct ConstructionConfig {
    pub wood: [f32; 2],
    pub wood_required: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BedWork {
    Unplaced,
    NeedsWood { remaining: u8 },
    NeedsHammer { strikes: u8 },
    Built,
}

pub(super) struct Construction {
    pub config: ConstructionConfig,
    pub work: BedWork,
    pub blueprint_selected: bool,
    pub wood_carried: u8,
}

impl Construction {
    pub fn new(config: ConstructionConfig) -> Option<Self> {
        (1..=16).contains(&config.wood_required).then_some(Self {
            config,
            work: BedWork::Unplaced,
            blueprint_selected: false,
            wood_carried: 0,
        })
    }

    pub fn wood_available(&self) -> bool {
        let needed = match self.work {
            BedWork::Unplaced => self.config.wood_required,
            BedWork::NeedsWood { remaining } => remaining,
            _ => 0,
        };
        self.wood_carried < needed
    }

    pub fn use_site(&mut self) {
        self.work = match self.work {
            BedWork::Unplaced => {
                self.blueprint_selected = false;
                BedWork::NeedsWood {
                    remaining: self.config.wood_required,
                }
            }
            BedWork::NeedsWood { remaining } => {
                let supplied = self.wood_carried.min(remaining);
                self.wood_carried -= supplied;
                match remaining - supplied {
                    0 => BedWork::NeedsHammer { strikes: 3 },
                    remaining => BedWork::NeedsWood { remaining },
                }
            }
            work => work,
        };
    }

    pub fn strike(&mut self) {
        if let BedWork::NeedsHammer { strikes } = self.work {
            self.work = if strikes == 1 {
                BedWork::Built
            } else {
                BedWork::NeedsHammer {
                    strikes: strikes - 1,
                }
            };
        }
    }
}
