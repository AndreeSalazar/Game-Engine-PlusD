//! Explicit QA for 16 author chains. Camera moves and turns in a wet field.
use plusd_vulkan::{Present, TerrainView};
use std::{
    error::Error,
    path::{Path, PathBuf},
};
pub(crate) fn frame_limit(limit: u32) -> u32 {
    if std::env::var("PLUSD_SOAK").as_deref() == Ok("1")
        && (480..=864_000).contains(&limit)
        && limit.is_multiple_of(480)
    {
        limit
    } else {
        480
    }
}
pub(crate) fn prepare<W>(
    p: &Present<W>,
    frame: u32,
    v: &mut TerrainView,
    out: &Path,
) -> Result<Option<PathBuf>, Box<dyn Error>> {
    let soak = std::env::var("PLUSD_SOAK").as_deref() == Ok("1");
    let frame_local = if soak { frame % 480 } else { frame };
    let phase = frame_local / 160;
    let t = (frame % 160) as f32;
    let (z, sign) = match phase {
        0 => (0., 1.),
        1 => (-65. * (t / 90.).min(1.), 1.),
        2 => (-65. * (1. - (t / 90.).min(1.)), -1.),
        _ => return Err("field QA frame".into()),
    };
    v.basis = [[0., 2., z], [sign, 0., 0.], [0., 1., 0.], [0., 0., -sign]];
    v.focal = 1.;
    v.near = 0.03;
    v.far = 2500.;
    let mut counts = [0usize; 16];
    for (id, n) in counts.iter_mut().enumerate() {
        *n = p
            .world_layer_indices(id)
            .ok_or("LVC Field missing representation")?;
        if *n == 0 || !n.is_multiple_of(3) {
            return Err("LVC Field invalid indices".into());
        }
    }
    if frame % 160 == 159 {
        eprintln!("LVC_FIELD_QA frame={frame} indices={counts:?}");
        if soak {
            Ok(None)
        } else {
            Ok(Some(out.join(format!("field-{frame:03}.png"))))
        }
    } else {
        Ok(None)
    }
}
