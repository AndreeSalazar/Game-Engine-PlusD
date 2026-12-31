//! Diagnostic only: read authorized local PCM blocks and emit counts/checksum, no audio playback.
#![forbid(unsafe_code)]
use plusd_loading::{
    assets::Kind,
    payload::{PCM_BLOCK_FRAMES, inspect},
};
use std::{fs::File, path::PathBuf};
fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let path = PathBuf::from(args.next().ok_or("WAV path required")?);
    let block = args
        .next()
        .and_then(|s| s.to_str().and_then(|s| s.parse::<usize>().ok()))
        .ok_or("block size required")?;
    if args.next().is_some() || !(1..=PCM_BLOCK_FRAMES).contains(&block) {
        return Err("invalid block size".into());
    }
    let mut file = File::open(&path).map_err(|e| e.to_string())?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    let c = inspect(Kind::Audio, "source.wav", len, &mut file).map_err(|e| format!("{e:?}"))?;
    let pcm = c.pcm.ok_or("not PCM")?;
    let mut scratch = vec![0; block * usize::from(pcm.channels) * 2];
    let mut output = vec![[0f32; 2]; block];
    let mut count = 0u64;
    let mut blocks = 0u64;
    let mut checksum = 0xcbf29ce484222325u64;
    let start = std::time::Instant::now();
    while count < pcm.frames {
        let n = pcm
            .read_block(&mut file, count, &mut scratch, &mut output)
            .map_err(|e| format!("{e:?}"))?;
        if n == 0 {
            return Err("unexpected empty block".into());
        }
        for &sample in &output[..n] {
            for v in sample {
                for b in v.to_bits().to_le_bytes() {
                    checksum = (checksum ^ u64::from(b)).wrapping_mul(0x100000001b3);
                }
            }
        }
        count += n as u64;
        blocks += 1;
    }
    println!(
        "frames={count} rate={} channels={} block_frames={block} blocks={blocks} buffers_bytes={} decoded_payload_bytes={} checksum={checksum:016x} elapsed_us={}",
        pcm.rate,
        pcm.channels,
        scratch.len() + output.len() * 8,
        c.cpu_payload_bytes,
        start.elapsed().as_micros()
    );
    Ok(())
}
