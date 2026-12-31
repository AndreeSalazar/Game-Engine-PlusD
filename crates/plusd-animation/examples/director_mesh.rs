//! Private authoring cache, not a game renderer. Reuses the ASH block decoder
//! and existing Skin; the viewer consumes positions/normals, never skins again.
use glam::Mat4;
use plusd_animation::{DirectorBank, PhasePolicy, Playback, Skin};
use plusd_cpu_kernels::ash::{self, Backend, Layout};
use std::{
    env, fs,
    io::{BufWriter, Write},
    path::Path,
};
const LIMIT: usize = 32 * 1024 * 1024;
fn word(data: &[u8], at: usize) -> Result<usize, &'static str> {
    Ok(u32::from_le_bytes(
        data.get(at..at + 4)
            .ok_or("truncated input")?
            .try_into()
            .unwrap(),
    ) as usize)
}
fn half(data: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(data[at..at + 2].try_into().unwrap())
}
fn read(path: &Path) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    if fs::metadata(path)?.len() > LIMIT as u64 {
        return Err("editor input exceeds limit".into());
    }
    Ok(fs::read(path)?)
}
fn rgb565(c: [f32; 3]) -> u16 {
    ((c[0].clamp(0., 1.) * 31.).round() as u16) << 11
        | ((c[1].clamp(0., 1.) * 63.).round() as u16) << 5
        | (c[2].clamp(0., 1.) * 31.).round() as u16
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = env::args().collect();
    if a.len() != 6 {
        return Err("usage: director_mesh BANK ASHMESH LOCOMOTION CLIP OUTPUT".into());
    }
    let mut bank = DirectorBank::decode(&read(Path::new(&a[1]))?)?;
    let mesh = read(Path::new(&a[2]))?;
    let weights = read(Path::new(&a[3]))?;
    let clip = bank.clip_index(&a[4]).ok_or("unknown clip")?;
    let layout = match mesh.get(..4) {
        Some(b"ASH1") => Layout::Ash1,
        Some(b"ASH2") => Layout::Ash2,
        _ => return Err("invalid ASH signature".into()),
    };
    let nv = word(&mesh, 4)?;
    let ni = word(&mesh, 8)?;
    if nv == 0 || nv > 100_000 || ni == 0 || ni > 300_000 || !ni.is_multiple_of(3) {
        return Err("editor mesh dimensions".into());
    }
    let end = 12 + nv * layout.stride();
    if mesh.len() != end + ni * 4
        || word(&weights, 4)? != nv
        || word(&weights, 2 * 4)? != bank.director.pose().len()
        || weights.len() < 36 + 20 * nv
    {
        return Err("mesh/skin identity not compatible".into());
    }
    let mut vertices = vec![[0.; 9]; nv];
    let mut uv = (layout == Layout::Ash2).then(|| vec![[0.; 3]; nv]);
    ash::decode(
        layout,
        &mesh[12..end],
        &mut vertices,
        uv.as_deref_mut(),
        Backend::Rust,
    )
    .map_err(|_| "invalid ASH data")?;
    let indices: Vec<_> = mesh[end..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|x| u32::from_le_bytes(*x))
        .collect();
    if indices.iter().any(|&x| x as usize >= nv) {
        return Err("index outside mesh".into());
    }
    let mut influences = Vec::with_capacity(nv);
    for i in 0..nv {
        let row = &weights[36 + i * 20..36 + (i + 1) * 20];
        let ids = std::array::from_fn(|j| half(row, j * 2));
        let raw: [u16; 4] = std::array::from_fn(|j| half(row, 8 + j * 2));
        if raw.iter().map(|&v| u32::from(v)).sum::<u32>() != 65535 {
            return Err("invalid normalized skin".into());
        }
        influences.push((ids, raw.map(|v| f32::from(v) / 65535.)));
    }
    let rest: Vec<[f32; 6]> = vertices
        .iter()
        .map(|v| v[..6].try_into().unwrap())
        .collect();
    let bind = bank.director.bind_pose()?;
    let inverse: Vec<_> = bind
        .iter()
        .map(|m| {
            Mat4::from(glam::Affine3A::from_mat4(Mat4::from_cols_array_2d(m)).inverse())
                .to_cols_array_2d()
        })
        .collect();
    let mut skin = Skin::new(rest, influences, (0..bind.len()).collect(), inverse)?;
    let duration = bank.director.clip_duration(clip).ok_or("duration")?;
    let frames = (duration * bank.fps as f32).round() as usize + 1;
    let bytes_total = 28 + nv * 2 + ni * 4 + frames * nv * 24;
    if bytes_total > 256 * 1024 * 1024 {
        return Err("preview cache exceeds 256 MiB clip budget".into());
    }
    let mut out = BufWriter::new(
        fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&a[5])?,
    );
    out.write_all(b"PLSMPV01")?;
    for v in [nv as u32, ni as u32, frames as u32, bank.fps] {
        out.write_all(&v.to_le_bytes())?;
    }
    out.write_all(&duration.to_le_bytes())?;
    for v in &vertices {
        out.write_all(&rgb565([v[6], v[7], v[8]]).to_le_bytes())?;
    }
    for v in indices {
        out.write_all(&v.to_le_bytes())?;
    }
    bank.director
        .play_base(clip, Playback::Once, 1., 0., PhasePolicy::Restart)?;
    let mut peak = 0f32;
    for f in 0..frames {
        let phase = (f as f32 / (frames - 1) as f32 + 0.000001).min(1.);
        bank.director.seek_base_phase(phase)?;
        let result = skin.deform(bank.director.pose())?;
        for v in result {
            peak = peak.max(v[..3].iter().fold(0f32, |m, v| m.max(v.abs())));
            for &x in v {
                out.write_all(&x.to_le_bytes())?;
            }
        }
    }
    out.flush()?;
    println!(
        "mesh {}: {} vertices {} triangles {} poses {} bytes; peak model coordinate {:.4}",
        a[4],
        nv,
        ni / 3,
        frames,
        bytes_total,
        peak
    );
    Ok(())
}
