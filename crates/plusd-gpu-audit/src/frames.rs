//! Individual completed-query records, distinct from historical batch means.
use super::{PASSES, POST, fields, number};
use std::collections::BTreeMap;
const LIMIT: usize = 4096;
#[derive(Debug, Clone, PartialEq)]
pub struct FrameRank {
    pub stage: &'static str,
    pub mean_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
    pub share_percent: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct FrameReport {
    pub count: usize,
    pub complete_post: usize,
    pub deadline_ms: f64,
    pub mean_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
    pub over_budget: usize,
    pub ranked: Vec<FrameRank>,
    pub post: Vec<FrameRank>,
    pub worst_seq: usize,
}
fn integer(d: &BTreeMap<&str, &str>, k: &str) -> Result<u64, String> {
    d.get(k)
        .ok_or_else(|| format!("missing {k}"))?
        .parse::<u64>()
        .map_err(|_| format!("invalid {k}"))
}
fn quantiles(v: &mut [f64]) -> (f64, f64, f64, f64) {
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    v.sort_by(f64::total_cmp);
    let p = |i: usize| v[(v.len() * i).div_ceil(100) - 1];
    (mean, p(95), p(99), p(100))
}
fn rank(names: &[&'static str], rows: &[Vec<f64>]) -> Vec<FrameRank> {
    if rows.is_empty() {
        return Vec::new();
    }
    let total = rows.iter().flatten().sum::<f64>() / rows.len() as f64;
    let mut out: Vec<_> = names
        .iter()
        .enumerate()
        .map(|(i, &stage)| {
            let mut x: Vec<_> = rows.iter().map(|r| r[i]).collect();
            let (mean, p95, p99, max) = quantiles(&mut x);
            FrameRank {
                stage,
                mean_ms: mean,
                p95_ms: p95,
                p99_ms: p99,
                max_ms: max,
                share_percent: if total > 0. { mean / total * 100. } else { 0. },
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
pub fn has_frames(log: &str) -> bool {
    log.lines()
        .any(|l| l.trim_start().starts_with("PlusD gpu_frame_"))
}
/// A single complete stream with contiguous sample IDs; reject resizing,
/// invalid timestamps, truncated output and concatenated executions.
pub fn frame_audit(log: &str, hz: u32) -> Result<FrameReport, String> {
    if !(30..=240).contains(&hz) {
        return Err("refresh rate must be 30..240 Hz".into());
    }
    let mut stream = None;
    let mut expected = 0;
    let mut ended = false;
    let mut rows: Vec<Vec<f64>> = Vec::new();
    let mut posts = Vec::new();
    let mut totals = Vec::new();
    let mut post_seen = false;
    for line in log.lines().map(str::trim) {
        let Some(rest) = line.strip_prefix("PlusD gpu_frame_") else {
            continue;
        };
        let (tag, values) = rest.split_once(' ').ok_or("malformed GPU frame record")?;
        let d = fields(values)?;
        let id = integer(&d, "stream")?;
        match tag {
            "v1_begin" => {
                if stream.is_some() || ended || id == 0 || d.len() != 5 {
                    return Err("duplicate/invalid stream header".into());
                }
                let count = integer(&d, "count")?;
                if count == 0
                    || count > LIMIT as u64
                    || integer(&d, "observed")? != count
                    || integer(&d, "invalid")? != 0
                    || integer(&d, "discontinuity")? != 0
                {
                    return Err("incomplete, invalid, or reconfigured GPU frame stream".into());
                }
                stream = Some(id);
                expected = count as usize;
            }
            "v1" => {
                if ended
                    || stream != Some(id)
                    || rows.len() >= expected
                    || d.len() != 11
                    || integer(&d, "seq")? != rows.len() as u64 + 1
                {
                    return Err("orphan, duplicate or missing frame sample".into());
                }
                let r = PASSES
                    .iter()
                    .map(|p| number(&d, p))
                    .collect::<Result<Vec<_>, _>>()?;
                let total = number(&d, "total")?;
                if total <= 0. || (r.iter().sum::<f64>() - total).abs() > 0.00001 {
                    return Err("invalid frame total".into());
                }
                rows.push(r);
                totals.push(total);
                post_seen = false;
            }
            "post_v1" => {
                if ended
                    || stream != Some(id)
                    || rows.is_empty()
                    || post_seen
                    || d.len() != 9
                    || integer(&d, "seq")? != rows.len() as u64
                {
                    return Err("orphan or duplicate post sample".into());
                }
                let r = POST
                    .iter()
                    .map(|p| number(&d, p))
                    .collect::<Result<Vec<_>, _>>()?;
                if (r.iter().sum::<f64>() - rows.last().unwrap()[6]).abs() > 0.00001 {
                    return Err("invalid post total".into());
                }
                posts.push(r);
                post_seen = true;
            }
            "v1_end" => {
                if ended
                    || stream != Some(id)
                    || d.len() != 2
                    || integer(&d, "count")? != expected as u64
                    || rows.len() != expected
                {
                    return Err("incomplete or invalid end marker".into());
                }
                ended = true;
            }
            _ => return Err("unknown GPU frame record version".into()),
        }
    }
    if !ended || rows.is_empty() {
        return Err("missing complete GPU frame stream".into());
    }
    let deadline = 1000. / f64::from(hz);
    let over_budget = totals.iter().filter(|v| **v > deadline).count();
    let worst_seq = totals
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| a.total_cmp(b))
        .unwrap()
        .0
        + 1;
    let (mean, p95, p99, max) = quantiles(&mut totals);
    Ok(FrameReport {
        count: rows.len(),
        complete_post: posts.len(),
        deadline_ms: deadline,
        mean_ms: mean,
        p95_ms: p95,
        p99_ms: p99,
        max_ms: max,
        over_budget,
        ranked: rank(&PASSES, &rows),
        post: rank(&POST, &posts),
        worst_seq,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn run(rows: &[u32]) -> String {
        let mut text = format!(
            "PlusD gpu_frame_v1_begin stream=1 count={} observed={} invalid=0 discontinuity=0\n",
            rows.len(),
            rows.len()
        );
        for (i, t) in rows.iter().enumerate() {
            text += &format!(
                "PlusD gpu_frame_v1 stream=1 seq={} total={t} prepare=0 sun=1 spot=0 planar=0 scene_geometry=2 path_filter=0 compose={} history=0\n",
                i + 1,
                t - 3
            );
        }
        text += &format!("PlusD gpu_frame_v1_end stream=1 count={}\n", rows.len());
        text
    }
    #[test]
    fn per_frame_peaks_and_budget() {
        let mut v = vec![6; 100];
        v[98] = 20;
        v[99] = 30;
        let a = frame_audit(&run(&v), 75).unwrap();
        assert_eq!(
            (
                a.count,
                a.p95_ms,
                a.p99_ms,
                a.max_ms,
                a.over_budget,
                a.worst_seq
            ),
            (100, 6., 20., 30., 2, 100)
        );
        assert_eq!(a.ranked[0].stage, "compose");
    }
    #[test]
    fn invalid_streams() {
        let s = run(&[6, 8]);
        for bad in [
            s.replace("seq=2", "seq=1"),
            s.replace("observed=2", "observed=3"),
            s.replace("invalid=0", "invalid=1"),
            s.replace("discontinuity=0", "discontinuity=1"),
            s.replace("total=6", "total=7"),
            s.replace("v1_end", "v1_bad"),
            s.clone() + &s,
        ] {
            assert!(frame_audit(&bad, 75).is_err());
        }
        assert!(frame_audit("PlusD passes_ms something", 75).is_err());
        assert!(frame_audit(&s, 0).is_err());
    }
    #[test]
    fn post_is_not_added_and_missing_is_explicit() {
        let mut s = run(&[6, 8]);
        let end = "PlusD gpu_frame_v1_end";
        s=s.replace(end,&format!("PlusD gpu_frame_post_v1 stream=1 seq=2 radiance=0 bloom=1 glass_smoke=0 classifier=0 base=4 overlays=0 upscale=0\n{end}"));
        let a = frame_audit(&s, 75).unwrap();
        assert_eq!(a.mean_ms, 7.);
        assert_eq!(a.complete_post, 1);
        assert_eq!(a.post[0].stage, "base");
        assert!(frame_audit(&s.replace("base=4", "base=5"), 75).is_err());
    }
}
