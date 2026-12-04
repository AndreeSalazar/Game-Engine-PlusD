use super::{Command, Texture, validate_geometry};
use serde::Deserialize;

pub struct RetainedFrame {
    pub clear: [f32; 4],
    pub changes: Vec<ResourceChange>,
    pub draw: Option<DrawRef>,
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
}

impl RetainedFrame {
    pub(super) fn parse(
        clear: [f32; 4],
        mut commands: impl Iterator<Item = Command>,
    ) -> Result<Self, &'static str> {
        let mut changes = Vec::new();
        let mut draw = None;
        while let Some(command) = commands.next() {
            if changes.len() >= 32 && !matches!(command, Command::DrawRetained(_)) {
                return Err("el lote v3 admite hasta 32 cambios de recursos");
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
                Command::DrawRetained(reference)
                    if reference.mesh != 0
                        && reference.texture != 0
                        && reference
                            .offset
                            .iter()
                            .all(|value| (-2.0..=2.0).contains(value)) =>
                {
                    if commands.next().is_some() {
                        return Err("draw_retained debe ser el último comando del lote");
                    }
                    draw = Some(reference);
                    break;
                }
                _ => {
                    return Err(
                        "comando, identificador o desplazamiento inválido para HOST PORT v3",
                    );
                }
            };
            changes.push(change);
        }
        Ok(Self {
            clear,
            changes,
            draw,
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
        assert_eq!(frame.draw.unwrap().mesh, 1);
        let invalid = format!(r#"{{"version":3,"commands":[{clear},{draw},{drop_mesh}]}}"#);
        assert!(parse_batch(invalid.as_bytes()).is_err());
    }
}
