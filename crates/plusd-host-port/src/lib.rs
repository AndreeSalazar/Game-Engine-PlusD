//! Validates external frame data before the application hands it to a renderer.

mod retained;

pub use retained::{
    Blend, Cull, Depth, DispatchFill, DrawRef, PassDraw, PipelineState, ResourceChange,
    RetainedFrame,
};

use serde::Deserialize;
use std::{
    error::Error,
    io::{self, BufRead, Read},
    sync::mpsc::{Receiver, sync_channel},
};

pub const LEGACY_BATCH_BYTES: u64 = 4096;
pub const MAX_BATCH_BYTES: u64 = 65_536;
const MAX_VERTICES: usize = 256;
const MAX_INDICES: usize = 1536;
const MAX_TEXTURE_SIDE: u32 = 32;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    version: u32,
    commands: Vec<Command>,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    ClearColor {
        rgba: [f32; 4],
    },
    Draw {
        pipeline: Pipeline,
    },
    DrawIndexed(IndexedMesh),
    UploadMesh {
        id: u32,
        vertices: Vec<[f32; 5]>,
        indices: Vec<u16>,
    },
    UploadTexture {
        id: u32,
        texture: Texture,
    },
    DropMesh {
        id: u32,
    },
    DropTexture {
        id: u32,
    },
    DrawRetained(DrawRef),
    DrawScreen(retained::ScreenRef),
    CreateStorageTexture {
        id: u32,
        size: [u32; 2],
    },
    DispatchFill(DispatchFill),
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Pipeline {
    PreviewTriangle,
}

#[derive(Clone, Copy)]
pub enum LegacyFrame {
    Clear([f32; 4]),
    PreviewTriangle([f32; 4]),
}

pub enum Frame {
    Legacy(LegacyFrame),
    Indexed { clear: [f32; 4], mesh: IndexedMesh },
    Retained(RetainedFrame),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndexedMesh {
    pub vertices: Vec<[f32; 5]>,
    pub indices: Vec<u16>,
    pub texture: Texture,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Texture {
    pub size: [u32; 2],
    pub rgba8: Vec<u8>,
}

impl Frame {
    pub fn legacy(self) -> Result<LegacyFrame, &'static str> {
        match self {
            Self::Legacy(frame) => Ok(frame),
            Self::Indexed { .. } | Self::Retained(_) => {
                Err("este receptor solo admite lotes de HOST PORT v1")
            }
        }
    }
}

pub fn command_pipe(wake: impl Fn() + Send + 'static) -> Receiver<Result<Frame, String>> {
    let (sender, receiver) = sync_channel(1);
    std::thread::spawn(move || {
        let mut input = io::stdin().lock();
        loop {
            let mut line = Vec::new();
            let result = match Read::by_ref(&mut input)
                .take(MAX_BATCH_BYTES + 1)
                .read_until(b'\n', &mut line)
            {
                Ok(0) => break,
                Ok(_) if line.pop() == Some(b'\n') => parse_batch(&line).map_err(|e| e.to_string()),
                Ok(_) => Err("línea de HOST PORT incompleta o mayor de 65536 bytes".into()),
                Err(error) => Err(error.to_string()),
            };
            let failed = result.is_err();
            if sender.send(result).is_err() {
                return;
            }
            wake();
            if failed {
                break;
            }
        }
        drop(sender);
        wake();
    });
    receiver
}

pub fn parse_batch(bytes: &[u8]) -> Result<Frame, Box<dyn Error>> {
    if bytes.len() as u64 > MAX_BATCH_BYTES {
        return Err("el lote supera 65536 bytes".into());
    }
    let Batch { version, commands } = serde_json::from_slice(bytes)?;
    let mut commands = commands.into_iter();
    let Some(Command::ClearColor { rgba }) = commands.next() else {
        return Err("el lote debe comenzar con clear_color".into());
    };
    if !rgba.iter().all(|value| (0.0..=1.0).contains(value)) {
        return Err("el color del lote debe estar en el intervalo 0 a 1".into());
    }
    if matches!(version, 3..=7) {
        return Ok(Frame::Retained(RetainedFrame::parse(
            rgba, version, commands,
        )?));
    }
    let draw = commands.next();
    if commands.next().is_some() {
        return Err("el lote admite un solo dibujo".into());
    }
    match (version, draw) {
        (1, _) if bytes.len() as u64 > LEGACY_BATCH_BYTES => {
            Err("el lote v1 supera 4096 bytes".into())
        }
        (1, None) => Ok(Frame::Legacy(LegacyFrame::Clear(rgba))),
        (
            1,
            Some(Command::Draw {
                pipeline: Pipeline::PreviewTriangle,
            }),
        ) => Ok(Frame::Legacy(LegacyFrame::PreviewTriangle(rgba))),
        (2, Some(Command::DrawIndexed(mesh))) => {
            mesh.validate()?;
            Ok(Frame::Indexed { clear: rgba, mesh })
        }
        _ => Err("comandos incompatibles con la versión del lote".into()),
    }
}

impl IndexedMesh {
    fn validate(&self) -> Result<(), &'static str> {
        self.texture.validate()?;
        validate_geometry(&self.vertices, &self.indices)
    }
}

