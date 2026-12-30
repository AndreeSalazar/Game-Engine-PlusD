//! Persisted project graphics profiles plus explicit, validated startup overrides.
use serde::{Deserialize, Serialize};
use std::{error::Error, ffi::OsString};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Preset {
    Performance,
    Balanced,
    High,
    Ultra,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SurfaceQuality {
    Standard,
    #[default]
    High,
}

/// World transport is independent of surface quality and resolution.
/// Selective uses the existing static software BVH; it is not path tracing.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum WorldLighting {
    Classic,
    #[default]
    Raster,
    Selective,
}

impl WorldLighting {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "classic" => Ok(Self::Classic),
            "raster" => Ok(Self::Raster),
            // Preserve the original laboratory environment spelling.
            "software" | "selective" => Ok(Self::Selective),
            _ => Err(format!("world-lighting invalido: {value}").into()),
        }
    }

    fn override_with(
        self,
        value: Result<String, std::env::VarError>,
    ) -> Result<Self, Box<dyn Error>> {
        match value {
            Ok(value) => Self::parse(&value),
            Err(std::env::VarError::NotPresent) => Ok(self),
            Err(error) => Err(error.into()),
        }
    }

    pub(crate) fn diagnostics(self) -> Result<Self, Box<dyn Error>> {
        self.override_with(std::env::var("PLUSD_LIGHTING"))
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Settings {
    preset: Option<Preset>,
    window_size: Option<[u32; 2]>,
    max_fps: Option<u16>,
    surface_quality: Option<SurfaceQuality>,
    planar_reflections: Option<bool>,
    world_lighting: Option<WorldLighting>,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub(crate) struct Effective {
    pub(crate) preset: Option<Preset>,
    pub(crate) window_size: [u32; 2],
    pub(crate) max_fps: u16,
    pub(crate) surface_quality: SurfaceQuality,
    pub(crate) planar_reflections: bool,
    pub(crate) world_lighting: WorldLighting,
}

impl Preset {
    fn settings(self) -> Effective {
        let (window_size, surface_quality, planar_reflections) = match self {
            Self::Performance => ([1280, 720], SurfaceQuality::Standard, false),
            Self::Balanced => ([1600, 900], SurfaceQuality::Standard, true),
            Self::High => ([1920, 1080], SurfaceQuality::High, true),
            Self::Ultra => ([2560, 1440], SurfaceQuality::High, true),
        };
        Effective {
            preset: Some(self),
            window_size,
            max_fps: 60,
            surface_quality,
            planar_reflections,
            world_lighting: WorldLighting::Raster,
        }
    }
}

pub(super) fn valid_size([w, h]: [u32; 2]) -> bool {
    (320..=7680).contains(&w) && (240..=4320).contains(&h)
}
pub(crate) fn valid_fps(fps: u16) -> bool {
    fps == 0 || (15..=240).contains(&fps)
}

impl Settings {
    fn validate(self) -> Result<(), Box<dyn Error>> {
        if self.window_size.is_some_and(|v| !valid_size(v)) {
            return Err("graphics.window_size fuera de 320x240 a 7680x4320".into());
        }
        if self.max_fps.is_some_and(|v| !valid_fps(v)) {
            return Err("graphics.max_fps debe ser 0 o 15..=240".into());
        }
        Ok(())
    }

    pub(crate) fn resolve(
        self,
        startup: Self,
        legacy: Effective,
    ) -> Result<Effective, Box<dyn Error>> {
        self.validate()?;
        startup.validate()?;
        // Choosing a preset at startup replaces the manifest default preset, not
        // the user's explicit custom fields. Explicit CLI fields are strongest.
        let mut result = startup
            .preset
            .or(self.preset)
            .map_or(legacy, Preset::settings);
        for values in [self, startup] {
            if let Some(v) = values.window_size {
                result.window_size = v;
            }
            if let Some(v) = values.max_fps {
                result.max_fps = v;
            }
            if let Some(v) = values.surface_quality {
                result.surface_quality = v;
            }
            if let Some(v) = values.planar_reflections {
                result.planar_reflections = v;
            }
            if let Some(v) = values.world_lighting {
                result.world_lighting = v;
            }
        }
        Ok(result)
    }

    pub(crate) fn parse(args: impl Iterator<Item = OsString>) -> Result<Self, Box<dyn Error>> {
        let mut result = Self::default();
        let mut args = args;
        while let Some(flag) = args.next() {
            let flag = flag.to_str().ok_or("opcion grafica invalida")?;
            let value = args
                .next()
                .ok_or_else(|| format!("falta valor para {flag}"))?;
            let value = value.to_str().ok_or("valor grafico invalido")?;
            match flag {
                "--preset" if result.preset.is_none() => {
                    result.preset = Some(match value {
                        "performance" => Preset::Performance,
                        "balanced" => Preset::Balanced,
                        "high" => Preset::High,
                        "ultra" => Preset::Ultra,
                        _ => return Err("preset: performance, balanced, high o ultra".into()),
                    })
                }
                "--resolution" if result.window_size.is_none() => {
                    let (w, h) = value
                        .split_once('x')
                        .ok_or("resolution: ancho x alto (ej. 1920x1080)")?;
                    result.window_size = Some([w.parse()?, h.parse()?]);
                }
                "--max-fps" if result.max_fps.is_none() => result.max_fps = Some(value.parse()?),
                "--surface-quality" if result.surface_quality.is_none() => {
                    result.surface_quality = Some(match value {
                        "standard" => SurfaceQuality::Standard,
                        "high" => SurfaceQuality::High,
                        _ => return Err("surface-quality: standard o high".into()),
                    })
                }
                "--planar-reflections" if result.planar_reflections.is_none() => {
                    result.planar_reflections = Some(value.parse()?)
                }
                "--world-lighting" if result.world_lighting.is_none() => {
                    result.world_lighting = Some(WorldLighting::parse(value)?)
                }
                _ => return Err(format!("opcion grafica desconocida o repetida: {flag}").into()),
            }
        }
        result.validate()?;
        Ok(result)
    }
}
impl Effective {
    pub(crate) fn diagnostics(mut self) -> Result<Self, Box<dyn Error>> {
        if let Some(size) = std::env::var_os("PLUSD_BORDERLESS") {
            let overrides = Settings::parse([OsString::from("--resolution"), size].into_iter())?;
            self.window_size = overrides
                .window_size
                .ok_or("PLUSD_BORDERLESS requiere ANCHOxALTO")?;
        }
        match std::env::var("PLUSD_MAX_FPS") {
            Ok(value) => self.max_fps = value.parse()?,
            Err(std::env::VarError::NotPresent) => {}
            Err(error) => return Err(error.into()),
        }
        if !valid_fps(self.max_fps) {
            return Err("PLUSD_MAX_FPS debe ser 0 o 15..=240".into());
        }
        if std::env::var_os("PLUSD_VK_SIN_REFLEJO_PLANAR").is_some() {
            self.planar_reflections = false;
        }
        self.world_lighting = self.world_lighting.diagnostics()?;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn legacy() -> Effective {
        Effective {
            preset: None,
            window_size: [1024, 768],
            max_fps: 0,
            surface_quality: SurfaceQuality::High,
            planar_reflections: true,
            world_lighting: WorldLighting::Raster,
        }
    }
    fn parse(s: &str) -> Result<Settings, Box<dyn Error>> {
        Settings::parse(s.split_whitespace().map(OsString::from))
    }
    #[test]
    fn legacy_and_preset_values_are_distinct() {
        let settings = Settings::default();
        assert_eq!(settings.resolve(settings, legacy()).unwrap(), legacy());
        for (name, dims, quality, planar) in [
            ("performance", [1280, 720], SurfaceQuality::Standard, false),
            ("balanced", [1600, 900], SurfaceQuality::Standard, true),
            ("high", [1920, 1080], SurfaceQuality::High, true),
            ("ultra", [2560, 1440], SurfaceQuality::High, true),
        ] {
            let s = settings
                .resolve(parse(&format!("--preset {name}")).unwrap(), legacy())
                .unwrap();
            assert_eq!(
                (
                    s.window_size,
                    s.surface_quality,
                    s.planar_reflections,
                    s.max_fps
                ),
                (dims, quality, planar, 60)
            );
        }
    }
    #[test]
    fn explicit_values_override_preset_and_legacy() {
        let persisted: Settings = serde_json::from_str(
            r#"{"preset":"performance","max_fps":75,"window_size":[1920,1080]}"#,
        )
        .unwrap();
        let s = persisted
            .resolve(
                parse("--preset ultra --max-fps 120 --planar-reflections false").unwrap(),
                legacy(),
            )
            .unwrap();
        assert_eq!(
            (
                s.preset,
                s.window_size,
                s.max_fps,
                s.surface_quality,
                s.planar_reflections
            ),
            (
                Some(Preset::Ultra),
                [1920, 1080],
                120,
                SurfaceQuality::High,
                false
            )
        );
    }
    #[test]
    fn lighting_transport_selection_is_independent_and_explicit() {
        let persisted: Settings =
            serde_json::from_str(r#"{"preset":"balanced","world_lighting":"selective"}"#).unwrap();
        let s = persisted
            .resolve(parse("--preset performance").unwrap(), legacy())
            .unwrap();
        assert_eq!(s.world_lighting, WorldLighting::Selective);
        assert_eq!(s.surface_quality, SurfaceQuality::Standard);
        let s = persisted
            .resolve(parse("--world-lighting raster").unwrap(), legacy())
            .unwrap();
        assert_eq!(s.world_lighting, WorldLighting::Raster);
        assert_eq!(
            WorldLighting::Raster
                .override_with(Ok("software".into()))
                .unwrap(),
            WorldLighting::Selective
        );
        assert_eq!(
            WorldLighting::Selective
                .override_with(Ok("classic".into()))
                .unwrap(),
            WorldLighting::Classic
        );
        assert_eq!(
            WorldLighting::Raster
                .override_with(Err(std::env::VarError::NotPresent))
                .unwrap(),
            WorldLighting::Raster
        );
        assert!(
            WorldLighting::Raster
                .override_with(Ok("invalid".into()))
                .is_err()
        );
        assert!(serde_json::from_str::<Settings>(r#"{"world_lighting":"path_tracing"}"#).is_err());
    }

    #[test]
    fn unknown_duplicate_or_out_of_range_are_rejected() {
        for cmd in [
            "--preset max",
            "--resolution 31x240",
            "--max-fps 14",
            "--max-fps 241",
            "--planar-reflections yes",
            "--max-fps",
            "--max-fps 30 --max-fps 60",
            "--fake true",
            "--world-lighting path_tracing",
            "--world-lighting raster --world-lighting selective",
        ] {
            assert!(parse(cmd).is_err(), "{cmd}");
        }
        assert!(
            serde_json::from_str::<Settings>(r#"{"preset":"balanced","ray_tracing":true}"#)
                .is_err()
        );
        let invalid: Settings = serde_json::from_str(r#"{"max_fps":300}"#).unwrap();
        assert!(invalid.resolve(Settings::default(), legacy()).is_err());
    }
}
