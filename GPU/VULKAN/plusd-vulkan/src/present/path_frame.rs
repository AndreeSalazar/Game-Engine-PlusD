//! Optional CINE path signal images. The normal frame allocates none of these.
use super::{FrameImage, HDR, MemoryInfo, Pipeline};
use crate::{Error, memory::Buffer};
use ash::vk;

enum Transport {
    Graphics {
        pass: Box<[Pipeline; 3]>,
        scratch: FrameImage,
    },
    Fused(Box<super::path_fused::Fused>),
    Rvs(Box<crate::rvs_live::Live>),
}
pub(super) struct PathFrame {
    transport: Transport,
    pub(super) raw: FrameImage,
    filtered: FrameImage,
}
impl PathFrame {
    pub(super) fn new(
        device: &ash::Device,
        memory: MemoryInfo,
        extent: vk::Extent2D,
        views: [vk::ImageView; 10],
        probe: &Buffer,
    ) -> Result<Self, Error> {
        if crate::rvs_live::enabled() {
            if crate::cine_path_filter::frame_enabled() {
                return Err(Error::Unsupported("RVS live and CINE filter conflict"));
            }
            let raw = FrameImage::new(device, memory, extent, vk::Format::R32G32B32A32_UINT)?;
            let filtered = FrameImage::storage_color(device, memory, extent, HDR)?;
            let transport = Transport::Rvs(Box::new(crate::rvs_live::Live::new(
                device,
                raw.view,
                filtered.view,
                probe,
            )?));
            eprintln!(
                "RVS_LIVE ready {}x{} RGBA32_UINT producer -> resident compute, no guide copy",
                extent.width, extent.height
            );
            return Ok(Self {
                transport,
                raw,
                filtered,
            });
        }
        let raw = FrameImage::new(device, memory, extent, HDR)?;
        if crate::cine_path_filter::frame_fused() {
            let filtered = FrameImage::storage_color(device, memory, extent, HDR)?;
            let transport = Transport::Fused(Box::new(super::path_fused::Fused::new(
                device,
                [raw.view, views[1], views[7], filtered.view],
            )?));
            eprintln!(
                "CINE_PATH_FRAME ready {}x{} fused two RGBA16F images",
                extent.width, extent.height
            );
            return Ok(Self {
                transport,
                raw,
                filtered,
            });
        }
        let filtered = FrameImage::new(device, memory, extent, HDR)?;
        let scratch = FrameImage::new(device, memory, extent, HDR)?;
        let make = |source| {
            let mut inputs = views.to_vec();
            inputs.extend([source, views[0]]);
            Pipeline::new_cine_filter_pass(device, HDR, &inputs, probe)
        };
        let last = if crate::cine_path_filter::frame_delta() {
            let mut inputs = views.to_vec();
            inputs.extend([scratch.view, raw.view]);
            eprintln!("CINE_PATH_FRAME compact signed delta");
            Pipeline::new_cine_delta_pass(device, HDR, &inputs, probe)?
        } else {
            make(scratch.view)?
        };
        let pass = [make(raw.view)?, make(filtered.view)?, last];
        if crate::cine_path_filter::frame_fast() {
            eprintln!("CINE_PATH_FRAME fast ordered stencil");
        }
        eprintln!(
            "CINE_PATH_FRAME ready {}x{} three RGBA16F images",
            extent.width, extent.height
        );
        Ok(Self {
            transport: Transport::Graphics {
                pass: Box::new(pass),
                scratch,
            },
            raw,
            filtered,
        })
    }
    pub(super) fn compose_views(&self) -> [vk::ImageView; 2] {
        [
            self.filtered.view,
            if self.is_rvs() {
                self.filtered.view
            } else {
                self.raw.view
            },
        ]
    }

    pub(super) fn uses_compute(&self) -> bool {
        matches!(self.transport, Transport::Fused(_) | Transport::Rvs(_))
    }

