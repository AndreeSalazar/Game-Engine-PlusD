//! Explicit versioned asset recipe for the laboratory, not a renderer config.
use super::scene::AnyError;
use plusd_destruction::{Profile, Profiles};
use serde::Deserialize;
use std::{io::Read, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Database {
    version: u32,
    materials: Materials,
    joint_multipliers: Joints,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Materials {
    brick: Entry,
    stone: Entry,
    wood: Entry,
    steel: Entry,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Joints {
    mortar: f32,
    bedding: f32,
    fastener: f32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    density: f32,
    cohesion: f32,
    chip_at: f32,
    cuts: u8,
    depth: f32,
    interior: [f32; 3],
}
impl From<Entry> for Profile {
    fn from(e: Entry) -> Self {
        Self {
            density: e.density,
            cohesion: e.cohesion,
            chip_at: e.chip_at,
            cuts: e.cuts,
            depth: e.depth,
            interior: e.interior,
        }
    }
}
fn parse(bytes: &[u8]) -> Result<Profiles, AnyError> {
    let db: Database = serde_json::from_slice(bytes)?;
    if db.version != 1 {
        return Err("unsupported FractureMaterials.json version".into());
    }
    let Materials {
        brick,
        stone,
        wood,
        steel,
    } = db.materials;
    let Joints {
        mortar,
        bedding,
        fastener,
    } = db.joint_multipliers;
    Profiles::new(
        [brick.into(), stone.into(), wood.into(), steel.into()],
        [mortar, bedding, fastener],
    )
    .ok_or_else(|| "invalid material or joint limits in FractureMaterials.json".into())
}

pub(super) fn load(project: &Path) -> Result<Profiles, AnyError> {
    let root = project.canonicalize()?;
    let path = root.join("ProjectSettings/FractureMaterials.json");
    let path = match path.canonicalize() {
        Ok(path) if path.starts_with(&root) => path,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Profiles::default()),
        _ => return Err("FractureMaterials.json must stay inside the project".into()),
    };
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(16_385)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 16_384 {
        return Err("FractureMaterials.json exceeds 16 KiB".into());
    }
    parse(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use plusd_destruction::Material;
    const FILE: &str = include_str!(
        "../../../projects/Test 3D World/Labs/Nieves/ProjectSettings/FractureMaterials.json"
    );
    #[test]
    fn profiles_reload_edits_and_reject_invalid_input() {
        assert!(parse(FILE.as_bytes()).is_ok());
        let mut data: serde_json::Value = serde_json::from_str(FILE).unwrap();
        data["materials"]["brick"]["cuts"] = serde_json::json!(1);
        data["materials"]["brick"]["depth"] = serde_json::json!(0.30);
        assert_eq!(
            parse(&serde_json::to_vec(&data).unwrap())
                .unwrap()
                .for_material(Material::Masonry)
                .cuts,
            1
        );
        data["materials"]["brick"]["cuts"] = serde_json::json!(15);
        assert!(parse(&serde_json::to_vec(&data).unwrap()).is_err());
        assert!(parse(b"{}").is_err());
    }
}
