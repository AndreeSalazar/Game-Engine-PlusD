//! LVC: visual representation policy, not a renderer or physics authority.
#![forbid(unsafe_code)]
pub mod post_lod;
pub mod priority;
pub mod rt_baked;
pub mod temporal;
pub mod world_frame;
#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub enum Tier {
    Low,
    Medium,
    High,
}
impl Tier {
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];
    fn index(self) -> usize {
        self as usize
    }
}
/// Errors are author-certified deviations from the same full-detail reference,
/// in world metres. Bytes are candidate geometry payload, not driver allocation.
#[derive(Debug, Clone, Copy)]
pub struct Variant {
    pub key: u64,
    pub error_m: f64,
    pub bytes: u64,
}
#[derive(Debug, Clone, Copy)]
pub struct Chain {
    variants: [Variant; 3],
}
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Error {
    InvalidChain,
    InvalidView,
    InvalidPolicy,
    InvalidTime,
    Stale,
    Busy,
    Overflow,
}
impl Chain {
    pub fn new(variants: [Variant; 3]) -> Result<Self, Error> {
        let [a, b, c] = variants;
        if variants
            .iter()
            .any(|v| !v.error_m.is_finite() || v.error_m < 0. || v.bytes == 0)
            || a.key == b.key
            || a.key == c.key
            || b.key == c.key
            || a.error_m < b.error_m
            || b.error_m < c.error_m
            || c.error_m != 0.
            || a.bytes > b.bytes
            || b.bytes > c.bytes
        {
            return Err(Error::InvalidChain);
        }
        Ok(Self { variants })
    }
    pub fn variant(self, tier: Tier) -> Variant {
        self.variants[tier.index()]
    }
}
/// Positive view-axis depth of closest point in conservative bounds. Caller
/// accounts for frustum, occlusion, off-axis projection and camera orientation.
#[derive(Debug, Clone, Copy)]
pub struct View {
    pub near_depth_m: f64,
    pub height_px: u32,
    pub vertical_fov_rad: f64,
}
impl View {
    pub fn pixels_per_metre(self) -> Result<f64, Error> {
        if !self.near_depth_m.is_finite()
            || self.height_px == 0
            || !(0.01..3.13).contains(&self.vertical_fov_rad)
        {
            return Err(Error::InvalidView);
        }
        // Eye intersects/approaches the bounds: request reference detail.
        if self.near_depth_m <= 0.01 {
            return Ok(f64::INFINITY);
        }
        Ok(f64::from(self.height_px)
            / (2. * (self.vertical_fov_rad * 0.5).tan() * self.near_depth_m))
    }
}
#[derive(Debug, Clone, Copy)]
pub struct Policy {
    promote_px: f64,
    demote_px: f64,
    fade_seconds: f64,
}
impl Policy {
    pub fn new(promote_px: f64, demote_px: f64, fade_seconds: f64) -> Result<Self, Error> {
        if !promote_px.is_finite()
            || !demote_px.is_finite()
            || !fade_seconds.is_finite()
            || demote_px <= 0.
            || promote_px <= demote_px
            || !(0.05..=2.).contains(&fade_seconds)
        {
            return Err(Error::InvalidPolicy);
        }
        Ok(Self {
            promote_px,
            demote_px,
            fade_seconds,
        })
    }
    /// Use actual and predicted view; prediction may promote but never lower quality.
    pub fn desired(
        self,
        chain: Chain,
        active: Tier,
        actual: View,
        predicted: Option<View>,
    ) -> Result<Tier, Error> {
        let mut p = actual.pixels_per_metre()?;
        if let Some(v) = predicted {
            p = p.max(v.pixels_per_metre()?);
        }
        if !p.is_finite() {
            return Ok(Tier::High);
        }
        let error = |t| chain.variant(t).error_m * p;
        let desired = Tier::ALL
            .into_iter()
            .find(|&t| error(t) <= self.promote_px)
            .unwrap_or(Tier::High);
        if desired >= active {
            return Ok(desired);
        }
        // Demote only to tiers inside a stricter threshold.
        Ok(Tier::ALL
            .into_iter()
            .find(|&t| t < active && error(t) <= self.demote_px)
            .unwrap_or(active))
    }
}
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Ticket {
    pub generation: u64,
    pub tier: Tier,
}
#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    Loading(Ticket),
    Fade { ticket: Ticket, progress: f64 },
    Retire(Ticket),
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Draw {
    pub base: Tier,
    pub next: Option<Tier>,
    pub mix: f64,
}
/// Complementary screen-door mask oracle: same seed/sample for both draws.
/// Only valid for opaque compatible coverage (not glass, particles, or shadows).
pub fn mask(sample: u32, mix: f64) -> (bool, bool) {
    let next = f64::from(sample) / 4294967296. < mix.clamp(0., 1.);
    (!next, next)
}
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Admission {
    Unchanged,
    Busy,
    Budget,
    Request(Ticket),
}
/// One object. Base is already resident when constructed. Caller supplies
/// total allowed overlapping payload for this object from global Loader budget.
/// No extra reservation is granted until release is acknowledged after its fence.
pub struct Controller {
    chain: Chain,
    active: Tier,
    phase: Phase,
    generation: u64,
    policy: Policy,
}
impl Controller {
    pub fn new(chain: Chain, active: Tier, policy: Policy) -> Self {
        Self {
            chain,
            active,
            phase: Phase::Idle,
            generation: 0,
            policy,
        }
    }
    pub fn active(&self) -> Tier {
        self.active
    }
    pub fn draw(&self) -> Draw {
        match self.phase {
            Phase::Fade { ticket, progress } => Draw {
                base: self.active,
                next: Some(ticket.tier),
                mix: progress * progress * (3. - 2. * progress),
            },
            _ => Draw {
                base: self.active,
                next: None,
                mix: 0.,
            },
        }
    }
    pub fn reserved_bytes(&self) -> Result<u64, Error> {
        let other = match self.phase {
            Phase::Idle => 0,
            Phase::Loading(t) | Phase::Retire(t) | Phase::Fade { ticket: t, .. } => {
                self.chain.variant(t.tier).bytes
            }
        };
        self.chain
            .variant(self.active)
            .bytes
            .checked_add(other)
            .ok_or(Error::Overflow)
    }
    pub fn request(&mut self, desired: Tier, cap: u64) -> Result<Admission, Error> {
        if self.phase != Phase::Idle {
            return Ok(Admission::Busy);
        }
        if desired == self.active {
            return Ok(Admission::Unchanged);
        }
        let total = self
            .chain
            .variant(self.active)
            .bytes
            .checked_add(self.chain.variant(desired).bytes)
            .ok_or(Error::Overflow)?;
        if total > cap {
            return Ok(Admission::Budget);
        }
        self.generation = self.generation.checked_add(1).ok_or(Error::Overflow)?;
        let t = Ticket {
            generation: self.generation,
            tier: desired,
        };
        self.phase = Phase::Loading(t);
        Ok(Admission::Request(t))
    }
    /// V3 atomic replacement after successful installation. V4 uses ready/advance.
    pub fn commit_atomic(&mut self, ticket: Ticket) -> Result<(), Error> {
        if self.phase != Phase::Loading(ticket) {
            return Err(Error::Stale);
        }
        let old = self.active;
        self.active = ticket.tier;
        self.phase = Phase::Retire(Ticket {
            generation: ticket.generation,
            tier: old,
        });
        Ok(())
    }

