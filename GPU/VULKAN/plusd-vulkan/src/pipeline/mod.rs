mod lvc;
mod particles;
mod prepared;
pub(crate) use prepared::PreparedRanges;
mod palette;
mod visibility_trace;
use palette::PaletteSet;
use visibility_trace::VisibilityTrace;
const COMPOSITION_IMAGES: usize = 12;
const COMPOSITION_PROBE_BINDING: u32 = 10;
pub(crate) use palette::{
    AREA_LIGHT_BYTES, CLUSTER_BYTES, CLUSTER_OFFSET, FOOT_WORD, FRACTURE_PIECES, FRACTURE_WORD,
    LOCAL_LIGHT_WORD, LOCAL_SHADOW_WORD, MAX_LOCAL_LIGHTS, MAX_PROBE_BLOCKERS, MAX_PROBES,
    PROBE_BLOCKER_WORD, REFUGE_ROUTE_WORD, REFUGE_WORD, RIGID_POSE_WORD, ROLL_WORD,
    SCENE_BUFFER_BYTES, SCENE_UNIFORM_BYTES, SERVICE_LIGHT_WORD, SERVICE_LIGHTS,
    SHADOW_OFFSET_WORD, TORCH_WORD, WET_FOOT_MARKS, WET_FOOT_WORD, WINTER_CLOUD_WORD,
    WINTER_GROUND_WORD, WINTER_NIGHT_WORD, WINTER_WORD,
};
use std::io::Cursor;

use ash::vk;

use crate::{Error, memory::DEPTH_FORMAT, scene::Mesh};

const VERTEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/preview.vert.spv"));
const FRAGMENT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/preview.frag.spv"));
const TERRAIN_VERTEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/terrain.vert.spv"));
const TERRAIN_FRAGMENT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/terrain.frag.spv"));

pub(crate) struct Pipeline {
    palette: Option<PaletteSet>,
    history_palette: Option<PaletteSet>,
    flavor: Flavor,
    start: std::time::Instant,
    device: ash::Device,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    prepass: Option<vk::Pipeline>,
    atlas: Option<vk::Pipeline>,
    pub(crate) format: vk::Format,
    cull_ranges: bool,
    vector_lantern: u8,
    visibility_trace: Option<std::cell::Cell<VisibilityTrace>>,
}

#[derive(Clone, Copy)]
pub(crate) enum CasterSelection {
    All,
    StaticOnly,
    DynamicOnly,
}
impl CasterSelection {
    fn accepts(self, m: &Mesh) -> bool {
        match self {
            Self::All => true,
            Self::StaticOnly => m.shadow_static,
            Self::DynamicOnly => !m.shadow_static,
        }
    }
}
type SceneDraw<'a> = (
    &'a Mesh,
    &'a [[f32; 4]; 4],
    &'a std::collections::BTreeMap<usize, Mesh>,
    f32,
    Option<usize>,
);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Flavor {
    Standard,
    SoftwareRay,
    CinePath,
    Planar,
    PlanarVrs,
    PlanarRegion,
    Snow,
    SmokePaneBake,
    Composition,
    BloomPrefilter,
    SpatialUpscale,
    CineFilterPass,
    CineDeltaPass,
    GlassPane,
}
impl Pipeline {
    pub(crate) fn new(
        device: &ash::Device,
        format: vk::Format,
        buffer: Option<&crate::memory::Buffer>,
        images: &[vk::ImageView],
        previous_pose: Option<&crate::memory::Buffer>,
    ) -> Result<Self, Error> {
        Self::create(
            device,
            format,
            buffer,
            images,
            previous_pose,
            None,
            Flavor::Standard,
        )
    }

    pub(crate) fn new_spatial_upscale(
        device: &ash::Device,
        format: vk::Format,
        images: &[vk::ImageView; 2],
    ) -> Result<Self, Error> {
        Self::create(
            device,
            format,
            None,
            images,
            None,
            None,
            Flavor::SpatialUpscale,
        )
    }

