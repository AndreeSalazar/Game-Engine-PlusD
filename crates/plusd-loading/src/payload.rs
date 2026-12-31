//! Bounded metadata contracts. Payload estimates are not process RAM or driver allocations.
#![forbid(unsafe_code)]
use crate::assets::Kind;
use std::io::{Read, Seek, SeekFrom};
const MIB: u64 = 1024 * 1024;
const SOURCE_LIMIT: u64 = 32 * MIB;
pub const PCM_BLOCK_FRAMES: usize = 4096;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Metadata,
    Ash1,
    Ash2,
    Atlas2048Mip6,
    Png,
    Pcm16,
    Vzr1,
    ActorWords,
    DirectorBank,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    MetadataOnly,
    KnownPayload,
    LowerBound,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectError {
    Unsupported,
    Invalid,
    Limit,
    Overflow,
    Io,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PcmInfo {
    pub data_offset: u64,
    pub frames: u64,
    pub rate: u32,
    pub channels: u16,
    pub source_bytes: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cost {
    pub format: Format,
    pub scope: Scope,
    pub source_bytes: u64,
    pub cpu_payload_bytes: u64,
    pub gpu_payload_bytes: Option<u64>,
    // Existing Loader geometry estimate or a candidate source + decoded audio
    // reservation. Not a process peak guarantee; allocation overhead is excluded.
    pub candidate_cpu_reservation: Option<u64>,
    pub pcm: Option<PcmInfo>,
}
fn add(a: u64, b: u64) -> Result<u64, InspectError> {
    a.checked_add(b).ok_or(InspectError::Overflow)
}
fn mul(a: u64, b: u64) -> Result<u64, InspectError> {
    a.checked_mul(b).ok_or(InspectError::Overflow)
}
fn le32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn le16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes(b[o..o + 2].try_into().unwrap())
}
fn be32(b: &[u8], o: usize) -> u32 {
    u32::from_be_bytes(b[o..o + 4].try_into().unwrap())
}
fn at<const N: usize>(
    r: &mut (impl Read + Seek),
    offset: u64,
    len: u64,
) -> Result<[u8; N], InspectError> {
    if add(offset, N as u64)? > len {
        return Err(InspectError::Invalid);
    }
    let mut b = [0; N];
    r.seek(SeekFrom::Start(offset))
        .and_then(|_| r.read_exact(&mut b))
        .map_err(|_| InspectError::Io)?;
    Ok(b)
}
fn make(
    format: Format,
    scope: Scope,
    len: u64,
    cpu: u64,
    gpu: Option<u64>,
    reservation: Option<u64>,
) -> Cost {
    Cost {
        format,
        scope,
        source_bytes: len,
        cpu_payload_bytes: cpu,
        gpu_payload_bytes: gpu,
        candidate_cpu_reservation: reservation,
        pcm: None,
    }
}
fn ash(r: &mut (impl Read + Seek), len: u64) -> Result<Cost, InspectError> {
    let b = at::<12>(r, 0, len)?;
    let (format, stride) = match &b[..4] {
        b"ASH1" => (Format::Ash1, 36),
        b"ASH2" => (Format::Ash2, 48),
        _ => return Err(InspectError::Unsupported),
    };
    let (nv, ni) = (u64::from(le32(&b, 4)), u64::from(le32(&b, 8)));
    if !(1..=1_000_000).contains(&nv) || !(1..=3_000_000).contains(&ni) || ni % 3 != 0 {
        return Err(InspectError::Invalid);
    }
    let cpu = add(mul(nv, stride)?, mul(ni, 4)?)?;
    if add(12, cpu)? != len {
        return Err(InspectError::Invalid);
    }
    let gpu = add(mul(nv, 68)?, mul(ni, 4)?)?;
    let reserve = crate::ash_reservation(len).ok_or(InspectError::Overflow)? as u64;
    Ok(make(
        format,
        Scope::KnownPayload,
        len,
        cpu,
        Some(gpu),
        Some(reserve),
    ))
}
fn atlas(len: u64) -> Result<Cost, InspectError> {
    let exact = (0..6).map(|m| (2048u64 >> m).pow(2) * 4).sum::<u64>();
    if len != exact {
        return Err(InspectError::Invalid);
    }
    Ok(make(
        Format::Atlas2048Mip6,
        Scope::KnownPayload,
        len,
        len,
        Some(len),
        None,
    ))
}
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}
fn png(r: &mut (impl Read + Seek), len: u64) -> Result<Cost, InspectError> {
    if len > SOURCE_LIMIT {
        return Err(InspectError::Limit);
    }
    let b = at::<33>(r, 0, len)?;
    if &b[..8] != b"\x89PNG\r\n\x1a\n" {
        return Err(InspectError::Unsupported);
    }
    if be32(&b, 8) != 13 || &b[12..16] != b"IHDR" || len < 45 || crc32(&b[12..29]) != be32(&b, 29) {
        return Err(InspectError::Invalid);
    }
    let (w, h) = (u64::from(be32(&b, 16)), u64::from(be32(&b, 20)));
    let valid_depth = match b[25] {
        0 => matches!(b[24], 1 | 2 | 4 | 8 | 16),
        2 | 4 | 6 => matches!(b[24], 8 | 16),
        3 => matches!(b[24], 1 | 2 | 4 | 8),
        _ => false,
    };
    if !valid_depth || b[26] != 0 || b[27] != 0 || b[28] > 1 {
        return Err(InspectError::Invalid);
    }
    if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) {
        return Err(InspectError::Limit);
    }
    // Exact RGBA8 output bytes; source decompressor workspace/mips not included.
    let cpu = mul(mul(w, h)?, 4)?;
    Ok(make(
        Format::Png,
        Scope::KnownPayload,
        len,
        cpu,
        Some(cpu),
        None,
    ))
}
fn wav(r: &mut (impl Read + Seek), len: u64) -> Result<Cost, InspectError> {
    if len > SOURCE_LIMIT {
        return Err(InspectError::Limit);
    }
    let b = at::<12>(r, 0, len)?;
    if &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err(InspectError::Unsupported);
    }
    if add(u64::from(le32(&b, 4)), 8)? != len {
        return Err(InspectError::Invalid);
    }
    let (mut pos, mut fmt, mut data) = (12, None, None);
    let mut chunks = 0;
    while pos < len {
        chunks += 1;
        if chunks > 4096 {
            return Err(InspectError::Limit);
        }
        let h = at::<8>(r, pos, len)?;
        let n = u64::from(le32(&h, 4));
        let start = add(pos, 8)?;
        let end = add(start, n)?;
        pos = add(end, n % 2)?;
        if pos > len {
            return Err(InspectError::Invalid);
        }
        match &h[..4] {
            b"fmt " => {
                if fmt.is_some() || n < 16 {
                    return Err(InspectError::Invalid);
                }
                fmt = Some(at::<16>(r, start, len)?);
            }
            b"data" => {
                if data.is_some() {
                    return Err(InspectError::Invalid);
                }
                data = Some((start, n));
            }
            _ => {}
        }
    }
    let f = fmt.ok_or(InspectError::Invalid)?;
    let (offset, n) = data.ok_or(InspectError::Invalid)?;
    let channels = le16(&f, 2);
    let rate = le32(&f, 4);
    let stride = u64::from(channels) * 2;
    if le16(&f, 0) != 1
        || le16(&f, 14) != 16
        || !matches!(channels, 1 | 2)
        || rate == 0
        || u64::from(le16(&f, 12)) != stride
        || u64::from(le32(&f, 8)) != u64::from(rate) * stride
        || n == 0
        || n % stride != 0
    {
        return Err(InspectError::Invalid);
    }
    let frames = n / stride;
    let cpu = mul(frames, 8)?;
    let mut c = make(
        Format::Pcm16,
        Scope::KnownPayload,
        len,
        cpu,
        Some(0),
        Some(add(len, cpu)?),
    );
    c.pcm = Some(PcmInfo {
        data_offset: offset,
        frames,
        rate,
        channels,
        source_bytes: len,
    });
    Ok(c)
}
impl PcmInfo {
    /// Reads only whole requested frames; no allocation, decoder or playback.
    /// The owner must separately verify source revision/generation before reuse.
    pub fn read_block(
        &self,
        r: &mut (impl Read + Seek),
        first: u64,
        scratch: &mut [u8],
        out: &mut [[f32; 2]],
    ) -> Result<usize, InspectError> {
        if !matches!(self.channels, 1 | 2) || out.len() > PCM_BLOCK_FRAMES || first > self.frames {
            return Err(InspectError::Invalid);
        }
        let count = (self.frames - first).min(out.len() as u64) as usize;
        if count == 0 {
            return Ok(0);
        }
        let stride = usize::from(self.channels) * 2;
        let n = count * stride;
        if scratch.len() < n {
            return Err(InspectError::Invalid);
        }
        let offset = add(self.data_offset, mul(first, stride as u64)?)?;
        if add(offset, n as u64)? > self.source_bytes {
            return Err(InspectError::Invalid);
        }
        if r.seek(SeekFrom::End(0)).map_err(|_| InspectError::Io)? != self.source_bytes {
            return Err(InspectError::Invalid);
        }
        r.seek(SeekFrom::Start(offset))
            .and_then(|_| r.read_exact(&mut scratch[..n]))
            .map_err(|_| InspectError::Io)?;
        for (dst, frame) in out[..count]
            .iter_mut()
            .zip(scratch[..n].chunks_exact(stride))
        {
            let l = f32::from(i16::from_le_bytes([frame[0], frame[1]])) / 32768.;
            let rr = if stride == 4 {
                f32::from(i16::from_le_bytes([frame[2], frame[3]])) / 32768.
            } else {
                l
            };
            *dst = [l, rr];
        }
        Ok(count)
    }
}
fn vzr(r: &mut (impl Read + Seek), len: u64) -> Result<Cost, InspectError> {
    if len > 4_000_000 {
        return Err(InspectError::Limit);
    }
    let b = at::<16>(r, 0, len)?;
    let (n, j, f) = (
        u64::from(le32(&b, 4)),
        u64::from(le32(&b, 8)),
        u64::from(le32(&b, 12)),
    );
    if !(1..=12000).contains(&n)
        || !(1..=256).contains(&j)
        || !(2..=64).contains(&f)
        || n * f * 4 > 2_000_000
    {
        return Err(InspectError::Invalid);
    }
    if add(add(16, mul(n, 20)?)?, mul(mul(j, f)?, 192)?)? != len {
        return Err(InspectError::Invalid);
    }
    // Expanded per-vertex CPU pose cache. Ragdoll anchors are scene context,
    // unavailable from this header; palette validation still happens in decoder.
    let base = add(
        mul(n, std::mem::size_of::<[(usize, f32); 4]>() as u64)?,
        mul(mul(n, f)?, 96)?,
    )?;
    Ok(make(Format::Vzr1, Scope::LowerBound, len, base, None, None))
}
fn actor(r: &mut (impl Read + Seek), len: u64) -> Result<Cost, InspectError> {
    if !(36..=64_000_000).contains(&len) || !len.is_multiple_of(4) {
        return Err(InspectError::Invalid);
    }
    let b = at::<36>(r, 0, len)?;
    let (base, n, j, f) = (
        le32(&b, 0),
        u64::from(le32(&b, 4)),
        u64::from(le32(&b, 8)),
        u64::from(le32(&b, 12)),
    );
    let duration = f32::from_bits(le32(&b, 16));
    if base != 0
        || !(1..=1_000_000).contains(&n)
        || !(1..=2048).contains(&j)
        || !(2..=4096).contains(&f)
        || u64::from(le32(&b, 32) & 2047) >= j
        || !(0.001..=3600.).contains(&duration)
    {
        return Err(InspectError::Invalid);
    }
    let words = add(add(9, mul(n, 5)?)?, mul(mul(j, f)?, 12)?)?;
    if mul(words, 4)? > len {
        return Err(InspectError::Invalid);
    }
    // Existing host materializes u32 words and Vulkan uploads same payload.
    // Skin weights and optional idle/PAC tail are not validated by a header.
    Ok(make(
        Format::ActorWords,
        Scope::KnownPayload,
        len,
        len,
        Some(len),
        None,
    ))
}
fn director(r: &mut (impl Read + Seek), len: u64) -> Result<Cost, InspectError> {
    if len > 128 * MIB {
        return Err(InspectError::Limit);
    }
    let b = at::<20>(r, 0, len)?;
    let (n, fps, clips) = (u64::from(le32(&b, 8)), le32(&b, 12), le32(&b, 16));
    if !(1..=512).contains(&n) || !(1..=120).contains(&fps) || !(1..=128).contains(&clips) {
        return Err(InspectError::Invalid);
    }
    let mut pos = add(20, mul(n, 44)?)?;
    let mut cpu = 0;
    for _ in 0..clips {
        let h = at::<8>(r, pos, len)?;
        let (name, frames) = (u64::from(le32(&h, 0)), u64::from(le32(&h, 4)));
        if !(1..=256).contains(&name) || !(2..=4096).contains(&frames) {
            return Err(InspectError::Invalid);
        }
        let payload = mul(mul(frames, n)?, 40)?;
        pos = add(add(add(pos, 8)?, name)?, payload)?;
        if pos > len {
            return Err(InspectError::Invalid);
        }
        // TRS keys + per-node cloned track times. Track structs/allocator/rest
        // are excluded, so this is a lower bound, not a reservation.
        cpu = add(cpu, add(payload, mul(mul(n, frames)?, 12)?)?)?;
    }
    if pos != len {
        return Err(InspectError::Invalid);
    }
    Ok(make(
        Format::DirectorBank,
        Scope::LowerBound,
        len,
        cpu,
        None,
        None,
    ))
}
pub fn inspect(
    kind: Kind,
    key: &str,
    len: u64,
    r: &mut (impl Read + Seek),
) -> Result<Cost, InspectError> {
    match kind {
        Kind::Manifest | Kind::Bundle => Ok(make(
            Format::Metadata,
            Scope::MetadataOnly,
            len,
            0,
            Some(0),
            None,
        )),
        Kind::Geometry => ash(r, len),
        Kind::Texture if key.ends_with(".color.rgba") || key.ends_with(".surface.rgba") => {
            atlas(len)
        }
        Kind::Texture => png(r, len),
        Kind::Audio => wav(r, len),
        Kind::Animation => {
            let h = at::<8>(r, 0, len)?;
            if &h[..4] == b"VZR1" {
                vzr(r, len)
            } else if &h == b"PLSDIR01" {
                director(r, len)
            } else if key.ends_with(".locomocion") {
                actor(r, len)
            } else {
                Err(InspectError::Unsupported)
            }
        }
        Kind::Mixed => Err(InspectError::Unsupported),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    fn test(k: Kind, key: &str, b: &[u8]) -> Result<Cost, InspectError> {
        inspect(k, key, b.len() as u64, &mut Cursor::new(b))
    }
    fn mesh(magic: &[u8], n: u32, i: u32, stride: usize) -> Vec<u8> {
        let mut x = magic.to_vec();
        x.extend(n.to_le_bytes());
        x.extend(i.to_le_bytes());
        x.resize(12 + n as usize * stride + i as usize * 4, 0);
        x
    }
    #[test]
    fn mesh_payload_exact() {
        let a = test(Kind::Geometry, "m", &mesh(b"ASH1", 3, 3, 36)).unwrap();
        assert_eq!((a.cpu_payload_bytes, a.gpu_payload_bytes), (120, Some(216)));
        let a = test(Kind::Geometry, "m", &mesh(b"ASH2", 3, 3, 48)).unwrap();
        assert_eq!(a.cpu_payload_bytes, 156);
    }
    #[test]
    fn mesh_bad_dimensions() {
        let mut b = mesh(b"ASH1", 3, 3, 36);
        b[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(test(Kind::Geometry, "m", &b), Err(InspectError::Invalid));
        let mut b = mesh(b"ASH2", 3, 3, 48);
        b.pop();
        assert_eq!(test(Kind::Geometry, "m", &b), Err(InspectError::Invalid));
    }
    fn png_header(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b.extend([8, 6, 0, 0, 0]);
        b.extend(crc32(&b[12..29]).to_be_bytes());
        b.resize(45, 0);
        b
    }
    #[test]
    fn png_payload_not_compressed_size() {
        let x = test(Kind::Texture, "t.png", &png_header(4096, 4096)).unwrap();
        assert_eq!(x.cpu_payload_bytes, 64 * MIB);
        assert_eq!(x.gpu_payload_bytes, Some(64 * MIB));
        assert!(x.candidate_cpu_reservation.is_none());
    }
    #[test]
    fn png_bad_ihdr_crc_rejected() {
        let mut b = png_header(20, 30);
        b[19] ^= 1;
        assert_eq!(test(Kind::Texture, "t.png", &b), Err(InspectError::Invalid));
    }
    #[test]
    fn png_limits() {
        assert_eq!(
            test(Kind::Texture, "t.png", &png_header(4097, 1)),
            Err(InspectError::Limit)
        );
        assert_eq!(
            test(Kind::Texture, "t.png", &png_header(0, 1)),
            Err(InspectError::Limit)
        );
    }
    #[test]
    fn atlas_size() {
        let len = (0..6).map(|m| (2048u64 >> m).pow(2) * 4).sum::<u64>();
        let mut r = Cursor::new([]);
        let c = inspect(Kind::Texture, "a.color.rgba", len, &mut r).unwrap();
        assert_eq!(c.gpu_payload_bytes, Some(len));
        assert_eq!(
            inspect(Kind::Texture, "a.color.rgba", len - 1, &mut r),
            Err(InspectError::Invalid)
        );
    }
    fn audio(ch: u16) -> Vec<u8> {
        let mut b = b"RIFF\0\0\0\0WAVEJUNK\x01\0\0\0a\0fmt ".to_vec();
        b.extend(16u32.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(ch.to_le_bytes());
        b.extend(48000u32.to_le_bytes());
        b.extend((48000u32 * u32::from(ch) * 2).to_le_bytes());
        b.extend((ch * 2).to_le_bytes());
        b.extend(16u16.to_le_bytes());
        b.extend(b"data");
        b.extend((u32::from(ch) * 6).to_le_bytes());
        for v in [i16::MIN, 0, 16384] {
            for _ in 0..ch {
                b.extend(v.to_le_bytes());
            }
        }
        let size = (b.len() - 8) as u32;
        b[4..8].copy_from_slice(&size.to_le_bytes());
        b
    }
    #[test]
    fn wav_metadata_and_blocks() {
        for ch in [1, 2] {
            let b = audio(ch);
            let c = test(Kind::Audio, "s.wav", &b).unwrap();
            assert_eq!(c.cpu_payload_bytes, 24);
            let info = c.pcm.unwrap();
            let mut scratch = [0; 16];
            let mut out = [[9.; 2]; 2];
            let mut r = Cursor::new(&b);
            assert_eq!(info.read_block(&mut r, 0, &mut scratch, &mut out), Ok(2));
            assert_eq!(out, [[-1.; 2], [0.; 2]]);
            assert_eq!(info.read_block(&mut r, 2, &mut scratch, &mut out), Ok(1));
            assert_eq!(out[0], [0.5; 2]);
            assert_eq!(info.read_block(&mut r, 3, &mut scratch, &mut out), Ok(0));
        }
    }
    #[test]
    fn wav_rejects_truncated_and_wrong_format() {
        let mut b = audio(1);
        b.pop();
        assert_eq!(test(Kind::Audio, "s.wav", &b), Err(InspectError::Invalid));
        let b = audio(3);
        assert_eq!(test(Kind::Audio, "s.wav", &b), Err(InspectError::Invalid));
    }
    #[test]
    fn wav_scratch_and_changed_length() {
        let b = audio(2);
        let info = test(Kind::Audio, "s.wav", &b).unwrap().pcm.unwrap();
        let mut out = [[0.; 2]; 2];
        assert_eq!(
            info.read_block(&mut Cursor::new(&b), 0, &mut [0; 1], &mut out),
            Err(InspectError::Invalid)
        );
        assert_eq!(
            info.read_block(
                &mut Cursor::new(&b[..b.len() - 1]),
                0,
                &mut [0; 8],
                &mut out
            ),
            Err(InspectError::Invalid)
        );
    }
    #[test]
    fn vzr_expands_and_is_lower_bound() {
        let mut b = b"VZR1".to_vec();
        for v in [10u32, 2, 4] {
            b.extend(v.to_le_bytes());
        }
        b.resize(16 + 200 + 4 * 4 * 2 * 48, 0);
        let c = test(Kind::Animation, "a.locomocion", &b).unwrap();
        assert_eq!(c.scope, Scope::LowerBound);
        assert_eq!(
            c.cpu_payload_bytes,
            10 * std::mem::size_of::<[(usize, f32); 4]>() as u64 + 10 * 4 * 96
        );
        assert!(c.candidate_cpu_reservation.is_none());
    }
    #[test]
    fn legacy_actor_header_and_payload() {
        let mut b = vec![];
        for v in [0u32, 3, 2, 2, 1.0f32.to_bits(), 0, 0, 0, 0] {
            b.extend(v.to_le_bytes());
        }
        b.resize((9 + 15 + 48) * 4, 0);
        let c = test(Kind::Animation, "a.locomocion", &b).unwrap();
        assert_eq!(c.format, Format::ActorWords);
        assert_eq!(c.gpu_payload_bytes, Some(b.len() as u64));
        b.pop();
        assert_eq!(
            test(Kind::Animation, "a.locomocion", &b),
            Err(InspectError::Invalid)
        );
    }
    #[test]
    fn director_metadata() {
        let mut b = b"PLSDIR01".to_vec();
        for v in [1u32, 24, 1] {
            b.extend(v.to_le_bytes());
        }
        b.resize(20 + 44, 0);
        b.extend(1u32.to_le_bytes());
        b.extend(2u32.to_le_bytes());
        b.push(b'x');
        b.resize(20 + 44 + 8 + 1 + 80, 0);
        let c = test(Kind::Animation, "a.dirbank", &b).unwrap();
        assert_eq!(c.cpu_payload_bytes, 104);
        assert_eq!(c.scope, Scope::LowerBound);
    }
    #[test]
    fn mixed_is_not_guessed() {
        assert_eq!(
            test(Kind::Mixed, "a.glb", b"glTF"),
            Err(InspectError::Unsupported)
        );
    }
}
