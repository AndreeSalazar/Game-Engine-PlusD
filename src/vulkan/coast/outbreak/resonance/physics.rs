//! M24 artist profile. Cosmetic world-space droplets, independent of encounter damage.
//! Eight 120 Hz substeps per 15 Hz encounter tick; no simulation on render calls.
use super::{IMPACT, V, fx::Batch};
use plusd_vfx::{
    budget::{Budget, Quality},
    motion::{Body, Floor, Step},
    pool::Pool,
};
use serde::Deserialize;
use std::f32::consts::TAU;
const DT: f32 = 1.0 / 120.0;
const CAP: usize = 192;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Physics {
    version: u8,
    seed: u32,
    substeps_per_frame: u8,
    gravity: f32,
    drag: f32,
    restitution: f32,
    surface_friction: f32,
    entorno_suelo: f32,
    orbit_count: usize,
    droplet_count: usize,
    trail_count: usize,
    splash_limit: usize,
    splash_particles_per_contact: usize,
    quality: Option<ProfileQuality>,
}
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ProfileQuality {
    Low,
    Balanced,
    High,
}
impl Physics {
    fn budget(&self) -> Budget {
        let tier = match self.quality.unwrap_or(ProfileQuality::High) {
            ProfileQuality::Low => Quality::Low,
            ProfileQuality::Balanced => Quality::Balanced,
            ProfileQuality::High => Quality::High,
        };
        tier.budget().admit(Budget {
            orbit: self.orbit_count,
            droplets: self.droplet_count,
            trails: self.trail_count,
            contacts: self.splash_limit,
            secondary_per_contact: self.splash_particles_per_contact,
        })
    }
    pub(super) fn valid(&self) -> bool {
        self.version == 1
            && self.substeps_per_frame == 5
            && (0.0..=20.0).contains(&self.gravity)
            && (0.0..=4.0).contains(&self.drag)
            && (0.0..=0.6).contains(&self.restitution)
            && (0.0..=1.0).contains(&self.surface_friction)
            && (0.0..=0.10).contains(&self.entorno_suelo)
            && (1..=48).contains(&self.orbit_count)
            && (1..=96).contains(&self.droplet_count)
            && self.trail_count <= 48
            && self.splash_limit <= 16
            && self.splash_particles_per_contact <= 3
    }
}
#[derive(Default)]
pub(super) struct State {
    particles: Pool<Particle, CAP>,
    rings: Pool<Ring, 16>,
    stats: Stats,
}
#[derive(Default)]
struct Stats {
    primary: usize,
    secondary: usize,
    contacts: usize,
    peak: usize,
    logged: bool,
}
struct Particle {
    p: V,
    v: V,
    prev: V,
    r: f32,
    age: f32,
    life: f32,
    kind: u8,
    seed: u32,
    hit: bool,
}
struct Ring {
    p: V,
    age: f32,
}
fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: V, b: f32) -> V {
    a.map(|x| x * b)
}
fn len(a: V) -> f32 {
    a.iter().map(|x| x * x).sum::<f32>().sqrt()
}
fn norm(a: V) -> V {
    mul(a, 1. / len(a).max(1e-5))
}
fn noise(mut n: u32) -> f32 {
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}
fn integrate(q: &mut Particle, step: Step, force: V) -> Option<V> {
    let mut body = Body {
        position: q.p,
        velocity: q.v,
        radius: q.r,
        contacted: q.hit,
    };
    let Ok(hit) = step.advance(&mut body, force) else {
        q.age = q.life;
        return None;
    };
    q.p = body.position;
    q.v = body.velocity;
    q.hit = body.contacted;
    hit
}
impl State {
    pub(super) fn visible(&self) -> bool {
        !self.particles.is_empty() || !self.rings.is_empty()
    }
    fn spawn(&mut self, cfg: &Physics, center: V, yaw: f32, kind: u8, offset: usize, count: usize) {
        let (s, c) = yaw.sin_cos();
        for id in offset..offset + count {
            if self.particles.len() >= CAP {
                break;
            }
            let seed = cfg
                .seed
                .wrapping_add(id as u32 * 193)
                .wrapping_add(kind as u32 * 131);
            let a = TAU * noise(seed);
            let (sn, cs) = a.sin_cos();
            let r = if kind == 0 {
                1.0 + noise(seed + 1) * 1.1
            } else {
                0.5 + noise(seed + 1) * 0.85
            };
            let radial = [cs * c, sn, -cs * s];
            let tangent = [-sn * c, cs, sn * s];
            let p = add(center, mul(radial, r));
            let v = if kind == 0 {
                add(mul(radial, -1.5), mul(tangent, 1.1 + noise(seed + 2)))
            } else {
                add(
                    mul(tangent, 0.35 + noise(seed + 2) * 0.65),
                    [0., -0.2 - noise(seed + 3), 0.],
                )
            };
            let radius = if kind == 0 {
                0.018 + 0.013 * noise(seed + 4)
            } else {
                0.026 + 0.024 * noise(seed + 4)
            };
            let life = if kind == 0 {
                0.6 + noise(seed + 5) * 0.35
            } else {
                1.2 + noise(seed + 5) * 0.65
            };
            let admitted = self.particles.admit(Particle {
                p,
                v,
                prev: p,
                r: radius,
                age: 0.,
                life,
                kind,
                seed,
                hit: false,
            });
            if admitted {
                self.stats.primary += 1;
            }
        }
    }
    pub(super) fn step(
        &mut self,
        cfg: &Physics,
        tick: u16,
        center: V,
        yaw: f32,
        gravity: f32,
    ) -> bool {
        if tick == 1 {
            self.stats = Stats::default();
        }
        if !self.visible() && tick != 7 && !(IMPACT..IMPACT + 4).contains(&tick) {
            return false;
        }
        let budget = cfg.budget();
        let floor = Floor {
            height: cfg.entorno_suelo,
            restitution: cfg.restitution,
            friction: cfg.surface_friction,
        };
        let (Some(orbit_step), Some(drop_step)) = (
            Step::new(120, gravity * 0.2, cfg.drag, floor),
            Step::new(120, gravity, cfg.drag, floor),
        ) else {
            return false;
        };
        if tick == 7 {
            self.spawn(cfg, center, yaw, 0, 0, budget.orbit);
        }
        // Stagger births over four encounter ticks. They are visual-only.
        if (IMPACT..IMPACT + 4).contains(&tick) {
            let i = (tick - IMPACT) as usize;
            let a = budget.droplets * i / 4;
            let b = budget.droplets * (i + 1) / 4;
            self.spawn(cfg, center, yaw, 1, a, b - a);
        }
        let changed = self.visible();
        for q in self.particles.iter_mut() {
            q.prev = q.p;
        }
        let mut hits = [([0.; 3], 0u32); 16];
        for _ in 0..8 {
            let mut hit_count = 0;
            for q in self.particles.iter_mut() {
                q.age += DT;
                if q.age >= q.life {
                    continue;
                }
                let force = if q.kind == 0 {
                    let to = sub(center, q.p);
                    let toward = mul(norm(to), (len(to) * 3.).min(5.));
                    add(toward, [-to[2] * 0.5, 0., to[0] * 0.5])
                } else {
                    [0., 0., 0.]
                };
                let step = if q.kind == 0 { orbit_step } else { drop_step };
                if let Some(p) = integrate(q, step, force)
                    && q.kind == 1
                {
                    self.stats.contacts += 1;
                    if self.stats.contacts <= budget.contacts && hit_count < hits.len() {
                        hits[hit_count] = (p, q.seed);
                        hit_count += 1;
                    }
                }
            }
            self.particles.retain(|q| q.age < q.life);
            for &(p, seed) in &hits[..hit_count] {
                let _ = self.rings.admit(Ring { p, age: 0. });
                for j in 0..budget.secondary_per_contact {
                    if self.particles.len() >= CAP {
                        break;
                    }
                    let a = TAU * noise(seed.wrapping_add(j as u32 + 91));
                    let (sn, cs) = a.sin_cos();
                    let r = 0.013;
                    let p = [p[0], cfg.entorno_suelo + r + 0.004, p[2]];
                    let admitted = self.particles.admit(Particle {
                        p,
                        prev: p,
                        v: [cs * 0.55, 0.75, sn * 0.55],
                        r,
                        age: 0.,
                        life: 0.32,
                        kind: 2,
                        seed: seed.wrapping_add(j as u32),
                        hit: false,
                    });
                    if admitted {
                        self.stats.secondary += 1;
                    }
                }
            }
            for r in self.rings.iter_mut() {
                r.age += DT;
            }
            self.rings.retain(|r| r.age < 0.5);
            self.stats.peak = self.stats.peak.max(self.particles.len());
        }
        if tick > IMPACT + 4 && !self.visible() && self.stats.primary > 0 && !self.stats.logged {
            eprintln!(
                "PlusD VFX physical: primary={} secondary={} contacts={} peak={}",
                self.stats.primary, self.stats.secondary, self.stats.contacts, self.stats.peak
            );
            self.stats.logged = true;
        }
        changed || self.visible()
    }
    pub(super) fn draw(&self, cfg: &Physics, fx: &mut Batch) {
        let mut trail = 0;
        let budget = cfg.budget();
        for q in self.particles.iter() {
            let fade = (q.age * 8.).min((q.life - q.age) * 6.).clamp(0., 1.);
            if fade <= 0.001 {
                continue;
            }
            let rgb = if q.kind == 0 && q.seed.is_multiple_of(7) {
                [0.12, 1.6, 1.9]
            } else if q.seed.is_multiple_of(4) {
                [1.7, 0.11, 0.12]
            } else {
                [0.36, 0.012, 0.035]
            };
            let tail = if trail < budget.trails && q.kind != 2 {
                trail += 1;
                mul(sub(q.p, q.prev), 1.15)
            } else {
                mul(q.v, 0.012)
            };
            fx.spark(q.p, tail, q.r * fade, rgb);
        }
        for r in self.rings.iter() {
            let u = r.age / 0.5;
            let radius = 0.025 + u * 0.46;
            let alpha = 1. - u;
            for j in 0..16 {
                let point = |i: u32| {
                    let a = TAU * i as f32 / 16.;
                    [
                        r.p[0] + radius * a.cos(),
                        cfg.entorno_suelo + 0.016,
                        r.p[2] + radius * a.sin(),
                    ]
                };
                fx.ribbon(
                    point(j),
                    point(j + 1),
                    0.01 * alpha,
                    [1.6 * alpha, 0.14 * alpha, 0.03 * alpha],
                );
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn cfg() -> Physics {
        serde_json::from_str(r#"{"version":1,"seed":2142,"substeps_per_frame":5,"gravity":9.81,"drag":0.65,"restitution":0.24,"surface_friction":0.48,"entorno_suelo":0.006,"orbit_count":48,"droplet_count":96,"trail_count":36,"splash_limit":16,"splash_particles_per_contact":3}"#).unwrap()
    }
    #[test]
    fn balanced_does_not_change_artist_profile_and_respects_admission() {
        let mut c = cfg();
        c.quality = Some(ProfileQuality::Balanced);
        assert_eq!(c.droplet_count, 96);
        let mut s = State::default();
        for t in 1..105 {
            s.step(&c, t, [0., 2.4, 0.], 0., c.gravity);
        }
        assert_eq!(s.stats.primary, 72);
        assert!(s.stats.secondary <= 16 && s.stats.peak <= 88);
        assert!(!s.visible());
    }
    #[test]
    fn physics_budget_ground_and_lifetime() {
        let c = cfg();
        assert!(c.valid());
        let mut s = State::default();
        for t in 1..105 {
            s.step(&c, t, [0., 2.4, 0.], 0., c.gravity);
            assert!(s.particles.len() <= CAP);
            for p in s.particles.iter() {
                assert!(
                    p.p[1] >= c.entorno_suelo + p.r - 1e-5 && p.p.iter().all(|x| x.is_finite())
                );
            }
        }
        assert_eq!(s.stats.primary, 144);
        assert!(s.stats.contacts > 0 && s.stats.secondary <= 48);
        assert!(!s.visible());
    }
}
