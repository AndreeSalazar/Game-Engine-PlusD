use serde::Deserialize;
use std::{error::Error, fs::File, io::Read, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    version: u32,
    commands: [Command; 1],
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    ClearColor { rgba: [f32; 4] },
}

pub fn load(path: &Path) -> Result<[f32; 4], Box<dyn Error>> {
    const LIMIT: u64 = 4096;
    let mut bytes = Vec::new();
    File::open(path)?.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err("el lote externo supera 4096 bytes".into());
    }
    let batch: Batch = serde_json::from_slice(&bytes)?;
    if batch.version != 1 {
        return Err("versión de lote externo no admitida".into());
    }
    let [Command::ClearColor { rgba }] = batch.commands;
    if !rgba.iter().all(|value| (0.0..=1.0).contains(value)) {
        return Err("el color del lote debe estar en el intervalo 0 a 1".into());
    }
    Ok(rgba)
}
