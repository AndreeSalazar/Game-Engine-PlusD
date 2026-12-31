//! Single-chain Vulkan pilot. V4 optionally retains both representations for a real fade.
use super::{
    Error, Layer, Present, Window,
    lvc_manifest::{Recipe, verify_bounds},
    streaming::Cache,
};
use plusd_lvc::{Admission, Controller, Policy, Ticket, Tier};
mod director;
pub(super) use director::Director;
const CAP: u64 = 8 * 1024 * 1024;
pub(super) struct Pilot {
    pub id: usize,
    recipe: Recipe,
    controller: Controller,
    policy: Policy,
    pending: Option<Ticket>,
    fade_enabled: bool,
    fading: Option<(std::time::Instant, u64, Tier)>,
    retiring: Option<u64>,
    initialized: bool,
    failed: [bool; 3],
    retry_at: std::time::Instant,
    waiting_since: Option<std::time::Instant>,
    demote_since: Option<std::time::Instant>,
}
impl Pilot {
    fn new(id: usize, recipe: Recipe) -> Result<Self, Box<dyn Error>> {
        let policy = Policy::new(2., 1., 0.2).map_err(|e| format!("{e:?}"))?;
        let controller = Controller::new(recipe.chain, Tier::Low, policy);
        Ok(Self {
            id,
            recipe,
            controller,
            policy,
            pending: None,
            fade_enabled: std::env::var("PLUSD_LVC_FADE").as_deref() == Ok("1"),
            fading: None,
            retiring: None,
            initialized: false,
            failed: [false; 3],
            retry_at: std::time::Instant::now(),
            waiting_since: None,
            demote_since: None,
        })
    }
    fn busy(&self) -> bool {
        self.pending.is_some() || self.fading.is_some() || self.retiring.is_some()
    }

