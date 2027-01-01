//! Frame attachments and descriptor ownership. Opt-in history alias reuses the
//! existing two HDR and geometry images by changing their roles after submit.
use super::radiance_temporal::{RadiancePointCache, TemporalState, compact_radiance_tiles};
use super::{
    DEPTH_FORMAT, Error, FrameImage, HDR, MemoryInfo, Pipeline, PlanarTarget, Pool, SceneFrame,
    shadow, uniform_audit,
};
use ash::vk;
use std::cell::Cell;

#[derive(Default)]
struct Ticket {
    pending: Cell<bool>,
    published: Cell<u64>,
}
impl Ticket {
    fn begin(&self) -> bool {
        self.pending.replace(false)
    }
    fn record(&self) {
        self.pending.set(true);
    }
    fn commit(&self) -> bool {
        if !self.pending.replace(false) {
            return false;
        }
        self.published.set(self.published.get() + 1);
        true
    }
}

pub(super) struct HistoryAlias {
    compose: Option<Pipeline>,
    snow: Option<Pipeline>,
    ticket: Ticket,
    trace: bool,
}

fn alias_inputs<T: Copy>(mut views: [T; 12], planar_enabled: bool) -> [T; 12] {
    views.swap(0, 2);
    views.swap(1, 6);
    if !planar_enabled {
        views[9] = views[0];
    }
    // The cache is disabled in this experiment; preserve valid fallback bindings.
    views[11] = views[0];
    views[10] = views[0];
    // Input indices 10 and 11 map to texture bindings 11 and 12;
    // the descriptor binding 10 itself remains the scene uniform.
    views
}

