//! LVC host exam: real ASH payload metadata, simulated readiness/fences.
//! Does not draw or upload. Author supplies error bounds relative to high tier.
use plusd_loading::{
    assets::Kind,
    payload::{Format, inspect},
};
use plusd_lvc::{Admission, Chain, Controller, Policy, Tier, Variant, View};
use std::{fs::File, path::Path};
fn cost(path: &Path, key: u64, error_m: f64) -> Result<Variant, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let c = inspect(Kind::Geometry, "lod.ash", len, &mut f).map_err(|e| format!("{e:?}"))?;
    if !matches!(c.format, Format::Ash1 | Format::Ash2) {
        return Err("not an ASH mesh".into());
    }
    Ok(Variant {
        key,
        error_m,
        bytes: c.gpu_payload_bytes.ok_or("unknown GPU cost")?,
    })
}
fn run(chain: Chain, policy: Policy, fast: bool) -> Result<(), String> {
    let mut c = Controller::new(chain, Tier::Low, policy);
    let cap = chain
        .variant(Tier::Medium)
        .bytes
        .checked_add(chain.variant(Tier::High).bytes)
        .ok_or("overflow")?;
    let mut pending = None;
    let mut count = 0;
    let mut fades = 0;
    let mut peak = 0;
    let mut previous = Tier::Low;
    let mut retired_at = None;
    let view = |depth| View {
        near_depth_m: depth,
        height_px: 1080,
        vertical_fov_rad: std::f64::consts::FRAC_PI_2,
    };
    for frame in 0..1200 {
        let depth = if fast {
            [1000., 100., 2., 1000.][frame / 100 % 4]
        } else {
            let knots = [1000., 100., 2., 1000., 1000.];
            let segment = frame / 300;
            let t = (frame % 300) as f64 / 300.;
            knots[segment] * (1. - t) + knots[segment + 1] * t
        };
        let target = policy
            .desired(chain, c.active(), view(depth), None)
            .map_err(|e| format!("{e:?}"))?;
        if let Some((ticket, deadline)) = pending
            && frame >= deadline
        {
            c.ready(ticket, target).map_err(|e| format!("{e:?}"))?;
            pending = None;
        }
        if let Some(ticket) = c.retirement() {
            if retired_at.is_none() {
                retired_at = Some(frame + 5);
            }
            if retired_at.is_some_and(|t| frame >= t) {
                c.retired(ticket).map_err(|e| format!("{e:?}"))?;
                retired_at = None;
            }
        }
        if let Admission::Request(t) = c.request(target, cap).map_err(|e| format!("{e:?}"))? {
            pending = Some((t, frame + if fast { 20 } else { 12 }));
            count += 1;
        }
        c.advance(1. / 60.).map_err(|e| format!("{e:?}"))?;
        let d = c.draw();
        if d.next.is_some() {
            fades += 1;
        }
        if c.active() != previous {
            println!(
                "mode={} frame={frame} active={:?}",
                if fast { "fast" } else { "slow" },
                c.active()
            );
            previous = c.active();
        }
        let bytes = c.reserved_bytes().map_err(|e| format!("{e:?}"))?;
        peak = peak.max(bytes);
        if bytes > cap || !d.mix.is_finite() || !(0.0..=1.0).contains(&d.mix) {
            return Err("continuity/budget invariant failed".into());
        }
    }
    if count == 0 || fades == 0 {
        return Err("exam did not exercise a transition".into());
    }
    println!(
        "mode={} frames=1200 requests={count} fade_frames={fades} peak_payload={peak} cap={cap} final={:?}",
        if fast { "fast" } else { "slow" },
        c.active()
    );
    Ok(())
}
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args_os().skip(1).collect();
    if a.len() != 5 {
        return Err("usage: LOW.ash MED.ash HIGH.ash LOW_error_m MED_error_m".into());
    }
    let parse = |i: usize| {
        a[i].to_str()
            .and_then(|v| v.parse::<f64>().ok())
            .ok_or("invalid error bound".to_string())
    };
    let paths = [Path::new(&a[0]), Path::new(&a[1]), Path::new(&a[2])];
    let canonical = paths.map(|p| p.canonicalize().map_err(|e| e.to_string()));
    let [x, y, z] = canonical;
    let (x, y, z) = (x?, y?, z?);
    if x == y || y == z || x == z {
        return Err("duplicate asset".into());
    }
    let chain = Chain::new([
        cost(&x, 1, parse(3)?)?,
        cost(&y, 2, parse(4)?)?,
        cost(&z, 3, 0.)?,
    ])
    .map_err(|e| format!("{e:?}"))?;
    for t in Tier::ALL {
        println!("tier={t:?} variant={:?}", chain.variant(t));
    }
    let policy = Policy::new(2., 1., 0.2).map_err(|e| format!("{e:?}"))?;
    run(chain, policy, false)?;
    run(chain, policy, true)
}