    pub(crate) fn new_software_ray(
        device: &ash::Device,
        format: vk::Format,
        buffer: &crate::memory::Buffer,
        ray_geometry: &crate::memory::Buffer,
        images: &[vk::ImageView],
        previous_pose: &crate::memory::Buffer,
    ) -> Result<Self, Error> {
        Self::create(
            device,
            format,
            Some(buffer),
            images,
            Some(previous_pose),
            Some(ray_geometry),
            Flavor::SoftwareRay,
        )
    }

    pub(crate) fn new_cine_path(
        device: &ash::Device,
        format: vk::Format,
        buffer: &crate::memory::Buffer,
        ray_geometry: &crate::memory::Buffer,
        images: &[vk::ImageView],
        previous_pose: &crate::memory::Buffer,
    ) -> Result<Self, Error> {
        Self::create(
            device,
            format,
            Some(buffer),
            images,
            Some(previous_pose),
            Some(ray_geometry),
            Flavor::CinePath,
        )
    }
    pub(crate) fn new_planar(
        device: &ash::Device,
        format: vk::Format,
        buffer: &crate::memory::Buffer,
        images: &[vk::ImageView],
        previous_pose: &crate::memory::Buffer,
        vrs: bool,
        region: bool,
    ) -> Result<Self, Error> {
        Self::create(
            device,
            format,
            Some(buffer),
            images,
            Some(previous_pose),
            None,
            if region {
                Flavor::PlanarRegion
            } else if vrs {
                Flavor::PlanarVrs
            } else {
                Flavor::Planar
            },
        )
    }

    pub(crate) fn new_composition(
        device: &ash::Device,
        format: vk::Format,
        images: &[vk::ImageView],
        probe: &crate::memory::Buffer,
    ) -> Result<Self, Error> {
        Self::create(
            device,
            format,
            None,
            images,
            Some(probe),
            None,
            Flavor::Composition,
        )
    }

