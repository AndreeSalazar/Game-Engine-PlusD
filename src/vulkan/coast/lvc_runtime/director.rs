//! Several base representations, one shared transition lane, no additional pool.
use super::{CAP, Cache, Error, Layer, Pilot, Present, Recipe, Window};
use plusd_lvc::{
    Tier,
    priority::{Camera, Demand, authored_weight, choose, defer_demotion, retain_medium},
};
use plusd_vulkan::TerrainView;
use serde_json::Value;
use std::{path::Path, time::Instant};
const MAX_CHAINS: usize = 16;
const BOOT_SOURCE: u64 = 4 * 1024 * 1024;
pub(in crate::coast) struct Director {
    pilots: Vec<Pilot>,
    cap: u64,
    owner: Option<usize>,
    booted: bool,
    previous: Option<(TerrainView, Instant)>,
    last_reserved: Option<u64>,
}
impl Director {
    pub(in crate::coast) fn parse(
        root: &Path,
        bytes: &[u8],
    ) -> Result<Option<Self>, Box<dyn Error>> {
        let v: Value = serde_json::from_slice(bytes)?;
        let cap = match std::env::var("PLUSD_LVC_CAP_BYTES") {
            Ok(s) => s.parse::<u64>()?.min(CAP),
            Err(std::env::VarError::NotPresent) => CAP,
            Err(e) => return Err(e.into()),
        };
        if cap == 0 {
            return Err("LVC cap zero".into());
        }
        let mut pilots = Vec::new();
        let mut source = 0u64;
        let mut base = 0u64;
        for (id, l) in v
            .get("layers")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            if let Some(recipe) = Recipe::parse(root, l)? {
                let c = &recipe.candidates[0];
                source = source
                    .checked_add(c.source_bytes)
                    .ok_or("LVC boot source overflow")?;
                base = base
                    .checked_add(c.gpu_bytes)
                    .ok_or("LVC boot payload overflow")?;
                if pilots.len() >= MAX_CHAINS
                    || source > BOOT_SOURCE
                    || c.source_bytes > 1024 * 1024
                    || base > cap
                {
                    return Err("LVC boot cohort exceeds verified pilot cap".into());
                }
                pilots.push(Pilot::new(id, recipe)?);
            }
        }
        if pilots.is_empty() {
            return Ok(None);
        }
        Ok(Some(Self {
            pilots,
            cap,
            owner: None,
            booted: false,
            previous: None,
            last_reserved: None,
        }))
    }
    pub(in crate::coast) fn ensure_base(
        &mut self,
        layers: &mut [Layer],
        present: &mut Present<Window>,
    ) -> Result<bool, Box<dyn Error>> {
        if !self.booted {
            let mut i = 0;
            while i < self.pilots.len() {
                if self.pilots[i].ensure_base(layers, present)? {
                    i += 1;
                } else {
                    self.pilots.remove(i);
                }
            }
            self.booted = true;
        } else {
            for p in &mut self.pilots {
                p.ensure_base(layers, present)?;
            }
        }
        Ok(!self.pilots.is_empty())
    }
    pub(in crate::coast) fn contains(&self, id: usize) -> bool {
        self.pilots.iter().any(|p| p.id == id)
    }
    fn reserved(&self) -> Result<u64, Box<dyn Error>> {
        self.pilots.iter().try_fold(0u64, |s, p| {
            let n = p
                .controller
                .reserved_bytes()
                .map_err(|e| format!("{e:?}"))?;
            s.checked_add(n)
                .ok_or_else(|| "LVC common budget overflow".into())
        })
    }
    fn report(&mut self) -> Result<(), Box<dyn Error>> {
        let total = self.reserved()?;
        if total > self.cap {
            return Err("LVC shared payload cap exceeded".into());
        }
        if self.last_reserved != Some(total) {
            eprintln!(
                "LVC_GLOBAL reserved={total} cap={} objects={}",
                self.cap,
                self.pilots.len()
            );
            self.last_reserved = Some(total);
        }
        Ok(())
    }
    pub(in crate::coast) fn update(
        &mut self,
        cache: &mut Cache,
        present: &mut Present<Window>,
        allow_gpu: bool,
        pos: [f32; 2],
        forecast: [f32; 2],
    ) -> Result<(), Box<dyn Error>> {
        let [width, height] = present.extent();
        let reflection = present.planar_water_level().map(f64::from);
        let now = Instant::now();
        let pair = present.previous_scene_view().map(|(v, _)| {
            let pred = predict(v, self.previous, now, pos, forecast);
            self.previous = Some((v, now));
            (
                camera(v, width, height),
                pred.map(|x| camera(x, width, height)),
            )
        });
        let demands = self
            .pilots
            .iter_mut()
            .filter_map(|p| {
                let (a, f) = pair?;
                let a = a.project_with_reflection(p.recipe.bounds, reflection)?;
                let f = f.and_then(|v| v.project_with_reflection(p.recipe.bounds, reflection));
                let mut d =
                    Demand::make(p.id, p.recipe.chain, p.policy, p.controller.active(), a, f)?;
                // An earlier malformed high tier need not disable a valid medium.
                if p.failed[d.desired as usize]
                    && d.desired == Tier::High
                    && p.controller.active() == Tier::Low
                    && !p.failed[Tier::Medium as usize]
                {
                    d.desired = Tier::Medium;
                }
                if d.desired > d.active && d.class <= 1 {
                    let since = *p.waiting_since.get_or_insert(now);
                    let _ = authored_weight(
                        &mut d,
                        p.recipe.importance,
                        now.saturating_duration_since(since).as_secs_f64(),
                    );
                } else {
                    p.waiting_since = None;
                }
                if d.desired < d.active {
                    p.demote_since.get_or_insert(now);
                } else {
                    p.demote_since = None;
                }
                Some(d)
            })
            .collect::<Vec<_>>();
        if let Some(i) = self.owner {
            let other = self
                .reserved()?
                .checked_sub(
                    self.pilots[i]
                        .controller
                        .reserved_bytes()
                        .map_err(|e| format!("{e:?}"))?,
                )
                .ok_or("LVC budget underflow")?;
            let p = &mut self.pilots[i];
            let desired = demands.iter().find(|d| d.id == p.id).map(|d| d.desired);
            p.update(cache, present, allow_gpu, desired, false, self.cap - other)?;
            if !p.busy() {
                self.owner = None;
            }
        } else if allow_gpu {
            let total = self.reserved()?;
            let reserve = self
                .pilots
                .iter()
                .map(|p| p.recipe.candidates[0].gpu_bytes)
                .max()
                .unwrap_or(0);
            let eligible = demands
                .into_iter()
                .filter(|d| {
                    self.pilots
                        .iter()
                        .find(|p| p.id == d.id)
                        .is_some_and(|p| !p.failed[d.desired as usize] && now >= p.retry_at)
                })
                .collect::<Vec<_>>();
            let preferred = eligible
                .iter()
                .copied()
                .map(|mut d| {
                    if let Some(p) = self.pilots.iter().find(|p| p.id == d.id) {
                        retain_medium(&mut d, p.recipe.retain_offscreen_medium);
                        let elapsed = p
                            .demote_since
                            .map_or(0., |t| now.saturating_duration_since(t).as_secs_f64());
                        defer_demotion(&mut d, elapsed);
                    }
                    d
                })
                .collect::<Vec<_>>();
            let selected = choose(&preferred, total, self.cap, reserve);
            // A retention hint never blocks a visible promotion under pressure.
            let fallback = selected.is_none()
                && eligible
                    .iter()
                    .any(|d| d.class <= 1 && d.desired > d.active);
            let selected = selected.or_else(|| {
                if fallback {
                    choose(&eligible, total, self.cap, reserve)
                } else {
                    None
                }
            });
            if let Some(choice) = selected {
                if fallback {
                    eprintln!(
                        "LVC_RETENTION_PRESSURE id={} tier={:?}",
                        choice.id, choice.tier
                    );
                }
                let i = self
                    .pilots
                    .iter()
                    .position(|p| p.id == choice.id)
                    .ok_or("LVC choice missing")?;
                let own = self.pilots[i]
                    .controller
                    .reserved_bytes()
                    .map_err(|e| format!("{e:?}"))?;
                let p = &mut self.pilots[i];
                p.update(
                    cache,
                    present,
                    allow_gpu,
                    Some(choice.tier),
                    true,
                    self.cap - (total - own),
                )?;
                if p.busy() {
                    p.waiting_since = None;
                    self.owner = Some(i);
                    eprintln!(
                        "LVC_SELECT id={} tier={:?} requested={:?} overlap={} cap={}",
                        choice.id, choice.tier, choice.requested, choice.overlap, self.cap
                    );
                }
            }
        }
        self.report()
    }
}
fn camera(v: TerrainView, width: u32, height: u32) -> Camera {
    Camera {
        basis: v.basis.map(|r| r.map(f64::from)),
        focal: f64::from(v.focal),
        width,
        height,
    }
}
fn predict(
    mut v: TerrainView,
    previous: Option<(TerrainView, Instant)>,
    now: Instant,
    pos: [f32; 2],
    forecast: [f32; 2],
) -> Option<TerrainView> {
    let (old, at) = previous?;
    let dx = v.basis[0][0] - old.basis[0][0];
    let dz = v.basis[0][2] - old.basis[0][2];
    if dx.hypot(dz) > 8. || !dx.is_finite() || !dz.is_finite() {
        return None;
    }
    let dt = now.saturating_duration_since(at).as_secs_f32();
    if !(0.001..=0.1).contains(&dt) {
        return None;
    }
    if (v.basis[0][0] - pos[0]).hypot(v.basis[0][2] - pos[1]) <= 8. {
        let delta = [
            (forecast[0] - pos[0]) * 0.125,
            (forecast[1] - pos[1]) * 0.125,
        ];
        let n = delta[0].hypot(delta[1]);
        if n.is_finite() {
            let s = if n > 8. { 8. / n } else { 1. };
            v.basis[0][0] += delta[0] * s;
            v.basis[0][2] += delta[1] * s;
        }
    }
    let f = [v.basis[3][0], v.basis[3][2]];
    if let Some(p) =
        plusd_loading::visual_priority::predict_forward(f, [old.basis[3][0], old.basis[3][2]], dt)
    {
        let len = f[0].hypot(f[1]);
        if len > 0.01 {
            let a = [f[0] / len, f[1] / len];
            let cross = a[0] * p[1] - a[1] * p[0];
            let dot = a[0] * p[0] + a[1] * p[1];
            for b in &mut v.basis[1..] {
                let (x, z) = (b[0], b[2]);
                b[0] = x * dot - z * cross;
                b[2] = x * cross + z * dot;
            }
        }
    }
    Some(v)
}
