//! File I/O and binding of persisted ruins to a Nieves scene.
use super::super::fracture_asset;
use super::{AnyError, Lab, MAX_LIVE_CUTS, Scene, Structure, WallSet};
use plusd_destruction::RigidCheckpoint;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::Path,
};

const FORMAT: &str = "plusd.nieves-ruins.v1";
const MAX_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    format: String,
    scene_seed: u32,
    base: [[u64; 2]; 2],
    materials: u64,
    #[serde(default)]
    cut_variation: [u32; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    layout: Option<Layout>,
    ruins: [Option<Ruin>; 2],
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Layout {
    seed: u32,
    generations: [u32; 2],
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ruin {
    origin: [f32; 3],
    cuts: usize,
    mesh: fracture_asset::Asset,
    state: RigidCheckpoint,
}

fn decode(reader: impl Read) -> Result<Save, AnyError> {
    let mut bytes = Vec::new();
    reader.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Nieves ruins save exceeds size limit".into());
    }
    let save: Save = serde_json::from_slice(&bytes)?;
    if save.format != FORMAT {
        return Err("unsupported Nieves ruins save format".into());
    }
    Ok(save)
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), AnyError> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let name = path.file_name().ok_or("ruins file needs a filename")?;
    let mut tmp_name = name.to_os_string();
    tmp_name.push(format!(".{}.{}.tmp", std::process::id(), nonce));
    let tmp = path.with_file_name(tmp_name);
    let mut file = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    let write = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = write.and_then(|()| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    Ok(result?)
}

fn digest(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |d, v| {
        (d ^ u64::from(*v)).wrapping_mul(0x100_0000_01b3)
    })
}

impl Lab {
    fn base_keys(wall: &WallSet) -> Result<[[u64; 2]; 2], AnyError> {
        let key = |i| -> Result<[u64; 2], AnyError> {
            let asset = wall.asset(i);
            Ok([
                u64::from(asset.signature().0),
                digest(&serde_json::to_vec(asset)?),
            ])
        };
        Ok([key(0)?, key(1)?])
    }

