use std::{error::Error, process::ExitCode, sync::mpsc::TryRecvError};

use plusd_host_port::{
    self as host_port, Blend, Cull, Depth, Frame, LegacyFrame, PassDraw, ResourceChange, Texture,
};
use plusd_render::{
    Backend, ExternalBlend, ExternalCompute, ExternalCull, ExternalDepth, ExternalDraw,
    ExternalGeometry, ExternalMesh, ExternalUpdate, Filter, PipelineState, Renderer, RetainedDraw,
    TextureData, Wrap,
};
use plusd_window::{Event, Window, WindowConfig};

#[derive(Debug)]
struct EndOfStream;

impl std::fmt::Display for EndOfStream {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("fin de HOST PORT")
    }
}

impl Error for EndOfStream {}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) if error.is::<EndOfStream>() => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("HOST PORT D3D12: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    if args
        .next()
        .is_none_or(|argument| argument != "--flujo-lotes")
    {
        return Err("uso: host_port_dx12 --flujo-lotes (NDJSON por stdin)".into());
    }
    let confirm_gpu = match args.next() {
        None => false,
        Some(flag) if flag == "--confirmar-gpu" && args.next().is_none() => true,
        _ => return Err("opción HOST PORT desconocida".into()),
    };
    let mut renderer: Option<Renderer<Window>> = None;
    let mut receiver = None;
    let mut pending = None;
    let mut frame_number = 0u64;
    plusd_window::run(
        WindowConfig {
            title: "PlusD · HOST PORT · Direct3D 12",
            logical_size: [1280, 720],
        },
        |window, event| {
            match event {
                Event::Ready => {
                    let gpu = pollster::block_on(Renderer::new(window.clone(), Backend::Dx12))?;
                    eprintln!("HOST PORT D3D12: {}", gpu.adapter_summary());
                    renderer = Some(gpu);
                    let wake = window.clone();
                    receiver = Some(host_port::command_pipe(move || wake.request_redraw()));
                    window.request_redraw();
                }
                Event::RedrawRequested => {
                    let size = window.drawable_size();
                    if size.contains(&0) {
                        return Ok(());
                    }
                    let (Some(gpu), Some(receiver)) = (renderer.as_mut(), &receiver) else {
                        return Ok(());
                    };
                    let frame = match pending.take() {
                        Some(frame) => frame,
                        None => match receiver.try_recv() {
                            Ok(frame) => frame?,
                            Err(TryRecvError::Empty) => return Ok(()),
                            Err(TryRecvError::Disconnected) => return Err(Box::new(EndOfStream)),
                        },
                    };
                    let changes;
                    let draws;
                    let (rgba, draw) = match &frame {
                        Frame::Legacy(LegacyFrame::Clear(rgba)) => (*rgba, ExternalDraw::Clear),
                        Frame::Legacy(LegacyFrame::PreviewTriangle(rgba)) => {
                            (*rgba, ExternalDraw::Triangle)
                        }
                        Frame::Indexed { clear, mesh } => (
                            *clear,
                            ExternalDraw::Indexed(ExternalMesh {
                                vertices: &mesh.vertices,
                                indices: &mesh.indices,
                                texture: texture_data(&mesh.texture),
                            }),
                        ),
                        Frame::Retained(frame) => {
                            changes = frame
                                .changes
                                .iter()
                                .map(external_update)
                                .collect::<Vec<_>>();
                            draws = frame.draws.iter().map(external_draw).collect::<Vec<_>>();
                            (
                                frame.clear,
                                ExternalDraw::Retained {
                                    changes: &changes,
                                    compute: frame.compute.as_ref().map(|fill| ExternalCompute {
                                        texture: fill.texture,
                                        even: fill.even,
                                        odd: fill.odd,
                                    }),
                                    depth: frame.depth,
                                    draws: &draws,
                                },
                            )
                        }
                    };
                    if let Some(submission) =
                        gpu.present_external_frame(size, rgba, draw, || {
                            window.pre_present_notify()
                        })?
                    {
                        frame_number += 1;
                        if confirm_gpu {
                            gpu.wait_external_gpu(submission)?;
                            println!("host-port-gpu-completed {frame_number}");
                        }
                        println!("host-port-presented {frame_number}");
                    } else {
                        pending = Some(frame);
                    }
                    window.request_redraw();
                }
                _ => {}
            }
            Ok(())
        },
    )
}

fn texture_data(texture: &Texture) -> TextureData<'_> {
    TextureData {
        size: texture.size,
        rgba8: &texture.rgba8,
        wrap: [Wrap::Clamp; 2],
        min: Filter::Nearest,
        mag: Filter::Nearest,
    }
}

fn external_update(update: &ResourceChange) -> ExternalUpdate<'_> {
    match update {
        ResourceChange::UploadMesh {
            id,
            vertices,
            indices,
        } => ExternalUpdate::UploadMesh {
            id: *id,
            vertices,
            indices,
        },
        ResourceChange::UploadTexture { id, texture } => ExternalUpdate::UploadTexture {
            id: *id,
            texture: texture_data(texture),
        },
        ResourceChange::CreateStorageTexture { id, size } => ExternalUpdate::CreateStorageTexture {
            id: *id,
            size: *size,
        },
        ResourceChange::DropMesh(id) => ExternalUpdate::DropMesh(*id),
        ResourceChange::DropTexture(id) => ExternalUpdate::DropTexture(*id),
    }
}

fn pipeline_state(state: &host_port::PipelineState) -> PipelineState {
    PipelineState {
        depth: match state.depth {
            Depth::Disabled => ExternalDepth::Disabled,
            Depth::LessWrite => ExternalDepth::LessWrite,
            Depth::LessRead => ExternalDepth::LessRead,
        },
        cull: match state.cull {
            Cull::None => ExternalCull::None,
            Cull::Front => ExternalCull::Front,
            Cull::Back => ExternalCull::Back,
        },
        front_ccw: state.front_ccw,
        blend: match state.blend {
            Blend::Opaque => ExternalBlend::Opaque,
            Blend::Alpha => ExternalBlend::Alpha,
        },
        color_mask: state.color_mask,
    }
}

fn external_draw(draw: &PassDraw) -> RetainedDraw {
    match draw {
        PassDraw::Indexed(draw) => RetainedDraw {
            geometry: ExternalGeometry::Indexed(draw.mesh),
            texture: draw.texture,
            offset: draw.offset,
            tint: [1.0; 4],
            pipeline: draw
                .pipeline
                .as_ref()
                .map_or_else(PipelineState::default, pipeline_state),
        },
        PassDraw::Screen(draw) => RetainedDraw {
            geometry: ExternalGeometry::Screen,
            texture: draw.texture,
            offset: [0.0; 2],
            tint: draw.tint,
            pipeline: pipeline_state(&draw.pipeline),
        },
    }
}
