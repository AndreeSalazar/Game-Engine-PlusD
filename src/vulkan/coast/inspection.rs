//! HOST and the stream prepare exactly the same geometric payload, one layer at a time.
use super::{Coast, Layer, read_mesh, surfaces, voxels};
use serde_json::{Value, json};
use std::{error::Error, mem::size_of_val, time::Instant};

pub(super) struct Prepared {
    pub(super) vertices: Vec<[f32; 10]>,
    pub(super) indices: Vec<u32>,
    pub(super) uv: Option<Vec<[f32; 3]>>,
}
impl Layer {
    pub(super) fn prepare(&self) -> Result<Prepared, Box<dyn Error>> {
        self.decode()
            .map_err(|e| format!("capa {}: {e}", self.file).into())
    }
    fn decode(&self) -> Result<Prepared, Box<dyn Error>> {
        let high = self.material == surfaces::PBR;
        let authored = self.material == surfaces::AUTHORED;
        if voxels::is_volume(self) {
            let mesh = voxels::load(&self.path, high)?;
            return Ok(Prepared {
                vertices: mesh.vertices,
                indices: mesh.indices,
                uv: mesh.uv,
            });
        }
        let mesh = read_mesh(&self.path, false)?;
        if self
            .ambient
            .as_ref()
            .is_some_and(|clip| !clip.matches(mesh.indices.len()))
        {
            return Err("ambient clip does not match mesh index count".into());
        }
        if self
            .ambient
            .as_ref()
            .is_some_and(|clip| !clip.validate_temporal(&mesh))
        {
            return Err("ambient temporal contract not proved".into());
        }
        if high {
            surfaces::validate_uv(&mesh)?;
        }
        if authored {
            surfaces::validate_authored(&mesh)?;
        }
        let vertices = mesh
            .vertices
            .into_iter()
            .map(|[x, y, z, nx, ny, nz, r, g, b]| {
                [x, y, z, nx, ny, nz, f32::from(self.material), r, g, b]
            })
            .collect();
        Ok(Prepared {
            vertices,
            indices: mesh.indices,
            uv: if high || authored {
                mesh.material_uv
            } else {
                None
            },
        })
    }
}

impl Coast {
    pub(crate) fn inspect(&mut self) -> Result<Value, Box<dyn Error>> {
        let mut layers = Vec::new();
        let mut total = 0_u64;
        for layer in &self.layers {
            let start = Instant::now();
            let mesh = layer.prepare()?;
            let bytes = size_of_val(mesh.vertices.as_slice())
                + size_of_val(mesh.indices.as_slice())
                + mesh.uv.as_deref().map_or(0, size_of_val);
            total += bytes as u64;
            layers.push(json!({"file":layer.file,"material":layer.material,"vertices":mesh.vertices.len(),
                "triangles":mesh.indices.len()/3,"geometry_bytes":bytes,"prepare_us":start.elapsed().as_micros()}));
        }
        let atlas = self.props.as_ref().map_or(0, |p| {
            p.color_atlas.as_ref().map_or(0, Vec::len)
                + p.surface_atlas.as_ref().map_or(0, Vec::len)
        });
        let infected_models = self
            .outbreak
            .as_ref()
            .map(|m| m.inspect_models())
            .transpose()?;
        let front = self.outbreak.as_mut().and_then(|m| m.inspect_front());
        let life = self
            .world_life
            .as_ref()
            .map(|recipe| -> Result<Value, Box<dyn Error>> {
                let mut world = recipe.build()?;
                world.start_offline()?;
                let eye = [
                    self.actor_position[0],
                    self.actor_position[1] + 1.7,
                    self.actor_position[2],
                ];
                let start = Instant::now();
                for _ in 0..240 {
                    world.advance(1.0 / 60.0, |p| Some(self.ground(p)));
                    world.offline_frame(eye, [1., 0., 0.]);
                }
                let elapsed = start.elapsed().as_micros();
                if let Some(path) = std::env::var_os("PLUSD_WORLD_AUDIO_WAV") {
                    world.save_offline(std::path::Path::new(&path))?;
                }
                let skin = world.validate_model()?;
                Ok(json!({"elapsed_us":elapsed,"fixture_4s":world.report(),"skin_pose":skin}))
            })
            .transpose()?;
        Ok(
            json!({"world_life":life,"layers":layers,"layer_geometry_bytes":total,"atlas_bytes":atlas,
              "lights":self.local_lights.len(),"light_pool":self.adaptive_lights.as_ref().map_or(self.local_lights.len(), |a|a.count()),"adaptive_lights":self.adaptive_lights.is_some(),"light_spatial":self.adaptive_lights.as_ref().and_then(|a|a.spatial_report()),"probes":self.irradiance_probes.len(),"front":front,"infected_models":infected_models,"ambient_layers":self.layers.iter().filter(|l| l.ambient.is_some()).count(),"ambient_triangles_per_sample":self.layers.iter().filter_map(|l| l.ambient.as_ref()).map(|c| u64::from(c.indices_per_frame/3)).sum::<u64>()}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn rejects_corrupt_distant_layer_and_recovers_without_upload() {
        let path = std::env::current_exe()
            .unwrap()
            .with_extension("layer-test.ashmesh");
        let layer = Layer {
            file: "far.ashmesh".into(),
            material: 9,
            path: path.clone(),
            bounds: [110., 110., 140., 140.],
            resident: false,
            irradiance_from_mesh: false,
            ambient: None,
            cine_ray_group: false,
        };
        let mut bytes = b"ASH1".to_vec();
        for n in [3_u32, 3] {
            bytes.extend(n.to_le_bytes());
        }
        for x in [0., 1., 2.] {
            for n in [x, 0., 0., 0., 1., 0., 1., 0., 0_f32] {
                bytes.extend(n.to_le_bytes());
            }
        }
        for n in [0_u32, 1, 2] {
            bytes.extend(n.to_le_bytes());
        }
        for (offset, bad, label) in [
            (12, f32::NAN.to_le_bytes(), "no finito"),
            (bytes.len() - 4, 3_u32.to_le_bytes(), "índice"),
        ] {
            let mut broken = bytes.clone();
            broken[offset..offset + 4].copy_from_slice(&bad);
            fs::write(&path, broken).unwrap();
            let err = layer.prepare().err().unwrap().to_string();
            assert!(err.contains("far.ashmesh") && err.contains(label), "{err}");
        }
        fs::write(&path, bytes).unwrap();
        let m = layer.prepare().unwrap();
        assert_eq!(m.indices, [0, 1, 2]);
        assert_eq!(m.vertices[2], [2., 0., 0., 0., 1., 0., 9., 1., 0., 0.]);
        assert!(!layer.resident);
        fs::remove_file(path).unwrap();
    }
}
