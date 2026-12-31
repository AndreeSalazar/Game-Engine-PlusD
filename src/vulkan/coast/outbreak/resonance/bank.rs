use super::Vertex;
use std::{error::Error, io::Read, path::Path};
pub(super) struct Part {
    pub v: Vec<Vertex>,
    pub i: Vec<u32>,
}
pub(super) fn read(dir: &Path, file: &str, limit: u64) -> Result<Vec<u8>, Box<dyn Error>> {
    let path = super::super::models::rooted(dir, file, true)?;
    let mut data = Vec::new();
    std::fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > limit {
        return Err("resonance asset too large".into());
    }
    Ok(data)
}
fn word(b: &mut &[u8]) -> Result<u32, &'static str> {
    let (bytes, rest) = b.split_first_chunk::<4>().ok_or("truncated pulse")?;
    *b = rest;
    Ok(u32::from_le_bytes(*bytes))
}
pub(super) fn decode(bytes: &[u8]) -> Result<Vec<Part>, &'static str> {
    let v2 = bytes.starts_with(b"PLSPUL02");
    let mut b = bytes
        .strip_prefix(if v2 { b"PLSPUL02" } else { b"PLSPUL01" })
        .ok_or("invalid pulse format")?;
    let (max_v, max_i) = if v2 { (32000, 160000) } else { (20000, 110000) };
    let mut parts = Vec::new();
    let (mut nv, mut ni) = (0, 0);
    for _ in 0..7 {
        let n = word(&mut b)? as usize;
        let count = word(&mut b)? as usize;
        if !(3..=max_v).contains(&n) || !(3..=max_i).contains(&count) || !count.is_multiple_of(3) {
            return Err("invalid pulse size");
        }
        nv += n;
        ni += count;
        if nv > max_v || ni > max_i {
            return Err("pulse budget exceeded");
        }
        let mut v = Vec::with_capacity(n);
        for _ in 0..n {
            let mut p = [0.; 10];
            for k in &mut p {
                *k = f32::from_bits(word(&mut b)?);
            }
            let len = p[3..6].iter().map(|x| x * x).sum::<f32>();
            if !p[..6].iter().all(|x| (-1.1..=1.1).contains(x))
                || !(0.98..=1.02).contains(&len)
                || !p[6..].iter().all(|x| (0.0..=1.0).contains(x))
                || (v2 && !matches!(p[9], 0.0 | 0.25 | 1.0))
            {
                return Err("invalid pulse vertex");
            }
            v.push(p);
        }
        let mut i = Vec::with_capacity(count);
        for _ in 0..count {
            let index = word(&mut b)?;
            if index as usize >= n {
                return Err("invalid pulse index");
            }
            i.push(index);
        }
        parts.push(Part { v, i });
    }
    if !b.is_empty() {
        return Err("trailing pulse data");
    }
    Ok(parts)
}
