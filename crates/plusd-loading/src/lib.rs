//! PlusD loading policy: deterministic predictive priority and bounded CPU staging.
//! No Vulkan, file I/O or thread dependency. The caller owns decoding, uploads and fences.
#![forbid(unsafe_code)]

pub mod assets;
pub mod gpu;
pub mod payload;
pub mod visual_priority;
use std::{cmp::Ordering, collections::BTreeMap};

#[derive(Clone, Copy, Debug)]
pub struct Corridor {
    pub current: [f32; 2],
    pub forecast: [f32; 2],
}
#[derive(Clone, Copy, Debug)]
pub struct Rank {
    class: u8,
    eta: f32,
    distance: f32,
    pub id: usize,
}
impl Rank {
    /// Strict class promotion avoids thrashing between similar-distance candidates.
    pub fn deadline_fraction(&self) -> Option<f32> {
        (!self.speculative()).then_some(self.eta)
    }
    pub fn speculative(&self) -> bool {
        self.class == 2
    }
    pub fn more_urgent(&self, other: &Self) -> bool {
        self.class < other.class
    }
    pub fn compare(&self, other: &Self) -> Ordering {
        self.class
            .cmp(&other.class)
            .then(self.eta.total_cmp(&other.eta))
            .then(self.distance.total_cmp(&other.distance))
            .then(self.id.cmp(&other.id))
    }
}
fn valid(bounds: [f32; 4], route: Corridor) -> bool {
    bounds
        .iter()
        .chain(&route.current)
        .chain(&route.forecast)
        .all(|v| v.is_finite())
        && bounds[0] <= bounds[2]
        && bounds[1] <= bounds[3]
}
pub fn distance(bounds: [f32; 4], point: [f32; 2]) -> Option<f32> {
    if !valid(
        bounds,
        Corridor {
            current: point,
            forecast: point,
        },
    ) {
        return None;
    }
    let [x, z, xx, zz] = bounds;
    Some((point[0] - point[0].clamp(x, xx)).hypot(point[1] - point[1].clamp(z, zz)))
}
// Slab intersection with conservatively expanded AABB: diagonal corner admission
// may prefetch early, never replace the exact runtime residency distance.
fn entry(bounds: [f32; 4], route: Corridor, radius: f32) -> Option<f32> {
    let (mut lo, mut hi) = (0f32, 1f32);
    for axis in 0..2 {
        let a = route.current[axis];
        let d = route.forecast[axis] - a;
        let lower = bounds[axis] - radius;
        let upper = bounds[axis + 2] + radius;
        if !d.is_finite() || !lower.is_finite() || !upper.is_finite() {
            return None;
        }
        if d == 0. {
            if a < lower || a > upper {
                return None;
            }
        } else {
            let x = (lower - a) / d;
            let y = (upper - a) / d;
            lo = lo.max(x.min(y));
            hi = hi.min(x.max(y));
            if lo > hi {
                return None;
            }
        }
    }
    Some(lo)
}
pub fn rank(
    id: usize,
    bounds: [f32; 4],
    route: Corridor,
    load_radius: f32,
    prefetch_radius: f32,
) -> Option<Rank> {
    if !valid(bounds, route)
        || !load_radius.is_finite()
        || !prefetch_radius.is_finite()
        || load_radius < 0.
        || prefetch_radius < load_radius
    {
        return None;
    }
    let current = distance(bounds, route.current)?;
    let forecast = distance(bounds, route.forecast)?;
    let (class, eta) = if current <= load_radius {
        (0, 0.)
    } else if let Some(t) = entry(bounds, route, load_radius) {
        (1, t)
    } else {
        (2, entry(bounds, route, prefetch_radius)?)
    };
    Some(Rank {
        class,
        eta,
        distance: current.min(forecast),
        id,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket {
    pub id: usize,
    serial: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Completion {
    Ready,
    Discarded,
    EstimateExceeded,
    Stale,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    pub ready_bytes: usize,
    pub reserved_bytes: usize,
    pub ready: usize,
    pub pending: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdmissionLimits {
    pub bytes: usize,
    pub workers: usize,
}
/// Reserves peak decode estimate as well as a ready slot before sending work.
/// A cancelled in-flight job owns its reservation until acknowledged.
pub struct Budget {
    bytes: usize,
    slots: usize,
    workers: usize,
    serial: u64,
    admission: AdmissionLimits,
    ready: BTreeMap<usize, usize>,
    pending: BTreeMap<usize, (Ticket, usize)>,
    ready_bytes: usize,
    reserved_bytes: usize,
    peak_bytes: usize,
}
impl Budget {
    pub fn new(bytes: usize, slots: usize, workers: usize) -> Option<Self> {
        if bytes == 0 || slots == 0 || workers == 0 || workers > slots {
            return None;
        }
        Some(Self {
            bytes,
            slots,
            workers,
            serial: 0,
            admission: AdmissionLimits { bytes, workers },
            ready: BTreeMap::new(),
            pending: BTreeMap::new(),
            ready_bytes: 0,
            reserved_bytes: 0,
            peak_bytes: 0,
        })
    }
    /// Lower quotas only affect new optional reservations. Completed and in-flight
    /// work retains accounting and ownership until take/finish acknowledges it.
    /// Never exceed the originally configured limits (or create new threads).
    pub fn set_admission(&mut self, bytes: usize, workers: usize) -> AdmissionLimits {
        self.admission = AdmissionLimits {
            bytes: bytes.min(self.bytes),
            workers: workers.min(self.workers),
        };
        self.admission
    }
    pub fn admission(&self) -> AdmissionLimits {
        self.admission
    }
    pub fn peak_bytes(&self) -> usize {
        self.peak_bytes
    }
    pub fn usage(&self) -> Usage {
        Usage {
            ready_bytes: self.ready_bytes,
            reserved_bytes: self.reserved_bytes,
            ready: self.ready.len(),
            pending: self.pending.len(),
        }
    }
    pub fn contains(&self, id: usize) -> bool {
        self.ready.contains_key(&id) || self.pending.contains_key(&id)
    }
    pub fn worker_available(&self) -> bool {
        self.pending.len() < self.admission.workers
    }
    pub fn has_capacity(&self) -> bool {
        self.pending.len() < self.admission.workers
            && self.pending.len() + self.ready.len() < self.slots
            && self.ready_bytes + self.reserved_bytes < self.admission.bytes
    }
    pub fn can_reserve(&self, id: usize, estimate: usize) -> bool {
        estimate > 0
            && !self.contains(id)
            && self.pending.len() < self.admission.workers
            && self.pending.len() + self.ready.len() < self.slots
            && self
                .ready_bytes
                .checked_add(self.reserved_bytes)
                .and_then(|n| n.checked_add(estimate))
                .is_some_and(|n| n <= self.admission.bytes)
    }
    pub fn reserve(&mut self, id: usize, estimate: usize) -> Option<Ticket> {
        if !self.can_reserve(id, estimate) {
            return None;
        }
        self.serial = self.serial.checked_add(1)?;
        let t = Ticket {
            id,
            serial: self.serial,
        };
        self.pending.insert(id, (t, estimate));
        self.reserved_bytes += estimate;
        self.peak_bytes = self.peak_bytes.max(self.ready_bytes + self.reserved_bytes);
        Some(t)
    }
    pub fn finish(&mut self, t: Ticket, actual: usize, keep: bool) -> Completion {
        let Some(&(current, estimate)) = self.pending.get(&t.id) else {
            return Completion::Stale;
        };
        if current != t {
            return Completion::Stale;
        }
        self.pending.remove(&t.id);
        self.reserved_bytes -= estimate;
        if !keep {
            return Completion::Discarded;
        }
        if actual == 0 || actual > estimate {
            return Completion::EstimateExceeded;
        }
        self.ready.insert(t.id, actual);
        self.ready_bytes += actual;
        Completion::Ready
    }
    pub fn take(&mut self, id: usize) -> Option<usize> {
        let size = self.ready.remove(&id)?;
        self.ready_bytes -= size;
        Some(size)
    }
}
/// Conservative transient estimate for validated ASH source bytes, not a GPU or
/// process-RAM limit. A changed source size must be revalidated before decode.
pub fn ash_reservation(file_bytes: u64) -> Option<usize> {
    if file_bytes < 12 {
        return None;
    }
    usize::try_from(file_bytes)
        .ok()?
        .checked_mul(3)?
        .checked_add(64 * 1024)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crossing_between_endpoints_is_not_missed() {
        let r = Corridor {
            current: [-200., 0.],
            forecast: [200., 0.],
        };
        assert!(rank(1, [-1., -1., 1., 1.], r, 8., 128.).is_some());
        assert_eq!(distance([-1., -1., 1., 1.], r.current), Some(199.));
        assert_eq!(distance([-1., -1., 1., 1.], r.forecast), Some(199.));
        assert!(rank(2, [-1., 300., 1., 301.], r, 8., 128.).is_none());
    }
    #[test]
    fn deadline_beats_near_noncritical() {
        let r = Corridor {
            current: [0., 0.],
            forecast: [100., 0.],
        };
        let on = rank(5, [80., 0., 82., 1.], r, 10., 128.).unwrap();
        let off = rank(1, [0., 12., 1., 13.], r, 10., 128.).unwrap();
        assert_eq!(on.compare(&off), Ordering::Less);
    }
    #[test]
    fn invalid_coordinates_fail_closed() {
        let r = Corridor {
            current: [f32::NAN, 0.],
            forecast: [0., 0.],
        };
        assert!(rank(0, [0., 0., 1., 1.], r, 0., 128.).is_none());
        assert!(
            rank(
                0,
                [2., 0., 1., 1.],
                Corridor {
                    current: [0.; 2],
                    forecast: [0.; 2]
                },
                0.,
                128.
            )
            .is_none()
        );
    }
    #[test]
    fn shrink_does_not_release_existing_reservations() {
        let mut b = Budget::new(100, 4, 2).unwrap();
        let a = b.reserve(1, 60).unwrap();
        let c = b.reserve(2, 30).unwrap();
        assert_eq!(
            b.set_admission(20, 0),
            AdmissionLimits {
                bytes: 20,
                workers: 0
            }
        );
        assert_eq!(b.usage().reserved_bytes, 90);
        assert!(!b.worker_available());
        assert!(b.reserve(3, 1).is_none());
        assert_eq!(b.finish(a, 55, true), Completion::Ready);
        assert_eq!(b.finish(c, 0, false), Completion::Discarded);
        assert_eq!(b.usage().ready_bytes, 55);
        assert_eq!(b.usage().reserved_bytes, 0);
        assert!(b.reserve(3, 1).is_none());
        assert_eq!(b.take(1), Some(55));
        assert_eq!(
            b.set_admission(200, 99),
            AdmissionLimits {
                bytes: 100,
                workers: 2
            }
        );
        assert!(b.reserve(3, 100).is_some());
    }
    #[test]
    fn lower_limit_prevents_admission_without_affecting_existing_ready() {
        let mut b = Budget::new(100, 4, 3).unwrap();
        let a = b.reserve(1, 60).unwrap();
        assert_eq!(b.finish(a, 50, true), Completion::Ready);
        b.set_admission(60, 1);
        assert!(b.reserve(2, 11).is_none());
        let c = b.reserve(2, 10).unwrap();
        assert!(!b.worker_available());
        assert_eq!(b.finish(c, 10, true), Completion::Ready);
        assert_eq!(b.usage().ready_bytes, 60);
        assert!(b.reserve(3, 1).is_none());
    }
    #[test]
    fn reserved_slots_and_bytes_are_bounded() {
        let mut b = Budget::new(100, 3, 2).unwrap();
        let a = b.reserve(1, 60).unwrap();
        let c = b.reserve(2, 40).unwrap();
        assert!(b.reserve(3, 1).is_none());
        assert_eq!(b.usage().reserved_bytes, 100);
        assert_eq!(b.finish(a, 30, true), Completion::Ready);
        assert!(b.reserve(3, 31).is_none());
        let d = b.reserve(3, 30).unwrap();
        assert_eq!(b.finish(c, 0, false), Completion::Discarded);
        assert_eq!(b.finish(d, 31, true), Completion::EstimateExceeded);
        assert_eq!(b.take(1), Some(30));
        assert_eq!(b.usage().ready_bytes, 0);
    }
    #[test]
    fn stale_ack_cannot_release_new_ticket() {
        let mut b = Budget::new(100, 2, 2).unwrap();
        let a = b.reserve(1, 50).unwrap();
        assert_eq!(b.finish(a, 0, false), Completion::Discarded);
        let c = b.reserve(1, 60).unwrap();
        assert_eq!(b.finish(a, 10, true), Completion::Stale);
        assert_eq!(b.usage().reserved_bytes, 60);
        assert_eq!(b.finish(c, 10, true), Completion::Ready);
    }
    #[test]
    fn overflow_and_zero_bounds_rejected() {
        assert!(ash_reservation(u64::MAX).is_none());
        assert!(ash_reservation(0).is_none());
        assert!(Budget::new(0, 1, 1).is_none());
        assert!(Budget::new(100, 2, 3).is_none());
    }
}
