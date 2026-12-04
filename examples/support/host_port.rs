use serde::Deserialize;
use std::{
    error::Error,
    io::{self, BufRead, Read},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    version: u32,
    commands: Vec<Command>,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    ClearColor { rgba: [f32; 4] },
    Draw { pipeline: Pipeline },
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Pipeline {
    PreviewTriangle,
}

#[derive(Clone, Copy)]
pub enum Frame {
    Clear([f32; 4]),
    PreviewTriangle([f32; 4]),
}

pub const MAX_BATCH_BYTES: u64 = 4096;

pub fn command_pipe(
    window: plusd_window::Window,
) -> std::sync::mpsc::Receiver<Result<Frame, String>> {
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut input = io::stdin().lock();
        loop {
            let mut line = Vec::new();
            let result = match Read::by_ref(&mut input)
                .take(MAX_BATCH_BYTES + 1)
                .read_until(b'\n', &mut line)
            {
                Ok(0) => break,
                Ok(_) if line.pop() == Some(b'\n') => parse_batch(&line).map_err(|e| e.to_string()),
                Ok(_) => Err("línea de HOST PORT incompleta o mayor de 4096 bytes".into()),
                Err(error) => Err(error.to_string()),
            };
            let failed = result.is_err();
            if sender.send(result).is_err() {
                return;
            }
            window.request_redraw();
            if failed {
                break;
            }
        }
        drop(sender);
        window.request_redraw();
    });
    receiver
}

pub fn parse_batch(bytes: &[u8]) -> Result<Frame, Box<dyn Error>> {
    let batch: Batch = serde_json::from_slice(bytes)?;
    if batch.version != 1 {
        return Err("versión de lote externo no admitida".into());
    }
    let frame = match batch.commands.as_slice() {
        [Command::ClearColor { rgba }] => Frame::Clear(*rgba),
        [
            Command::ClearColor { rgba },
            Command::Draw {
                pipeline: Pipeline::PreviewTriangle,
            },
        ] => Frame::PreviewTriangle(*rgba),
        _ => return Err("se requiere clear_color seguido de un draw opcional".into()),
    };
    let (Frame::Clear(rgba) | Frame::PreviewTriangle(rgba)) = frame;
    if !rgba.iter().all(|value| (0.0..=1.0).contains(value)) {
        return Err("el color del lote debe estar en el intervalo 0 a 1".into());
    }
    Ok(frame)
}