impl Texture {
    fn validate(&self) -> Result<(), &'static str> {
        let [width, height] = self.size;
        if !(1..=MAX_TEXTURE_SIDE).contains(&width)
            || !(1..=MAX_TEXTURE_SIDE).contains(&height)
            || self.rgba8.len() != (width * height * 4) as usize
        {
            return Err("la textura debe ser RGBA8 de hasta 32 × 32");
        }
        Ok(())
    }
}

fn validate_geometry(vertices: &[[f32; 5]], indices: &[u16]) -> Result<(), &'static str> {
    if !(3..=MAX_VERTICES).contains(&vertices.len())
        || !vertices.iter().all(|[x, y, z, u, v]| {
            (-1.0..=1.0).contains(x)
                && (-1.0..=1.0).contains(y)
                && [z, u, v]
                    .into_iter()
                    .all(|value| (0.0..=1.0).contains(value))
        })
    {
        return Err("vértices o coordenadas fuera del intervalo admitido");
    }
    if !(3..=MAX_INDICES).contains(&indices.len())
        || !indices.len().is_multiple_of(3)
        || indices
            .iter()
            .any(|&index| usize::from(index) >= vertices.len())
    {
        return Err("índices de triángulo inválidos");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn indexed_payload_is_checked_before_rendering() {
        let mut batch = json!({"version":2,"commands":[{"op":"clear_color","rgba":[0,0,0,1]},
            {"op":"draw_indexed","vertices":[[0,0,0.5,0,0],[1,0,0.5,1,0],[0,1,0.5,0,1]],
            "indices":[0,1,2],"texture":{"size":[1,1],"rgba8":[255,0,0,255]}}]});
        assert!(matches!(
            parse_batch(batch.to_string().as_bytes()),
            Ok(Frame::Indexed { .. })
        ));
        batch["commands"][1]["indices"][2] = json!(3);
        assert!(parse_batch(batch.to_string().as_bytes()).is_err());
        batch["commands"][1]["indices"][2] = json!(2);
        batch["commands"][1]["texture"]["rgba8"] = json!([255]);
        assert!(parse_batch(batch.to_string().as_bytes()).is_err());
    }

    #[test]
    fn version_one_keeps_its_original_limit() {
        let batch = br#"{"version":1,"commands":[{"op":"clear_color","rgba":[0,0,0,1]}]}"#;
        assert!(matches!(
            parse_batch(batch),
            Ok(Frame::Legacy(LegacyFrame::Clear(_)))
        ));
        let mut padded = batch.to_vec();
        padded.resize(LEGACY_BATCH_BYTES as usize + 1, b' ');
        assert!(parse_batch(&padded).is_err());
    }
}
