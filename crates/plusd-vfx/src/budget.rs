//! Artist request versus explicit runtime admission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    pub orbit: usize,
    pub droplets: usize,
    pub trails: usize,
    pub contacts: usize,
    pub secondary_per_contact: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Low,
    Balanced,
    High,
}
impl Quality {
    pub const fn budget(self) -> Budget {
        match self {
            Self::Low => Budget {
                orbit: 12,
                droplets: 24,
                trails: 8,
                contacts: 4,
                secondary_per_contact: 1,
            },
            Self::Balanced => Budget {
                orbit: 24,
                droplets: 48,
                trails: 18,
                contacts: 8,
                secondary_per_contact: 2,
            },
            Self::High => Budget {
                orbit: 48,
                droplets: 96,
                trails: 48,
                contacts: 16,
                secondary_per_contact: 3,
            },
        }
    }
}
impl Budget {
    pub fn admit(self, request: Self) -> Self {
        Self {
            orbit: self.orbit.min(request.orbit),
            droplets: self.droplets.min(request.droplets),
            trails: self.trails.min(request.trails),
            contacts: self.contacts.min(request.contacts),
            secondary_per_contact: self
                .secondary_per_contact
                .min(request.secondary_per_contact),
        }
    }
    pub fn slots(self) -> Option<usize> {
        self.orbit
            .checked_add(self.droplets)?
            .checked_add(self.contacts.checked_mul(self.secondary_per_contact)?)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn budgets_are_monotonic_and_bounded() {
        let full = Quality::High.budget();
        let low = Quality::Low.budget().admit(full);
        let balanced = Quality::Balanced.budget().admit(full);
        assert_eq!(full.slots(), Some(192));
        assert_eq!(balanced.slots(), Some(88));
        assert_eq!(low.slots(), Some(40));
        assert_eq!(balanced.admit(low), low);
    }
    #[test]
    fn overflow_is_not_a_budget() {
        let bad = Budget {
            orbit: usize::MAX,
            droplets: 1,
            trails: 0,
            contacts: 0,
            secondary_per_contact: 0,
        };
        assert_eq!(bad.slots(), None);
    }
}
