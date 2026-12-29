//! LVH1: bounded, versioned visibility plan, inspired by OSOO/TELAR contracts.
//! Host-only prototype. GPU consumption is a separate future validation gate.
use super::VisibilitySelection;

const MAGIC: u32 = u32::from_le_bytes(*b"LVH1");
const WORDS: u32 = 12;
const VERSION: u32 = 1;
const IMMUTABLE: u32 = 1;
const RETRY_AFTER: u8 = 32;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Header([u32; 12]);

impl Header {
    pub(super) fn new(id: u64, indices: u32, leaves: usize, nodes: usize) -> Option<Self> {
        let leaves = u32::try_from(leaves).ok()?;
        let nodes = u32::try_from(nodes).ok()?;
        if id == 0
            || indices == 0
            || !indices.is_multiple_of(3)
            || leaves < 128
            || leaves > indices / 3
            || nodes == 0
            || u64::from(nodes) > 2 * u64::from(leaves) - 1
        {
            return None;
        }
        Some(Self([
            MAGIC,
            VERSION,
            WORDS,
            IMMUTABLE,
            id as u32,
            (id >> 32) as u32,
            indices,
            leaves,
            nodes,
            indices,
            0,
            0,
        ]))
    }

    pub(super) fn words(self) -> [u32; 12] {
        self.0
    }

    pub(super) fn valid_for(self, id: u64, indices: u32, leaves: usize, nodes: usize) -> bool {
        Self::new(id, indices, leaves, nodes).is_some_and(|expected| self == expected)
    }
}

type CameraKey = [[u32; 4]; 4];
pub(super) fn camera_key(camera: &[[f32; 4]; 4]) -> Option<CameraKey> {
    if camera.iter().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    Some(camera.map(|row| row.map(f32::to_bits)))
}

pub(super) struct Plan {
    pub header: Header,
    cached: Option<(CameraKey, VisibilitySelection)>,
    cooldown: u8,
}

impl Plan {
    pub(super) fn new(header: Header) -> Self {
        Self {
            header,
            cached: None,
            cooldown: 0,
        }
    }

    pub(super) fn cached(&self, key: CameraKey) -> Option<VisibilitySelection> {
        self.cached
            .as_ref()
            .filter(|(old, _)| *old == key)
            .map(|(_, selection)| {
                let mut result = selection.clone();
                result.tested = 0;
                result.reused = true;
                result
            })
    }

    pub(super) fn hierarchical(&mut self) -> bool {
        if self.cooldown == 0 {
            true
        } else {
            self.cooldown -= 1;
            false
        }
    }

    pub(super) fn publish(&mut self, key: CameraKey, selection: &VisibilitySelection) {
        if selection.hierarchical && selection.tested > selection.available {
            self.cooldown = RETRY_AFTER;
        }
        self.cached = Some((key, selection.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn header_rejects_stale_generation_count_and_reserved_word() {
        let h = Header::new(0x1_20000000, 38400, 128, 31).unwrap();
        assert!(h.valid_for(0x1_20000000, 38400, 128, 31));
        assert!(!h.valid_for(0x1_20000001, 38400, 128, 31));
        assert!(!h.valid_for(0x1_20000000, 38403, 128, 31));
        let mut bad = h;
        bad.0[11] = 1;
        assert!(!bad.valid_for(0x1_20000000, 38400, 128, 31));
        assert!(Header::new(1, 384, 128, 256).is_none());
        assert!(Header::new(1, 383, 128, 31).is_none());
    }

    #[test]
    fn exact_camera_reuse_and_bounded_reprobe_never_change_range() {
        let mut plan = Plan::new(Header::new(1, 384, 128, 31).unwrap());
        let mut camera = [[0.0; 4]; 4];
        let key = camera_key(&camera).unwrap();
        assert!(plan.cached(key).is_none());
        assert!(plan.hierarchical());
        let selection = VisibilitySelection {
            ranges: super::super::VisibilityRanges::Resident(vec![(0, 3)].into()),
            tested: 160,
            available: 128,
            hierarchical: true,
            reused: false,
        };
        plan.publish(key, &selection);
        let reused = plan.cached(key).unwrap();
        assert_eq!(&*reused.ranges, &[(0, 3)]);
        assert_eq!(reused.tested, 0);
        assert!(reused.reused);
        camera[0][0] = 0.1;
        assert!(plan.cached(camera_key(&camera).unwrap()).is_none());
        for _ in 0..32 {
            assert!(!plan.hierarchical());
        }
        assert!(plan.hierarchical());
        camera[0][0] = f32::NAN;
        assert!(camera_key(&camera).is_none());
    }
}