    pub(in super::super) fn save_ruins(&self, path: &Path, scene: &Scene) -> Result<(), AnyError> {
        let proximity = self
            .proximity
            .as_ref()
            .ok_or("ruins save needs proximity")?;
        let wall = self.wall.as_ref().ok_or("ruins save needs a wall")?;
        let mut save = Save {
            format: FORMAT.into(),
            scene_seed: scene.seed,
            base: Self::base_keys(wall)?,
            materials: self.profiles.checkpoint_signature(),
            cut_variation: self.cut_variation,
            layout: self.variety.as_ref().filter(|r| r.chaos).map(|r| Layout {
                seed: r.seed,
                generations: self.generations,
            }),
            ruins: [None, None],
        };
        for (i, p) in proximity.iter().enumerate() {
            if p.changed {
                let [x, y, z] = Self::origin(scene, i)?;
                let mesh = self.revisions[i]
                    .as_ref()
                    .unwrap_or_else(|| wall.asset(i))
                    .clone();
                let state = self.sites[i]
                    .as_ref()
                    .and_then(Structure::rigid_checkpoint)
                    .ok_or("ruin is not a serializable rigid structure")?;
                save.ruins[i] = Some(Ruin {
                    origin: [x, y, z + 2.20],
                    cuts: self.split_counts[i],
                    mesh,
                    state,
                });
            }
        }
        let bytes = serde_json::to_vec(&save)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err("Nieves ruins save exceeds size limit".into());
        }
        atomic_write(path, &bytes)?;
        println!(
            "{}",
            serde_json::json!({
                "type":"nieves_ruins_written", "bytes":bytes.len(),
                "changed_sectors": save.ruins.iter().flatten().count(),
                "sector0": self.ruins_probe(0)?,
            })
        );
        Ok(())
    }

    pub(in super::super) fn read_ruins(
        &mut self,
        path: &Path,
        scene: &Scene,
    ) -> Result<bool, AnyError> {
        let file = match File::open(path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e.into()),
        };
        let save = decode(file)?;
        const MISMATCH: &str = "ruins save belongs to a different Nieves scene or wall recipe";
        if save.scene_seed != scene.seed || save.materials != self.profiles.checkpoint_signature() {
            return Err(MISMATCH.into());
        }
        let regenerated = match (&save.layout, self.variety.as_ref()) {
            (Some(layout), Some(recipe)) if recipe.chaos && recipe.seed == layout.seed => {
                Some(WallSet::Generated([
                    recipe.generate(0, layout.generations[0])?,
                    recipe.generate(1, layout.generations[1])?,
                ]))
            }
            (None, None) => None,
            _ => return Err(MISMATCH.into()),
        };
        let wall = regenerated
            .as_ref()
            .or(self.wall.as_ref())
            .ok_or("ruins save needs a wall")?;
        if save.base != Self::base_keys(wall)? {
            return Err(MISMATCH.into());
        }
        let mut ready = [None, None];
        for (i, ruin) in save.ruins.into_iter().enumerate() {
            let Some(mut ruin) = ruin else { continue };
            let [x, y, z] = Self::origin(scene, i)?;
            let origin = [x, y, z + 2.20];
            let base = wall.asset(i);
            if origin != ruin.origin
                || ruin.cuts > MAX_LIVE_CUTS
                || (ruin.cuts == 0 && ruin.mesh.signature() != base.signature())
                || ruin.mesh.fragment_count() < base.fragment_count() + ruin.cuts * 3
            {
                return Err("ruins save has an invalid origin or cut count".into());
            }
            let site = ruin
                .mesh
                .restore_rigid(base, &ruin.state, origin, self.profiles)
                .ok_or("ruins save contains incompatible mesh or rigid state")?;
            ready[i] = Some((site, ruin.mesh, ruin.cuts));
        }
        let p = self
            .proximity
            .as_mut()
            .ok_or("ruins save needs proximity")?;
        self.cut_variation = save.cut_variation;
        if let (Some(layout), Some(wall)) = (save.layout, regenerated) {
            self.generations = layout.generations;
            self.wall = Some(wall);
        }
        for (i, ready) in ready.into_iter().enumerate() {
            if let Some((site, mesh, cuts)) = ready {
                self.role_dirty[i] = site.moving() > 0;
                self.sites[i] = Some(site);
                self.revisions[i] = Some(mesh);
                self.split_counts[i] = cuts;
                p[i].changed = true;
            }
        }
        Ok(true)
    }

    pub(super) fn ruins_probe(&self, index: usize) -> Result<serde_json::Value, AnyError> {
        let Some(site) = self.sites[index].as_ref() else {
            return Ok(serde_json::Value::Null);
        };
        let state = site
            .rigid_checkpoint()
            .ok_or("missing 3D ruin checkpoint")?;
        // Exact, order-stable diagnostic of physics state, convex bounds and revised visual geometry.
        let bounds = site
            .pieces()
            .map(|p| site.collider_bounds(p.id).map(|b| [b.min, b.max]))
            .collect::<Vec<_>>();
        let mesh = self.revisions[index]
            .as_ref()
            .or_else(|| self.wall.as_ref().map(|w| w.asset(index)));
        let bytes = serde_json::to_vec(&(state, bounds, mesh))?;
        let digest = digest(&bytes);
        Ok(serde_json::json!({
            "digest": format!("{digest:016x}"), "pieces":site.pieces().len(),
            "sleeping":site.sleeping(), "moving":site.moving(), "joints":site.intact_bonds(),
            "cuts":self.split_counts[index], "impact_pending":self.burst.is_some(),
            "rubble_roles":self.rubble_data(index),
        }))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slot_can_be_replaced_and_partial_json_is_rejected() {
        let key = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        // Cargo has already written the test executable here, even when the
        // platform TEMP directory is blocked by Windows policy. Keep test
        // files in a private, unique directory beside the build, never in a
        // player's save folder. This still exercises the real atomic writer.
        let executable = std::env::current_exe().expect("locate Cargo test binary");
        let scratch = executable
            .parent()
            .expect("Cargo test binary has a parent")
            .join(format!("plusd-ruins-test-{}-{key}", std::process::id()));
        fs::create_dir(&scratch).unwrap_or_else(|error| {
            panic!(
                "cannot create ruins test directory {}: {error}",
                scratch.display()
            )
        });
        let path = scratch.join("slot.json");
        atomic_write(&path, b"first").expect("create save");
        assert_eq!(fs::read(&path).unwrap(), b"first");
        atomic_write(&path, b"second").expect("replace save");
        assert_eq!(fs::read(&path).unwrap(), b"second");
        // The successful replace must not leave the temporary writer behind.
        assert_eq!(fs::read_dir(&scratch).unwrap().count(), 1);
        fs::remove_file(&path).unwrap();
        fs::remove_dir(&scratch).unwrap();
        assert!(decode(&b"{\"format\": "[..]).is_err());
    }
}