    pub(super) fn is_rvs(&self) -> bool {
        matches!(self.transport, Transport::Rvs(_))
    }
    pub(super) fn record(
        &self,
        device: &ash::Device,
        command: vk::CommandBuffer,
        extent: vk::Extent2D,
        attachment: vk::RenderingAttachmentInfo<'_>,
        info: vk::RenderingInfo<'_>,
        live: (&[[f32; 4]; 4], u32),
    ) {
        self.raw
            .color_sample_for_compute(command, self.uses_compute());
        let (pass, scratch) = match &self.transport {
            Transport::Rvs(rvs) => {
                self.filtered.prepare_storage_write(command);
                rvs.dispatch(command, extent, live.0, live.1);
                self.filtered.storage_sample(command);
                return;
            }
            Transport::Fused(fused) => {
                self.filtered.prepare_storage_write(command);
                fused.dispatch(command, extent);
                self.filtered.storage_sample(command);
                return;
            }
            Transport::Graphics { pass, scratch } => (pass, scratch),
        };
        for (i, stride) in [1., 2., 4.].into_iter().enumerate() {
            if i == 2 {
                // SAFETY: pass 2 finished its read of ping[0]; the next pass
                // discards and overwrites it, so order the WAR explicitly.
                unsafe {
                    device.cmd_pipeline_barrier2(
                        command,
                        &vk::DependencyInfo::default().memory_barriers(&[
                            vk::MemoryBarrier2::default()
                                .src_stage_mask(vk::PipelineStageFlags2::FRAGMENT_SHADER)
                                .src_access_mask(vk::AccessFlags2::SHADER_SAMPLED_READ)
                                .dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                                .dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE),
                        ]),
                    );
                }
            }
            let target = if i % 2 == 0 { &self.filtered } else { scratch };
            target.color_transition(command, false);
            let colors = [attachment
                .image_view(target.view)
                .load_op(vk::AttachmentLoadOp::DONT_CARE)];
            let render = info.color_attachments(&colors);
            let mut packet = [0.; 27];
            packet[5] = stride;
            // SAFETY: source and destination never alias; all views have HDR format.
            unsafe {
                device.cmd_begin_rendering(command, &render);
            }
            pass[i].draw(command, extent, &[0.; 7], &packet, &[0; 5], None);
            unsafe {
                device.cmd_end_rendering(command);
            }
            target.color_transition(command, true);
        }
    }
}

impl super::SceneFrame {
    pub(super) fn scene_color_targets<'a>(
        &self,
        command: vk::CommandBuffer,
        attachment: vk::RenderingAttachmentInfo<'a>,
    ) -> ([vk::RenderingAttachmentInfo<'a>; 5], usize) {
        // Write scene color, geometry, motion and split lighting for composition.
        let f = self;
        f.hdr.color_transition(command, false);
        f.geometry.color_transition(command, false);
        f.motion.color_transition(command, false);
        f.light.color_transition(command, false);
        let mut targets = [
            attachment.image_view(f.hdr.view),
            attachment
                .image_view(f.geometry.view)
                .clear_value(vk::ClearValue {
                    color: vk::ClearColorValue { float32: [0.0; 4] },
                }),
            attachment
                .image_view(f.motion.view)
                .clear_value(vk::ClearValue {
                    color: vk::ClearColorValue { float32: [0.0; 4] },
                }),
            attachment
                .image_view(f.light.view)
                .clear_value(vk::ClearValue {
                    color: vk::ClearColorValue { float32: [0.0; 4] },
                }),
            attachment.image_view(f.hdr.view),
        ];
        let count = if let Some(path) = &f.path_frame {
            path.raw.color_transition(command, false);
            targets[4] = attachment
                .image_view(path.raw.view)
                .clear_value(vk::ClearValue {
                    color: if path.is_rvs() {
                        vk::ClearColorValue { uint32: [0; 4] }
                    } else {
                        vk::ClearColorValue { float32: [0.; 4] }
                    },
                });
            5
        } else {
            4
        };
        (targets, count)
    }
}
