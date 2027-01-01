//! Startup contract for an ash sector. All file paths resolve relative to the manifest root.
#[path = "asset_plan.rs"]
pub(super) mod asset_plan;
#[path = "graphics.rs"]
pub(crate) mod graphics;
#[path = "../project/paths.rs"]
mod paths;
use crate::coast::Coast;
use graphics::{Effective, Settings, SurfaceQuality, WorldLighting};
use serde::Deserialize;
use std::{
    error::Error,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Project {
    format_version: u32,
    pub name: String,
    start_scene: PathBuf,
    pub window_size: [u32; 2],
    #[serde(default)]
    pub max_fps: u16,
    pub controller: Option<Controller>,
    combat: Option<Combat>,
    #[serde(default)]
    surface_quality: SurfaceQuality,
    #[serde(default)]
    graphics: Settings,
    #[serde(skip)]
    effective: Option<Effective>,
    #[serde(default)]
    pub(crate) night_vision: bool,
    #[serde(skip)]
    pub(crate) night_vision_initial: bool,
    #[serde(skip)]
    pub(crate) night_vision_toggle_frame: Option<u32>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Controller {
    pub walk_speed: f32,
    pub turn_speed: f32,
    pub height: f32,
    pub shoulder: f32,
    pub distance: f32,
    pub pitch: f32,
    pub vertical_fov_deg: f32,
    pub focus_camera: Option<FocusCamera>,
}

/// Optional presentation-only close shoulder camera. Navigation stays unchanged.
#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FocusCamera {
    pub distance: f32,
    pub shoulder: f32,
    pub vertical_fov_deg: f32,
}
impl FocusCamera {
    fn valid(self) -> bool {
        (0.6..=5.0).contains(&self.distance)
            && (-1.0..=1.0).contains(&self.shoulder)
            && (35.0..=100.0).contains(&self.vertical_fov_deg)
    }
}

impl Default for Controller {
    fn default() -> Self {
        Self {
            walk_speed: 1.8,
            turn_speed: 1.6,
            height: 1.67,
            shoulder: 0.63,
            distance: 2.8,
            pitch: 0.08,
            vertical_fov_deg: 60.0,
            focus_camera: None,
        }
    }
}

impl Controller {
    pub fn walking() -> Self {
        Self {
            height: 1.15,
            shoulder: 0.0,
            distance: 4.0,
            pitch: 0.3,
            ..Self::default()
        }
    }
    fn valid(self) -> bool {
        (0.2..=6.0).contains(&self.walk_speed)
            && (0.1..=6.0).contains(&self.turn_speed)
            && (0.4..=3.0).contains(&self.height)
            && (-1.0..=1.0).contains(&self.shoulder)
            && (0.6..=5.0).contains(&self.distance)
            && (-1.0..=1.0).contains(&self.pitch)
            && (35.0..=100.0).contains(&self.vertical_fov_deg)
            && self.focus_camera.is_none_or(FocusCamera::valid)
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Combat {
    pub max_health: u8,
    pub magazine: u8,
    pub reload_seconds: f32,
    pub shot_interval: f32,
    pub damage: u8,
    pub heavy_damage: u8,
    pub wave_delay: f32,
    pub pickup_radius: f32,
    pub exit_radius: f32,
}

impl Default for Combat {
    fn default() -> Self {
        Self {
            max_health: 100,
            magazine: 30,
            reload_seconds: 1.45,
            shot_interval: 0.11,
            damage: 14,
            heavy_damage: 32,
            wave_delay: 2.0,
            pickup_radius: 1.35,
            exit_radius: 2.0,
        }
    }
}

impl Combat {
    fn valid(self) -> bool {
        self.max_health > 0
            && (1..=120).contains(&self.magazine)
            && self.damage > 0
            && self.heavy_damage > 0
            && (0.1..=10.0).contains(&self.reload_seconds)
            && (0.07..=3.0).contains(&self.shot_interval)
            && (0.0..=30.0).contains(&self.wave_delay)
            && (0.25..=5.0).contains(&self.pickup_radius)
            && (0.25..=5.0).contains(&self.exit_radius)
    }
}

impl Project {
    fn validate(&self) -> Result<(), Box<dyn Error>> {
        if self.format_version != 1
            || self.name.trim().is_empty()
            || self.name.len() > 96
            || self.name.chars().any(char::is_control)
        {
            return Err(
                "Project.json requiere format_version 1 y name de 1 a 96 bytes sin controles"
                    .into(),
            );
        }
        let [w, h] = self.window_size;
        if !(320..=7680).contains(&w) || !(240..=4320).contains(&h) {
            return Err("Project.json: window_size fuera de 320x240 a 7680x4320".into());
        }
        if self.max_fps != 0 && !(15..=240).contains(&self.max_fps) {
            return Err("Project.json: max_fps debe ser 0 o 15..=240".into());
        }
        if self.controller.is_some_and(|c| !c.valid()) {
            return Err("Project.json: valor de controller fuera de rango".into());
        }
        if self.combat.is_some_and(|c| !c.valid()) {
            return Err("Project.json: valor de combat fuera de rango".into());
        }
        Ok(())
    }

    pub fn open(directory: &Path, startup: Settings) -> Result<(Self, Coast), Box<dyn Error>> {
        Self::load(directory, true, startup)
    }

    pub(crate) fn graphics(&self) -> Effective {
        self.effective
            .expect("project graphics resolved before load")
    }

    pub(super) fn inspect(
        directory: &Path,
        startup: Settings,
    ) -> Result<serde_json::Value, Box<dyn Error>> {
        let start = std::time::Instant::now();
        let (project, mut scene) = Self::load(directory, false, startup)?;
        let load_us = start.elapsed().as_micros();
        let report = scene.inspect()?;
        Ok(serde_json::json!({
            "schema":"plusd.host.v1","project":project.name,"sector":project.start_scene,
            "profile":if cfg!(debug_assertions){"debug"}else{"release"},
            "high":matches!(project.surface_quality,SurfaceQuality::High),
            "load_us":load_us,"scene":report,"gpu_measured":false,"max_fps":project.max_fps,"graphics":project.graphics(),"world_lighting_eligible_layers":scene.world_lighting_eligible_layers(),"night_vision":{"available":project.night_vision,"active":project.night_vision_initial,"toggle_frame":project.night_vision_toggle_frame}
        }))
    }

    fn load(
        directory: &Path,
        runtime: bool,
        startup: Settings,
    ) -> Result<(Self, Coast), Box<dyn Error>> {
        let root = directory.canonicalize()?;
        let file = root.join("ProjectSettings/Project.json").canonicalize()?;
        if !file.starts_with(root.join("ProjectSettings")) || !file.is_file() {
            return Err("Project.json debe estar dentro de ProjectSettings".into());
        }
        let mut project: Self = paths::read_json(&file)?;
        project.validate()?;
        let effective = project
            .graphics
            .resolve(
                startup,
                Effective {
                    preset: None,
                    window_size: project.window_size,
                    max_fps: project.max_fps,
                    surface_quality: project.surface_quality,
                    planar_reflections: true,
                    world_lighting: WorldLighting::Raster,
                },
            )?
            .diagnostics()?;
        project.window_size = effective.window_size;
        project.max_fps = effective.max_fps;
        project.surface_quality = effective.surface_quality;
        project.effective = Some(effective);
        project.night_vision_initial = crate::night_vision::initial(
            project.night_vision,
            std::env::var("PLUSD_NIGHT_VISION"),
        )?;
        project.night_vision_toggle_frame = crate::night_vision::toggle_frame(
            project.night_vision,
            std::env::var("PLUSD_NIGHT_VISION_TOGGLE_FRAME"),
        )?;
        let path = paths::asset_path(&root, &project.start_scene)?;
        let mut scene = Coast::load_with_surfaces(
            &path,
            matches!(project.surface_quality, SurfaceQuality::High),
            effective.world_lighting,
        )
        .map_err(|e| format!("{}: {e}", path.display()))?;
        if project.controller.is_some() && !scene.world_walk {
            return Err("controller requiere una escena con world_walk".into());
        }
        if let Some(mission) = &mut scene.outbreak {
            if runtime {
                mission.bind_front(&root);
            }
            mission.configure(&project.name, project.combat.unwrap_or_default());
        } else if project.combat.is_some() {
            return Err("combat requiere una escena con outbreak".into());
        }
        eprintln!(
            "PlusD · proyecto {} · {}x{} · {}",
            project.name,
            project.window_size[0],
            project.window_size[1],
            project.start_scene.display()
        );
        eprintln!("PlusD: graphics={}", serde_json::to_string(&effective)?);
        if project.night_vision {
            eprintln!(
                "PlusD: Neuronal Web | vision nocturna inicial={} [M]",
                project.night_vision_initial
            );
        }
        Ok((project, scene))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn project_rejects_bad_settings_before_opening_scene() {
        let base = serde_json::json!({"format_version":1,"name":"A","window_size":[1280,720],"start_scene":"Assets/a.json"});
        for (field, value) in [
            ("format_version", serde_json::json!(2)),
            ("window_size", serde_json::json!([0, 720])),
            ("max_fps", serde_json::json!(241)),
            ("max_fps", serde_json::json!(14)),
            ("name", serde_json::json!("\n")),
            ("combat", serde_json::json!({"magazine":0})),
            ("controller", serde_json::json!({"distance":-1})),
            ("controller", serde_json::json!({"vertical_fov_deg":180})),
        ] {
            let mut bad = base.clone();
            bad[field] = value;
            assert!(
                serde_json::from_value::<Project>(bad)
                    .unwrap()
                    .validate()
                    .is_err()
            );
        }
        let mut typo = base;
        typo["combat"] = serde_json::json!({"magzine":5});
        assert!(serde_json::from_value::<Project>(typo).is_err());
    }

    #[test]
    fn resolves_only_real_asset_files_within_project() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("projects/Zona Cero")
            .canonicalize()
            .unwrap();
        let (project, scene) = Project::open(&root, Settings::default()).unwrap();
        assert_eq!(project.name, "Zona Cero");
        assert!(scene.outbreak.is_some());
        for path in [
            PathBuf::from("Assets/../ProjectSettings/Project.json"),
            root.join("Assets/Muelle.scene.json"),
            PathBuf::from("Assets"),
            PathBuf::from("Assets/missing.json"),
        ] {
            assert!(paths::asset_path(&root, &path).is_err());
        }
    }
}
