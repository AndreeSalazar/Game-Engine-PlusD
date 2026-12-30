//! Optional static authored CINE ray group; loaded only with explicit content marks.
use super::{Coast, surfaces};
use plusd_vulkan::Present;
use plusd_window::Window;
use std::error::Error;
impl Coast {
    pub(super) fn validate_cine_group(&self) -> Result<(), Box<dyn Error>> {
        let group: Vec<_> = self.layers.iter().filter(|l| l.cine_ray_group).collect();
        if self.cine_samples.is_none() || group.is_empty() {
            return Ok(());
        }
        if !(2..=8).contains(&group.len())
            || group.len() != self.layers.len()
            || group
                .iter()
                .filter(|l| l.material == surfaces::AUTHORED)
                .count()
                != 1
            || group.iter().any(|l| {
                l.bounds != group[0].bounds
                    || l.ambient.is_some()
                    || !matches!(l.material, surfaces::AUTHORED | surfaces::EMISSIVE)
            })
        {
            return Err(
                "grupo CINE debe contener PBR autorado y emisores estáticos con mismos límites"
                    .into(),
            );
        }
        Ok(())
    }
    pub(super) fn refresh_cine_group(
        &mut self,
        present: &mut Present<Window>,
    ) -> Result<(), Box<dyn Error>> {
        let Some(samples) = self.cine_samples else {
            return Ok(());
        };
        let group: Vec<_> = self
            .layers
            .iter()
            .enumerate()
            .filter(|(_, l)| l.cine_ray_group)
            .collect();
        if group.is_empty() {
            return Ok(());
        }
        if group.iter().any(|(_, l)| !l.resident) {
            self.cine_installed = false;
            return Ok(());
        }
        if self.cine_installed {
            return Ok(());
        }
        let id = group
            .iter()
            .find(|(_, l)| l.material == surfaces::AUTHORED)
            .ok_or("receptor CINE ausente")?
            .0;
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut pbr = Vec::new();
        for (_, layer) in group {
            let mesh = layer.prepare()?;
            let offset = u32::try_from(vertices.len())?;
            indices.extend(
                mesh.indices
                    .iter()
                    .map(|i| i.checked_add(offset).ok_or("indice CINE desbordado"))
                    .collect::<Result<Vec<_>, _>>()?,
            );
            pbr.extend(
                mesh.uv
                    .unwrap_or_else(|| vec![[0.; 3]; mesh.vertices.len()]),
            );
            vertices.extend(mesh.vertices);
        }
        // One attempt for this residency epoch. An allocation or pack failure
        // keeps the original raster lighting and is never retried every frame.
        self.cine_installed = true;
        if let Err(error) = present.light_authored_group(id, &vertices, &indices, &pbr, samples) {
            eprintln!("PlusD CINE fallback: {error}");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cine_group_must_share_residency_and_include_all_static_layers() {
        let json = serde_json::json!({
            "origin":[0,0],"step":[64,64],"shape":[2,2],"heights":[-4,-4,-4,-4],
            "water":[220,220,221,221,-10],
            "layers":[
                {"file":"wall.ashmesh","material":438,"bounds":[-16,-16,16,16],"cine_ray_group":true},
                {"file":"lamp.ashmesh","material":436,"bounds":[-16,-16,16,16],"cine_ray_group":true}
            ]
        });
        let mut c: Coast = serde_json::from_value(json).unwrap();
        c.cine_samples = Some(8);
        assert!(c.validate_cine_group().is_ok());
        c.layers[1].bounds[0] = -20.;
        assert!(c.validate_cine_group().is_err());
        c.layers[1].bounds[0] = -16.;
        c.layers[1].cine_ray_group = false;
        assert!(c.validate_cine_group().is_err());
        c.cine_samples = None;
        assert!(c.validate_cine_group().is_ok());
    }
}