    /// Call only after decode, upload and synchronization are complete.
    /// If demand changed, discard via retirement rather than showing stale quality.
    pub fn ready(&mut self, ticket: Ticket, desired_now: Tier) -> Result<(), Error> {
        if self.phase != Phase::Loading(ticket) {
            return Err(Error::Stale);
        }
        self.phase = if ticket.tier == desired_now {
            Phase::Fade {
                ticket,
                progress: 0.,
            }
        } else {
            Phase::Retire(ticket)
        };
        Ok(())
    }
    /// Caller confirms failed/cancelled request has *no* outstanding resource.
    pub fn failed(&mut self, ticket: Ticket) -> Result<(), Error> {
        if self.phase != Phase::Loading(ticket) {
            return Err(Error::Stale);
        }
        self.phase = Phase::Idle;
        Ok(())
    }
    /// Advance by actual display time, independently of travel speed. Clamp a
    /// stall to 50ms so a late frame does not skip the entire visual transition.
    pub fn advance(&mut self, dt_seconds: f64) -> Result<(), Error> {
        if !dt_seconds.is_finite() || dt_seconds < 0. {
            return Err(Error::InvalidTime);
        }
        if let Phase::Fade { ticket, progress } = self.phase {
            let next = progress + dt_seconds.min(0.05) / self.policy.fade_seconds;
            if next >= 1. {
                let old = self.active;
                self.active = ticket.tier;
                self.phase = Phase::Retire(Ticket {
                    generation: ticket.generation,
                    tier: old,
                });
            } else {
                self.phase = Phase::Fade {
                    ticket,
                    progress: next,
                };
            }
        }
        Ok(())
    }
    pub fn retirement(&self) -> Option<Ticket> {
        if let Phase::Retire(t) = self.phase {
            Some(t)
        } else {
            None
        }
    }
    pub fn retired(&mut self, ticket: Ticket) -> Result<(), Error> {
        if self.phase != Phase::Retire(ticket) {
            return Err(Error::Stale);
        }
        self.phase = Phase::Idle;
        Ok(())
    }
}
#[cfg(test)]
mod tests;