    pub(crate) fn new_cine_filter_pass(
        device: &ash::Device,
        format: vk::Format,
        images: &[vk::ImageView],
        probe: &crate::memory::Buffer,
    ) -> Result<Self, Error> {
        Self::create(
            device,
            format,
            None,
            images,
            Some(probe),
            None,
            Flavor::CineFilterPass,
        )
    }
    pub(crate) fn new_cine_delta_pass(
        device: &ash::Device,
        format: vk::Format,
        images: &[vk::ImageView],
        probe: &crate::memory::Buffer,
    ) -> Result<Self, Error> {
        Self::create(
            device,
            format,
            None,
            images,
            Some(probe),
            None,
            Flavor::CineDeltaPass,
        )
    }
    pub(crate) fn new_glass_pane(
        device: &ash::Device,
        format: vk::Format,
        images: &[vk::ImageView],
        probe: &crate::memory::Buffer,
    ) -> Result<Self, Error> {
        Self::create(
            device,
            format,
            None,
            images,
            Some(probe),
            None,
            Flavor::GlassPane,
        )
    }
    pub(crate) fn new_snow(
        device: &ash::Device,
        format: vk::Format,
        geometry: vk::ImageView,
        probe: &crate::memory::Buffer,
    ) -> Result<Self, Error> {
        Self::create(
            device,
            format,
            None,
            &[geometry],
            Some(probe),
            None,
            Flavor::Snow,
        )
    }
    /// A second descriptor set with an identically defined layout. No new
    /// graphics pipeline, shader modules or frame images are created.
    pub(crate) fn prepare_history_alternate(
        &mut self,
        images: &[vk::ImageView],
        probe: &crate::memory::Buffer,
    ) -> Result<(), Error> {
        let binding = match self.flavor {
            Flavor::Composition if images.len() == COMPOSITION_IMAGES => COMPOSITION_PROBE_BINDING,
            Flavor::Snow if images.len() == 1 => 7,
            _ => return Err(Error::Unsupported("history descriptor contract")),
        };
        if self.palette.is_none() || self.history_palette.is_some() {
            return Err(Error::Unsupported("history descriptor ownership"));
        }
        // PaletteSet constructs the exact same binding definitions as create().
        // There are no immutable samplers or variable-count bindings.
        self.history_palette = Some(PaletteSet::new(
            &self.device,
            None,
            images,
            Some(probe),
            binding,
            None,
        )?);
        Ok(())
    }
    pub(crate) fn swap_history_palette(&mut self) {
        assert!(self.palette.is_some() && self.history_palette.is_some());
        std::mem::swap(&mut self.palette, &mut self.history_palette);
    }
    fn create(
        device: &ash::Device,
        format: vk::Format,
        buffer: Option<&crate::memory::Buffer>,
        images: &[vk::ImageView],
        previous_pose: Option<&crate::memory::Buffer>,
        ray_geometry: Option<&crate::memory::Buffer>,
        flavor: Flavor,
    ) -> Result<Self, Error> {
        let ray_flavor = matches!(flavor, Flavor::SoftwareRay | Flavor::CinePath);
        if ray_flavor != ray_geometry.is_some() {
            return Err(Error::Unsupported("contrato de BVH Vulkan"));
        }
        let planar = matches!(
            flavor,
            Flavor::Planar | Flavor::PlanarVrs | Flavor::PlanarRegion
        );
        let snow = matches!(flavor, Flavor::Snow | Flavor::SmokePaneBake);
        let terrain = buffer.is_some();
        let shadows = format == DEPTH_FORMAT && terrain;
        let filter_frame = crate::cine_path_filter::frame_enabled();
        let live_rvs = crate::rvs_live::enabled();
        let extra_target = (filter_frame || live_rvs) && terrain && !shadows && !planar;
        let scene_targets = 4 + usize::from(extra_target);
        let cull_ranges = terrain
            && std::env::var_os(if shadows {
                "PLUSD_SHADOW_UNCULLED"
            } else {
                "PLUSD_SCENE_UNCULLED"
            })
            .is_none();
        let masked_shadows = shadows && !images.is_empty();
        if masked_shadows && images.len() != 6 {
            return Err(Error::Unsupported("atlas de sombras recortadas"));
        }
        let post = !terrain && !images.is_empty();
        let external_image = post && matches!(images.len(), 1 | 2);
        let palette = if terrain || post {
            // Composition: 0..9 frame images, 10 probe, 11..12 point cache and hint.
            let probe_binding = if matches!(
                flavor,
                Flavor::Composition
                    | Flavor::BloomPrefilter
                    | Flavor::CineFilterPass
                    | Flavor::CineDeltaPass
                    | Flavor::GlassPane
            ) {
                if images.len() != COMPOSITION_IMAGES || buffer.is_some() || previous_pose.is_none()
                {
                    return Err(Error::Unsupported("contrato de composición Vulkan"));
                }
                COMPOSITION_PROBE_BINDING
            } else {
                7
            };
            Some(PaletteSet::new(
                device,
                buffer,
                images,
                previous_pose,
                probe_binding,
                ray_geometry,
            )?)
        } else {
            None
        };
        let vertex = Shader::new(
            device,
            if snow {
                include_bytes!(concat!(env!("OUT_DIR"), "/snow.vert.spv"))
            } else if external_image {
                include_bytes!(concat!(env!("OUT_DIR"), "/external.vert.spv"))
            } else if post {
                include_bytes!(concat!(env!("OUT_DIR"), "/compose.vert.spv"))
            } else if masked_shadows {
                include_bytes!(concat!(env!("OUT_DIR"), "/terrain-mask-shadow.vert.spv"))
            } else if shadows && std::env::var_os("PLUSD_SHADOW_DEPTH_VERTEX").is_some() {
                include_bytes!(concat!(env!("OUT_DIR"), "/terrain-depth-shadow.vert.spv"))
            } else if terrain {
                // The shared vertex shader handles the light-camera packet as well
                // as deformation. The experimental matrix caster requires a different ABI.
                TERRAIN_VERTEX
            } else {
                VERTEX
            },
        )?;
        let fragment = Shader::new(
            device,
            if snow {
                include_bytes!(concat!(env!("OUT_DIR"), "/snow.frag.spv"))
            } else if flavor == Flavor::SpatialUpscale {
                include_bytes!(concat!(env!("OUT_DIR"), "/spatial-upscale.frag.spv"))
            } else if external_image && images.len() == 2 {
                include_bytes!(concat!(env!("OUT_DIR"), "/external-overlay.frag.spv"))
            } else if external_image {
                include_bytes!(concat!(env!("OUT_DIR"), "/external.frag.spv"))
            } else if flavor == Flavor::BloomPrefilter {
                include_bytes!(concat!(env!("OUT_DIR"), "/bloom-prefilter.frag.spv"))
            } else if flavor == Flavor::GlassPane {
                include_bytes!(concat!(env!("OUT_DIR"), "/glass-pane.frag.spv"))
            } else if flavor == Flavor::CineDeltaPass {
                include_bytes!(concat!(env!("OUT_DIR"), "/cine-path-delta.frag.spv"))
            } else if flavor == Flavor::CineFilterPass && crate::cine_path_filter::frame_fast() {
                include_bytes!(concat!(env!("OUT_DIR"), "/cine-path-fast.frag.spv"))
            } else if flavor == Flavor::CineFilterPass {
                include_bytes!(concat!(env!("OUT_DIR"), "/cine-path-filter.frag.spv"))
            } else if post && crate::cine_path_filter::frame_delta() {
                include_bytes!(concat!(env!("OUT_DIR"), "/compose-path-delta.frag.spv"))
            } else if post && crate::cine_path_filter::frame_fast() {
                include_bytes!(concat!(env!("OUT_DIR"), "/compose-path-fast.frag.spv"))
            } else if post && filter_frame {
                include_bytes!(concat!(env!("OUT_DIR"), "/compose-path-filter.frag.spv"))
            } else if post {
                include_bytes!(concat!(env!("OUT_DIR"), "/compose.frag.spv"))
            } else if planar {
                include_bytes!(concat!(env!("OUT_DIR"), "/planar.frag.spv"))
            } else if masked_shadows {
                include_bytes!(concat!(env!("OUT_DIR"), "/prop-mask.frag.spv"))
            } else if extra_target && live_rvs {
                if ray_flavor {
                    return Err(Error::Unsupported("RVS live requires raster"));
                }
                include_bytes!(concat!(env!("OUT_DIR"), "/terrain-rvs-live.frag.spv"))
            } else if extra_target && flavor == Flavor::CinePath {
                include_bytes!(concat!(env!("OUT_DIR"), "/terrain-path-filter.frag.spv"))
            } else if extra_target && flavor == Flavor::SoftwareRay {
                include_bytes!(concat!(env!("OUT_DIR"), "/terrain-ray-filter.frag.spv"))
            } else if extra_target {
                include_bytes!(concat!(env!("OUT_DIR"), "/terrain-filter.frag.spv"))
            } else if flavor == Flavor::CinePath {
                include_bytes!(concat!(env!("OUT_DIR"), "/terrain-cine-path.frag.spv"))
            } else if flavor == Flavor::SoftwareRay {
                include_bytes!(concat!(env!("OUT_DIR"), "/terrain-software-ray.frag.spv"))
            } else if terrain {
                TERRAIN_FRAGMENT
            } else {
                FRAGMENT
            },
        )?;
        let prepass = terrain
            && !shadows
            && (ray_flavor || flavor == Flavor::Standard)
            && std::env::var_os("PLUSD_NO_PREPASS").is_none();
        let specialize =
            prepass && ray_flavor && std::env::var_os("PLUSD_NO_ATLAS_SHADER").is_none();
        let atlas = specialize
            .then(|| {
                Shader::new(
                    device,
                    if extra_target {
                        include_bytes!(concat!(env!("OUT_DIR"), "/world-atlas-filter.frag.spv"))
                    } else {
                        include_bytes!(concat!(env!("OUT_DIR"), "/world-atlas.frag.spv"))
                    },
                )
            })
            .transpose()?;
        let push = [
            vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::VERTEX)
                .size(if snow { 128 } else { 108 }),
            vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::FRAGMENT)
                .offset(0)
                .size(128),
        ];
        let mut layout_info = vk::PipelineLayoutCreateInfo::default();
        let layouts;
        if let Some(set) = &palette {
            layouts = [set.layout];
            layout_info = layout_info
                .push_constant_ranges(&push)
                .set_layouts(&layouts);
        }
        // SAFETY: los shaders internos tienen el mismo contrato de push constants y ningún descriptor.
        let layout =
            unsafe { device.create_pipeline_layout(&layout_info, None) }.map_err(Error::Vulkan)?;
        let stages = [
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::VERTEX)
                .module(vertex.raw)
                .name(c"main"),
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::FRAGMENT)
                .module(fragment.raw)
                .name(c"main"),
        ];
        let bindings = [vk::VertexInputBindingDescription::default().stride(68)];
        let attributes = [
            vk::VertexInputAttributeDescription::default().format(vk::Format::R32G32B32_SFLOAT),
            vk::VertexInputAttributeDescription::default()
                .location(1)
                .format(vk::Format::R32G32B32_SFLOAT)
                .offset(12),
            vk::VertexInputAttributeDescription::default()
                .location(2)
                .format(vk::Format::R32_SFLOAT)
                .offset(24),
            vk::VertexInputAttributeDescription::default()
                .location(3)
                .format(vk::Format::R32G32B32_SFLOAT)
                .offset(28),
            vk::VertexInputAttributeDescription::default()
                .location(4)
                .format(vk::Format::R32G32B32A32_SFLOAT)
                .offset(40),
            vk::VertexInputAttributeDescription::default()
                .location(5)
                .format(vk::Format::R32G32B32_SFLOAT)
                .offset(56),
        ];
        let mut input = vk::PipelineVertexInputStateCreateInfo::default();
        if terrain {
            input = input
                .vertex_binding_descriptions(&bindings)
                .vertex_attribute_descriptions(&attributes);
        }
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .line_width(1.0);
        let samples = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let mut colors = [vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA); 5];
        if snow {
            colors[0] = colors[0]
                .blend_enable(true)
                .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
                .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                .color_blend_op(vk::BlendOp::ADD)
                .src_alpha_blend_factor(if flavor == Flavor::SmokePaneBake {
                    vk::BlendFactor::ONE
                } else {
                    vk::BlendFactor::ZERO
                })
                .dst_alpha_blend_factor(if flavor == Flavor::SmokePaneBake {
                    vk::BlendFactor::ONE_MINUS_SRC_ALPHA
                } else {
                    vk::BlendFactor::ONE
                })
                .alpha_blend_op(vk::BlendOp::ADD);
        }
        let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(if shadows {
            &[]
        } else if terrain && !planar {
            &colors[..scene_targets]
        } else {
            &colors[..1]
        });
        let states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&states);
        let mut formats = crate::memory::scene_formats(format, terrain && !shadows && !planar);
        if live_rvs && extra_target {
            formats[4] = vk::Format::R32G32B32A32_UINT;
        }
        let mut rendering =
            vk::PipelineRenderingCreateInfo::default().color_attachment_formats(if shadows {
                &[]
            } else if terrain && !planar {
                &formats[..scene_targets]
            } else {
                &formats[..1]
            });
        let depth = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(true)
            .depth_write_enable(true)
            .depth_compare_op(vk::CompareOp::LESS);
        if terrain {
            rendering = rendering.depth_attachment_format(DEPTH_FORMAT);
        }
        let mut info = vk::GraphicsPipelineCreateInfo::default()
            .stages(if shadows && !masked_shadows {
                &stages[..1]
            } else {
                &stages
            })
            .layout(layout)
            .vertex_input_state(&input)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&samples)
            .color_blend_state(&blend)
            .dynamic_state(&dynamic)
            .push_next(&mut rendering);
        if terrain {
            info = info.depth_stencil_state(&depth);
        }
        let mut vrs = vk::PipelineFragmentShadingRateStateCreateInfoKHR::default()
            .fragment_size(vk::Extent2D {
                width: 2,
                height: 2,
            })
            .combiner_ops([vk::FragmentShadingRateCombinerOpKHR::KEEP; 2]);
        if flavor == Flavor::PlanarRegion {
            vrs = vrs
                .fragment_size(vk::Extent2D {
                    width: 1,
                    height: 1,
                })
                .combiner_ops([
                    vk::FragmentShadingRateCombinerOpKHR::KEEP,
                    vk::FragmentShadingRateCombinerOpKHR::REPLACE,
                ]);
            info = info
                .push_next(&mut vrs)
                .flags(vk::PipelineCreateFlags::RENDERING_FRAGMENT_SHADING_RATE_ATTACHMENT_KHR);
            eprintln!("VRS_REGION active static pipeline attachment");
        } else if flavor == Flavor::PlanarVrs {
            info = info.push_next(&mut vrs);
            eprintln!("VRS_PLANAR active static pipeline 2x2");
        }
        // Same vertex shader, camera, D32 target and index ranges. A positive
        // bias leaves exact ties to the original LESS draw in its original order.
        let biased = raster
            .depth_bias_enable(true)
            .depth_bias_constant_factor(2.0);
        let disabled = [vk::PipelineColorBlendAttachmentState::default(); 5];
        let no_color = vk::PipelineColorBlendStateCreateInfo::default()
            .attachments(&disabled[..scene_targets]);
        let depth_info = info
            .stages(&stages[..1])
            .rasterization_state(&biased)
            .color_blend_state(&no_color);
        let mut atlas_stages = stages;
        if let Some(shader) = &atlas {
            atlas_stages[1].module = shader.raw;
        }
        let infos = [info, depth_info, info.stages(&atlas_stages)];
        let requests = &infos[..1 + usize::from(prepass) + usize::from(specialize)];
        // SAFETY: las variantes comparten layout y formatos vivos. La segunda
        // solo escribe profundidad dentro de la misma instancia de rendering.
        let pipelines = match unsafe {
            device.create_graphics_pipelines(vk::PipelineCache::null(), requests, None)
        } {
            Ok(pipelines) => pipelines,
            Err((pipelines, error)) => {
                // SAFETY: solo se liberan objetos no nulos creados por esta llamada.
                unsafe {
                    for pipeline in pipelines
                        .into_iter()
                        .filter(|pipeline| *pipeline != vk::Pipeline::null())
                    {
                        device.destroy_pipeline(pipeline, None);
                    }
                    device.destroy_pipeline_layout(layout, None);
                }
                return Err(Error::Vulkan(error));
            }
        };
        Ok(Self {
            palette,
            history_palette: None,
            flavor,
            start: std::time::Instant::now(),
            device: device.clone(),
            layout,
            pipeline: pipelines[0],
            prepass: pipelines.get(1).copied(),
            atlas: pipelines.get(2).copied(),
            format,
            cull_ranges,
            vector_lantern: if terrain && !shadows && !planar {
                crate::scene::vector_mode()
            } else {
                0
            },
            visibility_trace: (terrain
                && !shadows
                && !planar
                && std::env::var_os("PLUSD_VECTOR_TRACE").is_some())
            .then(|| std::cell::Cell::new(VisibilityTrace::default())),
        })
    }
    pub(crate) fn elapsed_seconds(&self) -> f32 {
        self.start.elapsed().as_secs_f32()
    }
    pub(crate) fn draw(
        &self,
        command: vk::CommandBuffer,
        extent: vk::Extent2D,
        walk: &[f32; 7],
        compose_params: &[f32; 27],
        daylight: &[u32; 5],
        terrain: Option<SceneDraw<'_>>,
    ) {
        self.draw_selected(
            command,
            extent,
            walk,
            compose_params,
            daylight,
            terrain,
            CasterSelection::All,
        );
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "existing draw contract plus explicit caster selection"
    )]
    pub(crate) fn draw_selected(
        &self,
        command: vk::CommandBuffer,
        extent: vk::Extent2D,
        walk: &[f32; 7],
        compose_params: &[f32; 27],
        daylight: &[u32; 5],
        terrain: Option<SceneDraw<'_>>,
        selection: CasterSelection,
    ) {
        self.draw_selected_prepared(
            command,
            extent,
            walk,
            compose_params,
            daylight,
            terrain,
            selection,
            None,
        );
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "existing caster contract plus immutable frame-local ranges"
    )]
    pub(crate) fn draw_selected_prepared(
        &self,
        command: vk::CommandBuffer,
        extent: vk::Extent2D,
        walk: &[f32; 7],
        compose_params: &[f32; 27],
        daylight: &[u32; 5],
        terrain: Option<SceneDraw<'_>>,
        selection: CasterSelection,
        prepared: Option<&PreparedRanges>,
    ) {
        let viewport = vk::Viewport::default()
            .width(extent.width as f32)
            .height(extent.height as f32)
            .max_depth(1.0);
        let scissor = vk::Rect2D::default().extent(extent);
        // SAFETY: se llama dentro del dynamic rendering compatible y ambos estados dinámicos
        // cubren el attachment actual. La malla y sus índices fueron validados al subirlos.
        unsafe {
            self.device
                .cmd_bind_pipeline(command, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
            self.device.cmd_set_viewport(command, 0, &[viewport]);
            self.device.cmd_set_scissor(command, 0, &[scissor]);
            if let Some((mesh, camera, layers, water_level, indirect_layer)) = terrain {
                self.device.cmd_push_constants(
                    command,
                    self.layout,
                    vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                    0,
                    bytemuck::bytes_of(camera),
                );
                self.device.cmd_push_constants(
                    command,
                    self.layout,
                    vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                    64,
                    bytemuck::bytes_of(&[compose_params[23], compose_params[5]]),
                );
                self.device.cmd_push_constants(
                    command,
                    self.layout,
                    vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                    80,
                    bytemuck::bytes_of(walk),
                );
                self.device.cmd_push_constants(
                    command,
                    self.layout,
                    vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                    72,
                    bytemuck::bytes_of(&[compose_params[24], water_level]),
                );
                self.device.cmd_push_constants(
                    command,
                    self.layout,
                    vk::ShaderStageFlags::FRAGMENT,
                    108,
                    bytemuck::bytes_of(daylight),
                );
                if let Some(set) = &self.palette {
                    self.device.cmd_bind_descriptor_sets(
                        command,
                        vk::PipelineBindPoint::GRAPHICS,
                        self.layout,
                        0,
                        &[set.set],
                        &[],
                    );
                }
                let lvc = lvc::DrawState::new(self, compose_params[5]);
                let meshes = std::iter::once(mesh)
                    .chain(
                        layers
                            .iter()
                            .filter(|(id, layer)| layer.visible && Some(**id) != indirect_layer)
                            .map(|(_, m)| m),
                    )
                    .filter(|m| selection.accepts(m) && lvc.accepts(m));
                let draw = |mesh: &Mesh| {
                    lvc.bind(command, mesh);
                    if matches!(self.vector_lantern, 5..=12)
                        && self.cull_ranges
                        && self.visibility_trace.is_none()
                        && let Some(gpu) = &mesh.vector_gpu
                        && gpu.prepared()
                    {
                        self.device
                            .cmd_bind_vertex_buffers(command, 0, &[mesh.vertices.raw], &[0]);
                        self.device.cmd_bind_index_buffer(
                            command,
                            mesh.indices.raw,
                            0,
                            vk::IndexType::UINT32,
                        );
                        gpu.draw(command);
                        return;
                    }
                    let selection_start = self
                        .visibility_trace
                        .as_ref()
                        .map(|_| std::time::Instant::now());
                    let computed;
                    let selected = if let Some(cached) = prepared.and_then(|p| p.get(camera, mesh))
                    {
                        cached.as_ref()
                    } else {
                        computed = if self.cull_ranges {
                            mesh.visible_ranges(camera, self.vector_lantern)
                        } else {
                            None
                        };
                        computed.as_ref()
                    };
                    if let (Some(trace), Some(start)) = (&self.visibility_trace, selection_start) {
                        let elapsed = start.elapsed();
                        let mut counter = trace.get();
                        counter.record(mesh, selected, elapsed);
                        trace.set(counter);
                    }
                    self.device
                        .cmd_bind_vertex_buffers(command, 0, &[mesh.vertices.raw], &[0]);
                    self.device.cmd_bind_index_buffer(
                        command,
                        mesh.indices.raw,
                        0,
                        vk::IndexType::UINT32,
                    );
                    if let Some(selected) = selected {
                        for &(first, count) in selected.ranges.iter() {
                            self.device.cmd_draw_indexed(command, count, 1, first, 0, 0);
                        }
                    } else {
                        let (first, count) = mesh.index_window.unwrap_or((0, mesh.count));
                        self.device.cmd_draw_indexed(command, count, 1, first, 0, 0);
                    }
                };
                // No speculative depth from the reflected camera, shadows,
                // cutouts or indirect draws. Preserve the original colour order.
                if let Some(prepass) = self
                    .prepass
                    .filter(|_| meshes.clone().any(|m| m.atlas_only))
                {
                    self.device.cmd_bind_pipeline(
                        command,
                        vk::PipelineBindPoint::GRAPHICS,
                        prepass,
                    );
                    for m in meshes.clone().filter(|m| m.atlas_only) {
                        draw(m);
                    }
                    self.device.cmd_bind_pipeline(
                        command,
                        vk::PipelineBindPoint::GRAPHICS,
                        self.pipeline,
                    );
                }
                let mut current = self.pipeline;
                for m in meshes {
                    let pipeline = self.atlas.filter(|_| m.atlas_only).unwrap_or(self.pipeline);
                    if pipeline != current {
                        self.device.cmd_bind_pipeline(
                            command,
                            vk::PipelineBindPoint::GRAPHICS,
                            pipeline,
                        );
                        current = pipeline;
                    }
                    draw(m);
                }
                if let Some(trace) = &self.visibility_trace {
                    let mut counter = trace.get();
                    counter.finish_pass();
                    trace.set(counter);
                }
                lvc.restore(command);
                // The optional indirect eye draw inherits our original pipeline.
                if current != self.pipeline {
                    self.device.cmd_bind_pipeline(
                        command,
                        vk::PipelineBindPoint::GRAPHICS,
                        self.pipeline,
                    );
                }
            } else {
                if let Some(set) = &self.palette {
                    self.device.cmd_push_constants(
                        command,
                        self.layout,
                        vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                        0,
                        bytemuck::cast_slice(&compose_params[9..25]),
                    );
                    self.device.cmd_push_constants(
                        command,
                        self.layout,
                        vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                        64,
                        bytemuck::cast_slice(&compose_params[..8]),
                    );
                    self.device.cmd_push_constants(
                        command,
                        self.layout,
                        vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                        96,
                        bytemuck::bytes_of(&[
                            compose_params[8],
                            compose_params[25],
                            compose_params[26],
                        ]),
                    );
                    self.device.cmd_bind_descriptor_sets(
                        command,
                        vk::PipelineBindPoint::GRAPHICS,
                        self.layout,
                        0,
                        &[set.set],
                        &[],
                    );
                    self.device.cmd_push_constants(
                        command,
                        self.layout,
                        vk::ShaderStageFlags::FRAGMENT,
                        108,
                        bytemuck::bytes_of(daylight),
                    );
                }
                if compose_params[5] == 31.0 && self.format == vk::Format::R32G32B32A32_SFLOAT {
                    self.device
                        .cmd_draw(command, 6, compose_params[11] as u32, 0, 0);
                } else {
                    self.device.cmd_draw(command, 3, 1, 0, 0);
                }
            }
        }
    }
}
impl Drop for Pipeline {
    fn drop(&mut self) {
        if let Some(trace) = &self.visibility_trace {
            trace.get().report();
        }
        // SAFETY: Present espera al dispositivo antes de sustituir o destruir el pipeline.
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            if let Some(prepass) = self.prepass {
                self.device.destroy_pipeline(prepass, None);
            }
            if let Some(atlas) = self.atlas {
                self.device.destroy_pipeline(atlas, None);
            }
            self.device.destroy_pipeline_layout(self.layout, None);
        }
    }
}
struct Shader<'a> {
    device: &'a ash::Device,
    raw: vk::ShaderModule,
}
impl<'a> Shader<'a> {
    fn new(device: &'a ash::Device, bytes: &[u8]) -> Result<Self, Error> {
        let code = ash::util::read_spv(&mut Cursor::new(bytes))
            .map_err(|_| Error::Unsupported("SPIR-V de vista previa inválido"))?;
        // SAFETY: build.rs compila y valida los shaders internos con spirv-val.
        let raw = unsafe {
            device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)
        }
        .map_err(Error::Vulkan)?;
        Ok(Self { device, raw })
    }
}
impl Drop for Shader<'_> {
    fn drop(&mut self) {
        // SAFETY: la creación de pipelines ha terminado y Vulkan ya no necesita el módulo.
        unsafe { self.device.destroy_shader_module(self.raw, None) };
    }
}