    pub(super) fn ensure_base(
        &mut self,
        layers: &mut [Layer],
        present: &mut Present<Window>,
    ) -> Result<bool, Box<dyn Error>> {
        if self.initialized {
            if present.world_layer_mesh_token(self.id).is_none() {
                return Err("LVC base lost during pilot".into());
            }
            return Ok(true);
        }
        let c = &self.recipe.candidates[0];
        if (plusd_loading::gpu::guarded_payload(present.loading_geometry_headroom(), CAP as usize)
            as u64)
            < c.gpu_bytes
        {
            eprintln!("LVC_BASE_FALLBACK no verified GPU margin");
            return Ok(false);
        }
        let mesh = match self.recipe.layers[0].prepare() {
            Ok(mesh) if verified(&mesh, self.recipe.bounds, c) => mesh,
            _ => {
                eprintln!("LVC_BASE_FALLBACK invalid low representation");
                return Ok(false);
            }
        };
        present.load_world_layer_with_uv(
            self.id,
            &mesh.vertices,
            &mesh.indices,
            mesh.uv.as_deref(),
        )?;
        layers[self.id].resident = true;
        self.initialized = true;
        eprintln!(
            "LVC_BASE id={} tier=Low triangles={} token={:?}",
            self.id,
            mesh.indices.len() / 3,
            present.world_layer_mesh_token(self.id)
        );
        Ok(true)
    }
    pub(super) fn update(
        &mut self,
        cache: &mut Cache,
        present: &mut Present<Window>,
        allow_gpu: bool,
        desired: Option<Tier>,
        start_request: bool,
        cap: u64,
    ) -> Result<(), Box<dyn Error>> {
        if let Some((last, old, tier)) = self.fading {
            let now = std::time::Instant::now();
            self.controller
                .advance(now.saturating_duration_since(last).as_secs_f64())
                .map_err(|e| format!("{e:?}"))?;
            if self.controller.retirement().is_some() {
                present.finish_world_lvc_fade(self.id)?;
                self.fading = None;
                self.retiring = Some(old);
                let n = present
                    .world_layer_indices(self.id)
                    .ok_or("LVC final mesh")?;
                eprintln!(
                    "LVC_SWAP id={} tier={tier:?} triangles={} old_token={old} new_token={:?} reserved={}",
                    self.id,
                    n / 3,
                    present.world_layer_mesh_token(self.id),
                    self.controller
                        .reserved_bytes()
                        .map_err(|e| format!("{e:?}"))?
                );
            } else {
                let mix = self.controller.draw().mix;
                present.set_world_lvc_mix(self.id, mix)?;
                self.fading = Some((now, old, tier));
            }
            return Ok(());
        }

        if let Some(token) = self.retiring {
            if present.world_mesh_released(token) {
                let t = self
                    .controller
                    .retirement()
                    .ok_or("LVC missing retirement")?;
                self.controller.retired(t).map_err(|e| format!("{e:?}"))?;
                self.retiring = None;
                eprintln!("LVC_RETIRED token={token} tier={:?}", t.tier);
            } else {
                return Ok(());
            }
        }
        let Some(desired) = desired else {
            return Ok(());
        };
        if let Some(t) = self.pending {
            let active = self.controller.active();
            let still_useful =
                (t.tier > active && t.tier <= desired) || (t.tier < active && t.tier >= desired);
            if !still_useful {
                if cache.lvc_finished() {
                    let _ = cache.lvc_take();
                    self.controller.failed(t).map_err(|e| format!("{e:?}"))?;
                    self.pending = None;
                    eprintln!("LVC_DISCARD generation={} tier={:?}", t.generation, t.tier);
                }
                return Ok(());
            }
            let c = &self.recipe.candidates[t.tier as usize];
            if !allow_gpu
                || (plusd_loading::gpu::guarded_payload(
                    present.loading_geometry_headroom(),
                    CAP as usize,
                ) as u64)
                    < c.gpu_bytes
            {
                if cache.lvc_finished() {
                    let _ = cache.lvc_take();
                    self.controller.failed(t).map_err(|e| format!("{e:?}"))?;
                    self.pending = None;
                    self.retry_at =
                        std::time::Instant::now() + std::time::Duration::from_millis(250);
                    eprintln!("LVC_PRESSURE_RELEASE id={} tier={:?}", self.id, t.tier);
                }
                return Ok(());
            }
            if !cache.lvc_finished() {
                return Ok(());
            }
            let result = cache.lvc_take();
            self.pending = None;
            let mesh = match result {
                Some(mesh) if verified(&mesh, self.recipe.bounds, c) => mesh,
                _ => {
                    self.failed[t.tier as usize] = true;
                    self.controller.failed(t).map_err(|e| format!("{e:?}"))?;
                    eprintln!("LVC_REJECT tier={:?}", t.tier);
                    return Ok(());
                }
            };
            let old = present
                .world_layer_mesh_token(self.id)
                .ok_or("LVC missing old mesh")?;
            if self.fade_enabled {
                match present.begin_world_lvc_fade(
                    self.id,
                    &mesh.vertices,
                    &mesh.indices,
                    mesh.uv.as_deref(),
                ) {
                    Ok(()) => {
                        self.controller
                            .ready(t, t.tier)
                            .map_err(|e| format!("{e:?}"))?;
                        self.fading = Some((std::time::Instant::now(), old, t.tier));
                        eprintln!(
                            "LVC_FADE_START id={} tier={:?} triangles={} old_token={old}",
                            self.id,
                            t.tier,
                            mesh.indices.len() / 3
                        );
                    }
                    Err(err) => {
                        self.controller.failed(t).map_err(|e| format!("{e:?}"))?;
                        self.failed[t.tier as usize] = true;
                        eprintln!("LVC_FADE_REJECT {err}");
                    }
                }
                return Ok(());
            }

            match present.load_world_layer_with_uv(
                self.id,
                &mesh.vertices,
                &mesh.indices,
                mesh.uv.as_deref(),
            ) {
                Ok(()) => {
                    self.controller
                        .commit_atomic(t)
                        .map_err(|e| format!("{e:?}"))?;
                    self.retiring = Some(old);
                    eprintln!(
                        "LVC_SWAP id={} tier={:?} triangles={} old_token={old} new_token={:?} reserved={}",
                        self.id,
                        t.tier,
                        mesh.indices.len() / 3,
                        present.world_layer_mesh_token(self.id),
                        self.controller
                            .reserved_bytes()
                            .map_err(|e| format!("{e:?}"))?
                    );
                }
                Err(err) => {
                    self.controller.failed(t).map_err(|e| format!("{e:?}"))?;
                    self.failed[t.tier as usize] = true;
                    eprintln!("LVC_UPLOAD_REJECT {err}");
                }
            }
        } else if start_request
            && !self.failed[desired as usize]
            && let Admission::Request(ticket) = self
                .controller
                .request(desired, cap)
                .map_err(|e| format!("{e:?}"))?
        {
            if cache.lvc_request(&self.recipe.layers[ticket.tier as usize]) {
                self.pending = Some(ticket);
                eprintln!(
                    "LVC_REQUEST generation={} tier={:?} id={}",
                    ticket.generation, ticket.tier, self.id
                );
            } else {
                self.controller
                    .failed(ticket)
                    .map_err(|e| format!("{e:?}"))?;
                self.retry_at = std::time::Instant::now() + std::time::Duration::from_millis(50);
            }
        }
        Ok(())
    }
}
fn verified(
    mesh: &super::inspection::Prepared,
    bounds: [[f32; 3]; 2],
    c: &super::lvc_manifest::Candidate,
) -> bool {
    verify_bounds(mesh, bounds, c.error_m).is_ok()
        && plusd_loading::gpu::packed_geometry_bytes(mesh.vertices.len(), mesh.indices.len())
            .is_some_and(|n| n as u64 == c.gpu_bytes)
}
