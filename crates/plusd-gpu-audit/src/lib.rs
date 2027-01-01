//! Offline audit of GPU timestamp batches. No Vulkan queries, no frame changes.
use std::collections::BTreeMap;
pub mod frames;

pub const PASSES: [&str; 8] = [
    "prepare",
    "sun",
    "spot",
    "planar",
    "scene_geometry",
    "path_filter",
    "compose",
    "history",
];
const POST: [&str; 7] = [
    "radiance",
    "bloom",
    "glass_smoke",
    "classifier",
    "base",
    "overlays",
    "upscale",
];
const LEGACY_POST: [&str; 5] = ["radiance", "bloom", "glass_smoke", "base", "overlays"];
const MAX_BATCHES: usize = 100_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Rank {
    pub stage: &'static str,
    pub mean_ms: f64,
    pub p95_batch_mean_ms: f64,
    pub max_batch_mean_ms: f64,
    pub share_percent: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Audit {
    pub batches: usize,
    pub measured_frames: usize,
    pub deadline_ms: f64,
    pub total_mean_ms: f64,
    pub total_p95_batch_mean_ms: f64,
    pub batches_over_budget: usize,
    pub ranked: Vec<Rank>,
    pub post: Vec<Rank>,
    pub complete_post_batches: usize,
    pub incomplete_post_batches: usize,
}

fn fields(line: &str) -> Result<BTreeMap<&str, &str>, String> {
    let mut data = BTreeMap::new();
    for token in line.split_whitespace() {
        let (k, v) = token.split_once('=').ok_or("invalid field")?;
        if k.is_empty() || v.is_empty() || data.insert(k, v).is_some() {
            return Err("duplicate/empty field".into());
        }
    }
    Ok(data)
}
fn number(data: &BTreeMap<&str, &str>, name: &str) -> Result<f64, String> {
    let v = data
        .get(name)
        .ok_or_else(|| format!("missing {name}"))?
        .parse::<f64>()
        .map_err(|_| format!("invalid {name}"))?;
    if !v.is_finite() || !(0.0..=100_000.0).contains(&v) {
        return Err(format!("out of range {name}"));
    }
    Ok(v)
}
fn stats(v: &mut [f64]) -> (f64, f64, f64) {
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    v.sort_by(f64::total_cmp);
    (mean, v[(v.len() * 95).div_ceil(100) - 1], v[v.len() - 1])
}
fn ranking(names: &[&'static str], rows: &[Vec<f64>], total: f64) -> Vec<Rank> {
    let mut out: Vec<_> = names
        .iter()
        .enumerate()
        .map(|(i, &stage)| {
            let mut samples: Vec<_> = rows.iter().map(|r| r[i]).collect();
            let (mean, p95, max) = stats(&mut samples);
            Rank {
                stage,
                mean_ms: mean,
                p95_batch_mean_ms: p95,
                max_batch_mean_ms: max,
                share_percent: if total > 0.0 {
                    mean / total * 100.0
                } else {
                    0.0
                },
            }
        })
        .collect();
    out.sort_by(|a, b| {
        b.mean_ms
            .total_cmp(&a.mean_ms)
            .then_with(|| a.stage.cmp(b.stage))
    });
    out
}

/// One log = one run. Each row is an average of 60 completed GPU queries,
/// not a per-frame observation. Post timings are children of compose only.
/// Reject ambiguous or damaged data instead of inventing measurements.
pub fn audit(log: &str, hz: u32) -> Result<Audit, String> {
    if !(30..=240).contains(&hz) {
        return Err("refresh rate must be 30..240 Hz".into());
    }
    let deadline = 1000.0 / f64::from(hz);
    let mut rows: Vec<Vec<f64>> = Vec::new();
    let mut posts: Vec<Vec<f64>> = Vec::new();
    let mut post_names: Option<&[&'static str]> = None;
    let mut current_post = false;
    let mut partial = 0;
    for (lineno, line) in log.lines().enumerate() {
        let result = (|| -> Result<(), String> {
            if let Some(rest) = line.trim().strip_prefix("PlusD passes_ms ") {
                if rows.len() >= MAX_BATCHES {
                    return Err("too many batches".into());
                }
                let d = fields(rest)?;
                if d.len() != 9 {
                    return Err("unsupported top-level schema".into());
                }
                let r = PASSES
                    .iter()
                    .map(|n| number(&d, n))
                    .collect::<Result<Vec<_>, _>>()?;
                if (r[4] + r[5] - number(&d, "scene")?).abs() > 0.0002 {
                    return Err("scene aggregate disagrees with children".into());
                }
                rows.push(r);
                current_post = false;
            } else if let Some(rest) = line.trim().strip_prefix("PlusD post_slices_ms ") {
                if rows.is_empty() || current_post {
                    return Err("orphan/duplicate post batch".into());
                }
                current_post = true;
                let d = fields(rest)?;
                let valid = d
                    .get("valid")
                    .ok_or("missing post coverage")?
                    .strip_suffix("/60")
                    .ok_or("invalid post coverage")?
                    .parse::<u32>()
                    .map_err(|_| "invalid post coverage")?;
                if valid > 60 {
                    return Err("invalid post coverage".into());
                }
                if valid < 60 {
                    partial += 1;
                    return Ok(());
                }
                let names: &[&str] = match d.len() {
                    8 => &POST,
                    6 => &LEGACY_POST,
                    _ => return Err("unsupported post schema".into()),
                };
                if post_names.is_some_and(|p| p != names) {
                    return Err("mixed post schemas".into());
                }
                post_names = Some(names);
                let r = names
                    .iter()
                    .map(|n| number(&d, n))
                    .collect::<Result<Vec<_>, _>>()?;
                let parent = rows.last().unwrap()[6];
                if (r.iter().sum::<f64>() - parent).abs() > 0.001 {
                    return Err("post children disagree with compose".into());
                }
                posts.push(r);
            }
            Ok(())
        })();
        result.map_err(|e| format!("line {}: {e}", lineno + 1))?;
    }
    if rows.is_empty() {
        return Err("no GPU timestamp batches".into());
    }
    let mut total: Vec<f64> = rows.iter().map(|r| r.iter().sum()).collect();
    if total.contains(&0.0) {
        return Err("zero total timestamp batch".into());
    }
    let over = total.iter().filter(|v| **v > deadline).count();
    let (mean, p95, _) = stats(&mut total);
    let post_total = if posts.is_empty() {
        0.0
    } else {
        posts.iter().flatten().sum::<f64>() / posts.len() as f64
    };
    Ok(Audit {
        batches: rows.len(),
        measured_frames: rows.len() * 60,
        deadline_ms: deadline,
        total_mean_ms: mean,
        total_p95_batch_mean_ms: p95,
        batches_over_budget: over,
        ranked: ranking(&PASSES, &rows, mean),
        post: post_names.map_or_else(Vec::new, |n| ranking(n, &posts, post_total)),
        complete_post_batches: posts.len(),
        incomplete_post_batches: partial,
    })
}

/// Navigation seeds, not attribution of measured costs to source lines.
/// Relative paths are fixed repository-owned owners; SUPER GRAFO resolves them.
pub fn owners(stage: &str) -> &'static [&'static str] {
    match stage {
        "prepare" => &["GPU/VULKAN/plusd-vulkan/src/present/record.rs"],
        "sun" => &[
            "GPU/VULKAN/plusd-vulkan/src/present/shadow.rs",
            "GPU/VULKAN/plusd-vulkan/src/present/shadow_cache.rs",
        ],
        "spot" => &["GPU/VULKAN/plusd-vulkan/src/present/local_shadow.rs"],
        "planar" => &["GPU/VULKAN/plusd-vulkan/src/present/passes.rs"],
        "scene_geometry" => &[
            "GPU/VULKAN/plusd-vulkan/src/present/passes.rs",
            "GPU/VULKAN/plusd-vulkan/shaders/scene/terrain.frag",
        ],
        "path_filter" => &[
            "GPU/VULKAN/plusd-vulkan/src/present/path_frame.rs",
            "GPU/VULKAN/plusd-vulkan/shaders/scene/cine-path-filter.comp",
        ],
        "compose" | "base" => &[
            "GPU/VULKAN/plusd-vulkan/src/present/passes.rs",
            "GPU/VULKAN/plusd-vulkan/shaders/scene/compose.frag",
        ],
        "history" => &["GPU/VULKAN/plusd-vulkan/src/present/frame_history.rs"],
        "radiance" => &["GPU/VULKAN/plusd-vulkan/src/present/radiance_temporal.rs"],
        "bloom" => &["GPU/VULKAN/plusd-vulkan/src/present/post_bloom.rs"],
        "glass_smoke" => &[
            "GPU/VULKAN/plusd-vulkan/src/present/glass.rs",
            "GPU/VULKAN/plusd-vulkan/src/present/smoke_pane.rs",
        ],
        "classifier" => &["GPU/VULKAN/plusd-vulkan/src/present/pixel_rate.rs"],
        "overlays" => &["GPU/VULKAN/plusd-vulkan/src/present/passes.rs"],
        "upscale" => &["GPU/VULKAN/plusd-vulkan/src/present/spatial_scale.rs"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: &str = "PlusD passes_ms prepare=0.1 sun=1 spot=0.4 planar=0.5 scene=4 compose=6 history=0.5 scene_geometry=3 path_filter=1";
    const P: &str = "PlusD post_slices_ms valid=60/60 radiance=0.1 bloom=0.3 glass_smoke=1 classifier=0.2 base=4 overlays=0.2 upscale=0.2";
    #[test]
    fn rank_and_no_double_count() {
        let a = audit(&format!("{A}\n{P}\n{A}\n{P}"), 75).unwrap();
        assert_eq!(a.measured_frames, 120);
        assert_eq!(a.total_mean_ms, 12.5);
        assert_eq!(a.ranked[0].stage, "compose");
        assert_eq!(a.post[0].stage, "base");
        assert_eq!(a.complete_post_batches, 2);
        assert_eq!(a.batches_over_budget, 0);
        assert!((a.ranked.iter().map(|r| r.share_percent).sum::<f64>() - 100.).abs() < 1e-9);
    }
    #[test]
    fn budget_and_partial() {
        let a = audit(&format!("{A}\nPlusD post_slices_ms valid=59/60"), 120).unwrap();
        assert_eq!(a.batches_over_budget, 1);
        assert_eq!(a.incomplete_post_batches, 1);
        assert!(a.post.is_empty());
    }
    #[test]
    fn legacy_post() {
        let a=audit(&format!("{A}\nPlusD post_slices_ms valid=60/60 radiance=0 bloom=1 glass_smoke=0 base=4 overlays=1"),60).unwrap();
        assert_eq!(a.post.len(), 5);
    }
    #[test]
    fn bad_aggregates() {
        assert!(audit(&A.replace("scene=4", "scene=5"), 75).is_err());
        assert!(audit(&format!("{A}\n{}", P.replace("base=4", "base=5")), 75).is_err());
    }
    #[test]
    fn invalid_measurements() {
        for v in ["NaN", "inf", "-1", "100001"] {
            assert!(audit(&A.replace("compose=6", &format!("compose={v}")), 75).is_err());
        }
        assert!(audit(&format!("{A} compose=9"), 75).is_err());
        assert!(audit("nothing", 75).is_err());
        assert!(audit(A, 0).is_err());
    }
    #[test]
    fn orphan_and_duplicate_rejected() {
        assert!(audit(P, 75).is_err());
        assert!(audit(&format!("{A}\n{P}\n{P}"), 75).is_err());
    }
    #[test]
    fn batch_quantile_not_frame_quantile() {
        let a = audit(
            &format!("{A}\n{}", A.replace("compose=6", "compose=20")),
            75,
        )
        .unwrap();
        assert_eq!(a.total_mean_ms, 19.5);
        assert_eq!(a.total_p95_batch_mean_ms, 26.5);
        assert_eq!(a.batches_over_budget, 1);
    }
    #[test]
    fn navigation_contract() {
        for s in PASSES.into_iter().chain(POST) {
            assert!(!owners(s).is_empty());
            for path in owners(s) {
                assert!(
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("../..")
                        .join(path)
                        .is_file(),
                    "missing navigation seed {path}"
                );
            }
        }
        assert!(owners("unknown").is_empty());
    }
}