impl SceneFrame {
    #[expect(
        clippy::too_many_arguments,
        reason = "explicit frame resources and one-time hint upload"
    )]
    pub(super) fn new(
        device: &ash::Device,
        memory: MemoryInfo,
        extent: vk::Extent2D,
        format: vk::Format,
        planar_enabled: bool,
        winter_enabled: bool,
        glass_enabled: bool,
        vrs_region: bool,
        bloom_filterable: bool,
        scale_compatible: bool,
        scene_probe: &crate::memory::Buffer,
        pool: &Pool,
        queue: vk::Queue,
    ) -> Result<Self, Error> {
        let compatible = scale_compatible
            && !winter_enabled
            && !glass_enabled
            && !super::pixel_rate::requested()
            && std::env::var_os("PLUSD_VRS_REGION_MASK").is_none()
            && !crate::cine_path_filter::frame_enabled()
            && !crate::rvs_live::enabled()
            && std::env::var_os("PLUSD_RADIANCE_HINT").is_none()
            && std::env::var_os("PLUSD_GLASS_PANE").is_none()
            && !matches!(
                std::env::var("PLUSD_HISTORY_ALIAS").as_deref(),
                Ok("1" | "2")
            )
            && std::env::var("PLUSD_POST_BLOOM_LOD").as_deref() != Ok("1");
        let make = |inner, output| {
            Self::new_sized(
                device,
                memory,
                inner,
                format,
                planar_enabled,
                winter_enabled,
                glass_enabled,
                vrs_region,
                bloom_filterable,
                scene_probe,
                pool,
                queue,
                output,
            )
        };
        if let Some(inner) = super::spatial_scale::request(extent, compatible) {
            match make(inner, Some(extent)) {
                Ok(frame) => return Ok(frame),
                Err(error) => eprintln!("RVS_SCALE allocation fallback: {error}"),
            }
        }
        make(extent, None)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "explicit frame resource ownership"
    )]
    fn new_sized(
        device: &ash::Device,
        memory: MemoryInfo,
        extent: vk::Extent2D,
        format: vk::Format,
        planar_enabled: bool,
        winter_enabled: bool,
        glass_enabled: bool,
        vrs_region: bool,
        bloom_filterable: bool,
        scene_probe: &crate::memory::Buffer,
        pool: &Pool,
        queue: vk::Queue,
        output: Option<vk::Extent2D>,
    ) -> Result<Self, Error> {
        let mut planar = planar_enabled
            .then(|| PlanarTarget::new(device, memory, extent))
            .transpose()?;
        if vrs_region
            && std::env::var("PLUSD_VRS_PLANAR").as_deref() == Ok("region")
            && let Some(target) = &mut planar
        {
            target.region = super::vrs_region::load(device, memory, pool, queue, target.extent)?;
        }
        let hdr = FrameImage::new(device, memory, extent, HDR)?;
        let geometry = FrameImage::new(device, memory, extent, crate::memory::geometry_format())?;
        let motion = FrameImage::new(device, memory, extent, HDR)?;
        let light = FrameImage::new(device, memory, extent, HDR)?;
        let history = FrameImage::new(device, memory, extent, HDR)?;
        let previous_geometry =
            FrameImage::new(device, memory, extent, crate::memory::geometry_format())?;
        let split = std::env::var_os("PLUSD_SHADOW_STATIC_SPLIT").is_some();
        let make_shadow = |i| {
            if split {
                FrameImage::shadow_transfer(device, memory, shadow::extent(i))
            } else {
                FrameImage::new(device, memory, shadow::extent(i), DEPTH_FORMAT)
            }
        };
        let shadow = [make_shadow(0)?, make_shadow(1)?, make_shadow(2)?];
        let static_depth = if split {
            Some([make_shadow(0)?, make_shadow(1)?, make_shadow(2)?])
        } else {
            None
        };
        let views = [
            hdr.view,
            geometry.view,
            history.view,
            shadow[0].view,
            shadow[2].view,
            shadow[1].view,
            previous_geometry.view,
            motion.view,
            light.view,
            planar.as_ref().map_or(hdr.view, |target| target.color.view),
        ];
        let path_frame = (crate::cine_path_filter::frame_enabled() || crate::rvs_live::enabled())
            .then(|| super::path_frame::PathFrame::new(device, memory, extent, views, scene_probe))
            .transpose()?;
        let tile_extent = vk::Extent2D {
            width: extent.width.div_ceil(4),
            height: extent.height.div_ceil(4),
        };
        // An observed prior visibility mask is only an advisory workload hint.
        // The actual radiance image is recomputed every frame.
        let radiance_points = if let Some(path) =
            std::env::var_os("PLUSD_RADIANCE_HINT").filter(|_| path_frame.is_none())
        {
            let expected = u64::from(tile_extent.width) * u64::from(tile_extent.height) * 4;
            let bytes = std::fs::metadata(&path)
                .ok()
                .filter(|m| m.is_file() && m.len() == expected)
                .and_then(|_| std::fs::read(&path).ok())
                .filter(|b| b.len() as u64 == expected);
            if let Some(bytes) = bytes {
                let (bytes, compact_count) =
                    if std::env::var("PLUSD_RADIANCE_COMPACT").as_deref() == Ok("1") {
                        let (list, count) = compact_radiance_tiles(&bytes);
                        (list, Some(count))
                    } else {
                        (bytes, None)
                    };
                let hint = FrameImage::upload_rgba(
                    device,
                    memory,
                    pool,
                    queue,
                    (tile_extent, 1),
                    vk::Format::R8G8B8A8_UNORM,
                    &bytes,
                )?;
                let image =
                    FrameImage::new(device, memory, extent, vk::Format::R32G32B32A32_SFLOAT)?;
                let mut inputs = views.to_vec();
                inputs.extend([hdr.view, hint.view]);
                let prepare = Pipeline::new_composition(
                    device,
                    vk::Format::R32G32B32A32_SFLOAT,
                    &inputs,
                    scene_probe,
                )?;
                eprintln!(
                    "RADIANCE_POINTS ready {}x{} hint {}x{}",
                    extent.width, extent.height, tile_extent.width, tile_extent.height
                );
                if let Some(count) = compact_count {
                    eprintln!("RADIANCE_POINTS compact tiles={count}");
                }
                Some(RadiancePointCache {
                    prepare,
                    image,
                    _hint: hint,
                    compact_count,
                    temporal: if std::env::var("PLUSD_RADIANCE_TEMPORAL").as_deref() == Ok("1") {
                        Some(TemporalState::new(FrameImage::new(
                            device, memory, extent, HDR,
                        )?))
                    } else {
                        None
                    },
                })
            } else {
                eprintln!("RADIANCE_POINTS hint absent or incompatible; exact fallback");
                None
            }
        } else {
            None
        };
        let mut inputs = views.to_vec();
        if let Some(path) = &path_frame {
            inputs.extend(path.compose_views());
        } else if let Some(cache) = &radiance_points {
            inputs.extend([
                cache.image.view,
                cache
                    .temporal
                    .as_ref()
                    .map_or(cache._hint.view, |t| t.previous_light.view),
            ]);
        } else {
            inputs.extend([hdr.view, hdr.view]);
        }
        let wants_glass = glass_enabled || std::env::var("PLUSD_GLASS_PANE").as_deref() == Ok("1");
        // Only the otherwise-unused point-cache slots of plain coastal raster.
        // Explicit feature conflicts retain their original path, not an invalid descriptor alias.
        let mut bloom = if bloom_filterable
            && std::env::var("PLUSD_POST_BLOOM_LOD").as_deref() == Ok("1")
            && extent.height > 720
            && !winter_enabled
            && !wants_glass
            && path_frame.is_none()
            && radiance_points.is_none()
            && !matches!(
                std::env::var("PLUSD_HISTORY_ALIAS").as_deref(),
                Ok("1" | "2")
            ) {
            match super::post_bloom::Pyramid::new(device, memory, extent, views, scene_probe) {
                Ok(pyramid) => {
                    inputs[10] = pyramid.half_view();
                    inputs[11] = pyramid.quarter_or_half_view();
                    Some(pyramid)
                }
                Err(error) => {
                    eprintln!("POST_BLOOM fallback: {error}");
                    None
                }
            }
        } else {
            None
        };
        // Standard quality creates its particle pipeline lazily on the
        // first SmokeTrail. Reserve only for glass-enabled scenes, without
        // requiring winter/polished quality or a trail already present.
        let glass_smoke = if wants_glass && std::env::var_os("PLUSD_GLASS_SMOKE_CONTROL").is_none()
        {
            match super::smoke_pane::SmokePaneLayer::new(
                device,
                memory,
                extent,
                geometry.view,
                scene_probe,
            ) {
                Ok(layer) => Some(layer),
                Err(error) => {
                    eprintln!("GLASS_SMOKE_LAYER fallback: {error}");
                    None
                }
            }
        } else {
            None
        };
        let glass_pipeline = if wants_glass {
            if radiance_points.is_some()
                || (path_frame.is_some() && !crate::cine_path_filter::frame_delta())
            {
                return Err(Error::Unsupported(
                    "glass requires raster, raw CINE or CINE delta",
                ));
            }
            eprintln!("GLASS_PANE ready: current HDR, bounded screen-space slab");
            let mut glass_inputs = inputs.clone();
            // Binding 12 is unused by glass (the normal compose inputs
            // remain untouched). A valid alias is kept without a layer.
            glass_inputs[11] = glass_smoke
                .as_ref()
                .map_or(hdr.view, |layer| layer.color.view);
            Some(Pipeline::new_glass_pane(
                device,
                format,
                &glass_inputs,
                scene_probe,
            )?)
        } else {
            None
        };
        let mut compose = Pipeline::new_composition(device, format, &inputs, scene_probe)?;
        if bloom.is_some()
            && let Err(error) = compose.enable_bloom_linear([inputs[10], inputs[11]])
        {
            eprintln!("POST_BLOOM linear sampler fallback: {error}");
            inputs[10] = hdr.view;
            inputs[11] = hdr.view;
            compose = Pipeline::new_composition(device, format, &inputs, scene_probe)?;
            bloom = None;
        }
        let mut snow = winter_enabled
            .then(|| Pipeline::new_snow(device, format, geometry.view, scene_probe))
            .transpose()?;
        let alias_mode = std::env::var("PLUSD_HISTORY_ALIAS").unwrap_or_default();
        let history_alias = if matches!(alias_mode.as_str(), "1" | "2") {
            if radiance_points.is_some() || path_frame.is_some() || glass_pipeline.is_some() {
                eprintln!("HISTORY_ALIAS fallback: experimental radiance cache pins frame views");
                None
            } else {
                let alt = alias_inputs(
                    inputs
                        .as_slice()
                        .try_into()
                        .expect("composition image contract"),
                    planar.is_some(),
                );
                let (alternate_compose, alternate_snow) = if alias_mode == "2" {
                    compose.prepare_history_alternate(&alt, scene_probe)?;
                    if let Some(snow) = &mut snow {
                        snow.prepare_history_alternate(&[previous_geometry.view], scene_probe)?;
                    }
                    (None, None)
                } else {
                    (
                        Some(Pipeline::new_composition(
                            device,
                            format,
                            &alt,
                            scene_probe,
                        )?),
                        winter_enabled
                            .then(|| {
                                Pipeline::new_snow(
                                    device,
                                    format,
                                    previous_geometry.view,
                                    scene_probe,
                                )
                            })
                            .transpose()?,
                    )
                };
                let alias = HistoryAlias {
                    compose: alternate_compose,
                    snow: alternate_snow,
                    ticket: Ticket::default(),
                    trace: std::env::var("PLUSD_HISTORY_ALIAS_TRACE").as_deref() == Ok("1"),
                };
                eprintln!(
                    "HISTORY_ALIAS ready: mode={alias_mode}, existing HDR/geometry pairs, no additional images"
                );
                Some(alias)
            }
        } else {
            None
        };
        let pixel_rate = if vrs_region
            && super::pixel_rate::requested()
            && output.is_none()
            && !winter_enabled
            && !wants_glass
            && bloom.is_none()
            && history_alias.is_none()
            && path_frame.is_none()
            && radiance_points.is_none()
        {
            match super::pixel_rate::PixelRate::new(
                device,
                memory,
                format,
                extent,
                &inputs,
                scene_probe,
            ) {
                Ok(r) => Some(r),
                Err(error) => {
                    eprintln!("PIXEL_VRS fallback: {error}");
                    None
                }
            }
        } else {
            None
        };
        let output_scale = output
            .map(|outer| {
                super::spatial_scale::OutputScale::new(
                    device,
                    memory,
                    format,
                    extent,
                    outer,
                    geometry.view,
                )
            })
            .transpose()?;
        Ok(Self {
            output_scale,
            pixel_rate,
            render_extent: extent,
            glass_pipeline,
            glass_smoke,
            compose,
            bloom,
            radiance_points,
            path_frame,
            snow,
            history_alias,
            hdr,
            geometry,
            motion,
            light,
            planar,
            history,
            shadow,
            shadow_stamp: None,
            shadow_reuse: std::env::var_os("PLUSD_SHADOW_CACHE").is_some(),
            shadow_counts: [0; 2],
            static_depth,
            static_stamps: Default::default(),
            static_observed: Default::default(),
            static_counts: [0; 2],
            previous_geometry,
            previous: std::cell::Cell::new(None),
            uniform_audit: uniform_audit::Audit::new(),
        })
    }
}

