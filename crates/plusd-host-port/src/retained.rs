use super::{Command, Texture, validate_geometry};
use serde::Deserialize;

pub struct RetainedFrame {
    pub clear: [f32; 4],
    pub changes: Vec<ResourceChange>,
    pub depth: bool,
    pub draws: Vec<DrawRef>,
}

pub enum ResourceChange {
    UploadMesh {
        id: u32,
        vertices: Vec<[f32; 5]>,
        indices: Vec<u16>,
    },
    UploadTexture {
        id: u32,
        texture: Texture,
    },
    DropMesh(u32),
    DropTexture(u32),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawRef {
    pub mesh: u32,
    pub texture: u32,
    pub offset: [f32; 2],
    pub pipeline: Option<PipelineState>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PipelineState {
    pub depth: Depth,
    pub cull: Cull,
    pub front_ccw: bool,
    pub blend: Blend,
    pub color_mask: u8,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Depth {
    Disabled,
    LessWrite,
    LessRead,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cull {
    None,
    Front,
    Back,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Blend {
    Opaque,
    Alpha,
}

impl RetainedFrame {
    pub(super) fn parse(
        clear: [f32; 4],
        version: u32,
        commands: impl Iterator<Item = Command>,
    ) -> Result<Self, &'static str> {
        let mut changes = Vec::new();
        let mut draws = Vec::new();
        let depth = version >= 4;
        let draw_limit = match version {
            5 => 64,
            4 => 16,
            _ => 1,
        };
        for command in commands {
            if let Command::DrawRetained(draw) = command {
                if draws.len() == draw_limit
                    || draw.mesh == 0
                    || draw.texture == 0
                    || draw.pipeline.is_some() != (version == 5)
                    || draw
                        .pipeline
                        .as_ref()
                        .is_some_and(|state| state.color_mask > 15)
                    || !draw.offset.iter().all(|value| (-2.0..=2.0).contains(value))
                {
                    return Err("referencia, desplazamiento o número de dibujos inválido");
                }
                draws.push(draw);
                continue;
            }
            if !draws.is_empty() || changes.len() == 32 {
                return Err("el lote admite hasta 32 cambios de recursos antes de dibujar");
            }
            let change = match command {
                Command::UploadMesh {
                    id,
                    vertices,
                    indices,
                } if id != 0 => {
                    validate_geometry(&vertices, &indices)?;
                    ResourceChange::UploadMesh {
                        id,
                        vertices,
                        indices,
                    }
                }
                Command::UploadTexture { id, texture } if id != 0 => {
                    texture.validate()?;
                    ResourceChange::UploadTexture { id, texture }
                }
                Command::DropMesh { id } if id != 0 => ResourceChange::DropMesh(id),
                Command::DropTexture { id } if id != 0 => ResourceChange::DropTexture(id),
                _ => return Err("comando o identificador inválido para HOST PORT"),
            };
            changes.push(change);
        }
        Ok(Self {
            clear,
            changes,
            depth,
            draws,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{Frame, parse_batch};

    #[test]
    fn a_retained_draw_has_no_geometry_payload_and_must_be_last() {
        let clear = r#"{"op":"clear_color","rgba":[0,0,0,1]}"#;
        let draw = r#"{"op":"draw_retained","mesh":1,"texture":2,"offset":[0.5,0]}"#;
        let drop_mesh = r#"{"op":"drop_mesh","id":1}"#;
        let batch = format!(r#"{{"version":3,"commands":[{clear},{draw}]}}"#);
        let Ok(Frame::Retained(frame)) = parse_batch(batch.as_bytes()) else {
            panic!("retained frame was rejected");
        };
        assert!(frame.changes.is_empty());
        assert_eq!(frame.draws[0].mesh, 1);
        let invalid = format!(r#"{{"version":3,"commands":[{clear},{draw},{drop_mesh}]}}"#);
        assert!(parse_batch(invalid.as_bytes()).is_err());
        let multi = format!(r#"{{"version":4,"commands":[{clear},{draw},{draw}]}}"#);
        let Ok(Frame::Retained(frame)) = parse_batch(multi.as_bytes()) else {
            panic!("depth pass was rejected");
        };
        assert!(frame.depth);
        assert_eq!(frame.draws.len(), 2);
        assert!(parse_batch(multi.replace("\"version\":4", "\"version\":3").as_bytes()).is_err());
    }
    #[test]
    fn v5_accepts_a_pipeline_for_each_draw_and_checks_masks() {
        let clear = r#"{"op":"clear_color","rgba":[0,0,0,1]}"#;
        let draw = r#"{"op":"draw_retained","mesh":1,"texture":2,"offset":[0,0],"pipeline":{"depth":"disabled","cull":"none","front_ccw":true,"blend":"alpha","color_mask":15}}"#;
        let draws = std::iter::repeat_n(draw, 17).collect::<Vec<_>>().join(",");
        let batch = format!(r#"{{"version":5,"commands":[{clear},{draws}]}}"#);
        let Ok(Frame::Retained(frame)) = parse_batch(batch.as_bytes()) else {
            panic!("v5 pipeline was rejected");
        };
        assert_eq!(frame.draws.len(), 17);
        assert!(
            parse_batch(
                batch
                    .replace("\"color_mask\":15", "\"color_mask\":16")
                    .as_bytes()
            )
            .is_err()
        );
    }
}
