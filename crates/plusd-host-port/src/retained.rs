use super::{Command, Texture, validate_geometry};
use serde::Deserialize;

pub struct RetainedFrame {
    pub clear: [f32; 4],
    pub changes: Vec<ResourceChange>,
    pub compute: Option<DispatchFill>,
    pub depth: bool,
    pub draws: Vec<PassDraw>,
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
    CreateStorageTexture {
        id: u32,
        size: [u32; 2],
    },
    DropMesh(u32),
    DropTexture(u32),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DispatchFill {
    pub texture: u32,
    pub even: [f32; 4],
    pub odd: [f32; 4],
}

pub enum PassDraw {
    Indexed(DrawRef),
    Screen(ScreenRef),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenRef {
    pub texture: u32,
    pub tint: [f32; 4],
    pub pipeline: PipelineState,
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
        let mut compute = None;
        let depth = version >= 4;
        let draw_limit = match version {
            5..=7 => 64,
            4 => 16,
            _ => 1,
        };
        for command in commands {
            let command = match command {
                Command::DispatchFill(fill) if version == 7 => {
                    if !draws.is_empty()
                        || compute.is_some()
                        || fill.texture == 0
                        || !fill
                            .even
                            .iter()
                            .chain(&fill.odd)
                            .all(|value| (0.0..=1.0).contains(value))
                    {
                        return Err(
                            "el despacho debe preceder los dibujos y usar colores normalizados",
                        );
                    }
                    compute = Some(fill);
                    continue;
                }
                Command::DrawScreen(draw) if version >= 6 => {
                    if draws.len() == draw_limit
                        || draw.texture == 0
                        || draw.pipeline.color_mask > 15
                        || !draw.tint.iter().all(|value| (0.0..=1.0).contains(value))
                    {
                        return Err("textura, constante o número de dibujos directos inválido");
                    }
                    draws.push(PassDraw::Screen(draw));
                    continue;
                }
                command => command,
            };
            if let Command::DrawRetained(draw) = command {
                if draws.len() == draw_limit
                    || draw.mesh == 0
                    || draw.texture == 0
                    || draw.pipeline.is_some() != (version >= 5)
                    || draw
                        .pipeline
                        .as_ref()
                        .is_some_and(|state| state.color_mask > 15)
                    || !draw.offset.iter().all(|value| (-2.0..=2.0).contains(value))
                {
                    return Err("referencia, desplazamiento o número de dibujos inválido");
                }
                draws.push(PassDraw::Indexed(draw));
                continue;
            }
            if compute.is_some() || !draws.is_empty() || changes.len() == 32 {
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
                Command::CreateStorageTexture { id, size }
                    if version == 7 && id != 0 && size.iter().all(|n| (1..=512).contains(n)) =>
                {
                    ResourceChange::CreateStorageTexture { id, size }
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
            compute,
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
        assert!(matches!(&frame.draws[0], super::PassDraw::Indexed(draw) if draw.mesh == 1));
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
    #[test]
    fn screen_draw_requires_v6_and_a_normalized_tint() {
        let clear = r#"{"op":"clear_color","rgba":[0,0,0,1]}"#;
        let screen = r#"{"op":"draw_screen","texture":9,"tint":[1,0.5,0,1],"pipeline":{"depth":"disabled","cull":"none","front_ccw":true,"blend":"opaque","color_mask":15}}"#;
        let batch = format!(r#"{{"version":6,"commands":[{clear},{screen}]}}"#);
        let Ok(Frame::Retained(frame)) = parse_batch(batch.as_bytes()) else {
            panic!("screen draw was rejected");
        };
        assert!(matches!(&frame.draws[0], super::PassDraw::Screen(draw) if draw.texture == 9));
        assert!(parse_batch(batch.replace("\"version\":6", "\"version\":5").as_bytes()).is_err());
        assert!(parse_batch(batch.replace("0.5", "1.5").as_bytes()).is_err());
    }
    #[test]
    fn compute_requires_v7_and_precedes_draws() {
        let clear = r#"{"op":"clear_color","rgba":[0,0,0,1]}"#;
        let fill = r#"{"op":"dispatch_fill","texture":2,"even":[1,0,0,1],"odd":[0,0,1,1]}"#;
        let screen = r#"{"op":"draw_screen","texture":2,"tint":[1,1,1,1],"pipeline":{"depth":"disabled","cull":"none","front_ccw":true,"blend":"opaque","color_mask":15}}"#;
        let valid = format!(r#"{{"version":7,"commands":[{clear},{fill},{screen}]}}"#);
        let Ok(Frame::Retained(frame)) = parse_batch(valid.as_bytes()) else {
            panic!("compute-to-draw batch was rejected");
        };
        assert_eq!(frame.compute.unwrap().texture, 2);
        let late = format!(r#"{{"version":7,"commands":[{clear},{screen},{fill}]}}"#);
        assert!(parse_batch(late.as_bytes()).is_err());
        assert!(parse_batch(valid.replace("\"version\":7", "\"version\":6").as_bytes()).is_err());
    }
}
