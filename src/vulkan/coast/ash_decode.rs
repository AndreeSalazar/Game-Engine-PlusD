//! ASH payload IO and validation. CPU kernels consume initialized bounded blocks.
use plusd_cpu_kernels::ash::{self, Backend, Layout};
use std::{error::Error, io::Read, time::Instant};
const BLOCK: usize = 64 * 1024;
pub(super) struct Payload {
    pub vertices: Vec<[f32; 9]>,
    pub uv: Option<Vec<[f32; 3]>>,
    pub indices: Vec<u32>,
}
fn original(
    reader: &mut impl Read,
    nv: usize,
    ni: usize,
    ash2: bool,
) -> Result<Payload, Box<dyn Error>> {
    let stride = if ash2 { 48 } else { 36 };
    let mut vertices = Vec::with_capacity(nv);
    let mut uv = ash2.then(|| Vec::with_capacity(nv));
    for _ in 0..nv {
        let mut bytes = [0u8; 48];
        reader.read_exact(&mut bytes[..stride])?;
        let value = |i: usize| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let vertex: [f32; 9] = std::array::from_fn(&value);
        if vertex.iter().any(|v| !v.is_finite()) {
            return Err("ASH: vértice no finito".into());
        }
        vertices.push(vertex);
        if let Some(uv) = &mut uv {
            let coords = [value(9), value(10), value(11)];
            if coords.iter().any(|v| !v.is_finite()) {
                return Err("ASH: UV no finita".into());
            }
            uv.push(coords);
        }
    }
    let mut indices = Vec::with_capacity(ni);
    for _ in 0..ni {
        let mut bytes = [0; 4];
        reader.read_exact(&mut bytes)?;
        let i = u32::from_le_bytes(bytes);
        if i as usize >= nv {
            return Err("ASH: índice fuera de malla".into());
        }
        indices.push(i);
    }
    Ok(Payload {
        vertices,
        uv,
        indices,
    })
}
fn blocks(
    reader: &mut impl Read,
    nv: usize,
    ni: usize,
    ash2: bool,
    backend: Backend,
) -> Result<(Payload, Backend), Box<dyn Error>> {
    let layout = if ash2 { Layout::Ash2 } else { Layout::Ash1 };
    let stride = layout.stride();
    let mut vertices = vec![[0.; 9]; nv];
    let mut uv = ash2.then(|| vec![[0.; 3]; nv]);
    let mut block = vec![0u8; BLOCK];
    let rows = BLOCK / stride;
    let mut actual = Backend::Rust;
    for start in (0..nv).step_by(rows) {
        let end = (start + rows).min(nv);
        let n = (end - start) * stride;
        reader.read_exact(&mut block[..n])?;
        actual = ash::decode(
            layout,
            &block[..n],
            &mut vertices[start..end],
            uv.as_deref_mut().map(|u| &mut u[start..end]),
            backend,
        )
        .map_err(|e| match e {
            ash::DecodeError::Length => "ASH: longitud de bloque inválida",
            ash::DecodeError::NonFinite => "ASH: vértice o UV no finito",
        })?;
    }
    let mut indices = Vec::with_capacity(ni);
    let rows = BLOCK / 4;
    for start in (0..ni).step_by(rows) {
        let end = (start + rows).min(ni);
        let n = (end - start) * 4;
        reader.read_exact(&mut block[..n])?;
        for b in block[..n].as_chunks::<4>().0 {
            let i = u32::from_le_bytes(*b);
            if i as usize >= nv {
                return Err("ASH: índice fuera de malla".into());
            }
            indices.push(i);
        }
    }
    Ok((
        Payload {
            vertices,
            uv,
            indices,
        },
        actual,
    ))
}
fn digest(p: &Payload) -> u64 {
    let mut h = 14695981039346656037u64;
    let mut word = |w: u32| {
        for b in w.to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(1099511628211);
        }
    };
    for v in p.vertices.iter().flatten() {
        word(v.to_bits());
    }
    if let Some(u) = &p.uv {
        for v in u.iter().flatten() {
            word(v.to_bits());
        }
    }
    for &i in &p.indices {
        word(i);
    }
    h
}
pub(super) fn read(
    reader: &mut impl Read,
    nv: usize,
    ni: usize,
    ash2: bool,
) -> Result<Payload, Box<dyn Error>> {
    let mode = std::env::var("PLUSD_ASH_DECODE").unwrap_or_default();
    let timed = std::env::var_os("PLUSD_ASH_DECODE_AUDIT").is_some();
    let start = timed.then(Instant::now);
    let (p, actual) = match mode.as_str() {
        "block-rust" => {
            let (p, a) = blocks(reader, nv, ni, ash2, Backend::Rust)?;
            (
                p,
                match a {
                    Backend::Rust => "Rust",
                    Backend::Nasm => "Nasm",
                },
            )
        }
        "block-nasm" => {
            let (p, a) = blocks(reader, nv, ni, ash2, Backend::Nasm)?;
            (
                p,
                match a {
                    Backend::Rust => "Rust",
                    Backend::Nasm => "Nasm",
                },
            )
        }
        _ => (original(reader, nv, ni, ash2)?, "Legacy"),
    };
    if let Some(t) = start {
        eprintln!(
            "C07_ASH_DECODE mode={actual} vertices={nv} indices={ni} ash2={ash2} elapsed_ns={}",
            t.elapsed().as_nanos()
        );
    }
    if std::env::var_os("PLUSD_ASH_DECODE_HASH").is_some() {
        eprintln!(
            "C07_ASH_HASH vertices={nv} indices={ni} ash2={ash2} hash={:016x}",
            digest(&p)
        );
    }
    Ok(p)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn block_boundary_and_corruption() {
        let nv = 2000;
        let ni = 6000;
        let mut bytes = vec![];
        for i in 0..nv {
            let v = [i as f32, -0., 2., 3., 4., 5., 6., 7., 8., 0.1, -0., 1.];
            for n in v {
                bytes.extend(n.to_le_bytes());
            }
        }
        for i in 0..ni {
            bytes.extend(((i % nv) as u32).to_le_bytes());
        }
        let a = original(&mut bytes.as_slice(), nv, ni, true).unwrap();
        for b in [Backend::Rust, Backend::Nasm] {
            let (p, _) = blocks(&mut bytes.as_slice(), nv, ni, true, b).unwrap();
            assert_eq!(digest(&a), digest(&p));
        }
        assert!(blocks(&mut &bytes[..bytes.len() - 1], nv, ni, true, Backend::Rust).is_err());
        let last = bytes.len() - 4;
        bytes[last..].copy_from_slice(&(nv as u32).to_le_bytes());
        assert!(blocks(&mut bytes.as_slice(), nv, ni, true, Backend::Nasm).is_err());
    }
}
