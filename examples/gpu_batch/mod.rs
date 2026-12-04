use serde::Deserialize;
use std::{
    error::Error,
    fs::File,
    io::{self, Read},
    path::Path,
};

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

/// Waits for a producer that publishes one batch, possibly in a separate process.
pub fn await_batch(path: &Path, timeout: std::time::Duration) -> Result<[f32; 4], Box<dyn Error>> {
    let start = std::time::Instant::now();
    loop {
        match load(path) {
            Ok(rgba) => return Ok(rgba),
            Err(error)
                if error.downcast_ref::<io::Error>().is_some_and(|e| {
                    e.kind() == io::ErrorKind::NotFound
                        || (cfg!(windows) && e.raw_os_error() == Some(32))
                }) || error
                    .downcast_ref::<serde_json::Error>()
                    .is_some_and(serde_json::Error::is_eof) =>
            {
                if start.elapsed() >= timeout {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "el productor no publicó un lote completo",
                    )
                    .into());
                }
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            Err(error) => return Err(error),
        }
    }
}