impl SceneFrame {
    pub(super) fn begin_submission(&self) {
        self.uniform_audit.begin_submission();
        if let Some(alias) = &self.history_alias
            && alias.ticket.begin()
        {
            // A prior recording was never submitted. Fail closed; history
            // metadata was updated while recording, but pixels were not.
            self.previous.set(None);
        }
    }
    pub(super) fn commit_submission(&mut self) {
        self.uniform_audit.commit_submission();
        if let Some(alias) = &mut self.history_alias
            && alias.ticket.commit()
        {
            std::mem::swap(&mut self.hdr, &mut self.history);
            std::mem::swap(&mut self.geometry, &mut self.previous_geometry);
            if let Some(alternate) = &mut alias.compose {
                std::mem::swap(&mut self.compose, alternate);
                std::mem::swap(&mut self.snow, &mut alias.snow);
            } else {
                self.compose.swap_history_palette();
                if let Some(snow) = &mut self.snow {
                    snow.swap_history_palette();
                }
            }
            if alias.trace && alias.ticket.published.get().is_multiple_of(60) {
                eprintln!(
                    "HISTORY_ALIAS published={} copies_avoided={}",
                    alias.ticket.published.get(),
                    2 * alias.ticket.published.get()
                );
            }
        }
    }
    pub(super) fn publish_history(
        &self,
        command: vk::CommandBuffer,
        extent: vk::Extent2D,
        rendered: bool,
    ) {
        if let Some(alias) = &self.history_alias {
            if rendered {
                alias.ticket.record();
            }
            return;
        }
        self.hdr.save_history(command, &self.history, extent);
        if let Some(temporal) = self
            .radiance_points
            .as_ref()
            .and_then(|c| c.temporal.as_ref())
            && temporal.fresh()
        {
            self.light
                .save_history(command, &temporal.previous_light, extent);
        }
        self.geometry
            .save_history(command, &self.previous_geometry, extent);
    }
    pub(super) fn ensure_snow(
        &mut self,
        device: &ash::Device,
        format: vk::Format,
        probe: &crate::memory::Buffer,
    ) -> Result<(), Error> {
        if self.snow.is_some() {
            return Ok(());
        }
        let mut snow = Pipeline::new_snow(device, format, self.geometry.view, probe)?;
        if let Some(alias) = &mut self.history_alias {
            if alias.compose.is_some() {
                alias.snow = Some(Pipeline::new_snow(
                    device,
                    format,
                    self.previous_geometry.view,
                    probe,
                )?);
            } else {
                snow.prepare_history_alternate(&[self.previous_geometry.view], probe)?;
            }
        }
        self.snow = Some(snow);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alias_views_switch_only_current_and_previous_and_current_fallbacks() {
        let inputs = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 0];
        let alt = alias_inputs(inputs, true);
        assert_eq!(alt, [2, 6, 0, 3, 4, 5, 1, 7, 8, 9, 2, 2]);
        assert_eq!(alias_inputs(alt, true), inputs);
        let no_planar = [0, 1, 2, 3, 4, 5, 6, 7, 8, 0, 0, 0];
        let alt = alias_inputs(no_planar, false);
        assert_eq!(alt, [2, 6, 0, 3, 4, 5, 1, 7, 8, 2, 2, 2]);
        assert_eq!(alias_inputs(alt, false), no_planar);
    }
    #[test]
    fn only_successful_submission_publishes_roles() {
        let t = Ticket::default();
        assert!(!t.commit());
        t.record();
        assert!(t.begin()); // aborted, not published
        assert!(!t.commit());
        t.record();
        assert!(t.commit());
        assert!(!t.commit());
        assert_eq!(t.published.get(), 1);
    }
}
