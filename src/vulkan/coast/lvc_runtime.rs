//! Single-chain Vulkan pilot. V4 optionally retains both representations for a real fade.
use super::{
    Error, Layer, Present, Window,
    lvc_manifest::{Recipe, verify_bounds},
    streaming::Cache,
};
use plusd_lvc::{Admission, Controller, Policy, Ticket, Tier, View};
use serde_json::Value;
use std::path::Path;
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
}
impl Pilot {
    pub(super) fn parse(root: &Path, bytes: &[u8]) -> Result<Option<Self>, Box<dyn Error>> {
        let v: Value = serde_json::from_slice(bytes)?;
        let mut pilot = None;
        for (id, l) in v
            .get("layers")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            if let Some(recipe) = Recipe::parse(root, l)? {
                if pilot.is_some() {
                    return Err("LVC V3 pilot supports one chain only".into());
                }
                if recipe.candidates[0].source_bytes > 1024 * 1024
                    || recipe.candidates[0].gpu_bytes > CAP
                {
                    return Err("LVC V3 base exceeds boot budget".into());
                }
                let policy = Policy::new(2., 1., 0.2).map_err(|e| format!("{e:?}"))?;
                let controller = Controller::new(recipe.chain, Tier::Low, policy);
                pilot = Some(Self {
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
                });
            }
        }
        Ok(pilot)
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
        let Some((view, _)) = present.previous_scene_view() else {
            return Ok(());
        };
        let Some(v) = projected_view(view, self.recipe.bounds, present.extent()[1]) else {
            return Ok(());
        };
        let desired = self
            .policy
            .desired(self.recipe.chain, self.controller.active(), v, None)
            .map_err(|e| format!("{e:?}"))?;
        if let Some(t) = self.pending {
            if desired != t.tier {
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
        } else if !self.failed[desired as usize]
            && let Admission::Request(ticket) = self
                .controller
                .request(desired, CAP)
                .map_err(|e| format!("{e:?}"))?
        {
            if cache.lvc_request(&self.recipe.layers[ticket.tier as usize]) {
                self.pending = Some(ticket);
                eprintln!(
                    "LVC_REQUEST generation={} tier={:?} depth={:.3}",
                    ticket.generation, ticket.tier, v.near_depth_m
                );
            } else {
                self.controller
                    .failed(ticket)
                    .map_err(|e| format!("{e:?}"))?;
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
fn projected_view(
    view: plusd_vulkan::TerrainView,
    bounds: [[f32; 3]; 2],
    height_px: u32,
) -> Option<View> {
    let [eye, _, _, forward] = view.basis;
    let mut depth = f64::INFINITY;
    let mut far = f64::NEG_INFINITY;
    for i in 0..8 {
        let d = (0..3)
            .map(|axis| {
                (f64::from(bounds[(i >> axis) & 1][axis]) - f64::from(eye[axis]))
                    * f64::from(forward[axis])
            })
            .sum::<f64>();
        depth = depth.min(d);
        far = far.max(d);
    }
    if !depth.is_finite()
        || !far.is_finite()
        || view.focal <= 0.
        || !view.focal.is_finite()
        || height_px == 0
    {
        return None;
    }
    if far <= 0. {
        depth = 1e9;
    }
    Some(View {
        near_depth_m: depth,
        height_px,
        vertical_fov_rad: 2. * (1. / f64::from(view.focal)).atan(),
    })
}
