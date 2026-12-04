use serde::Deserialize;
use std::{
    error::Error,
    fs::File,
    io::{self, BufRead, BufReader, Read},
    path::Path,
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

impl Frame {
    pub fn present<W>(
        self,
        target: &mut plusd_vulkan::Present<W>,
    ) -> Result<(), plusd_vulkan::Error> {
        match self {
            Self::Clear(rgba) => target.clear_frame(rgba),
            Self::PreviewTriangle(rgba) => target.draw(rgba),
        }
    }
}

pub fn load(path: &Path) -> Result<Frame, Box<dyn Error>> {
    const LIMIT: u64 = MAX_BATCH_BYTES;
    let mut bytes = Vec::new();
    File::open(path)?.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err("el lote externo supera 4096 bytes".into());
    }
    parse_batch(&bytes)
}

const MAX_BATCH_BYTES: u64 = 4096;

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

fn parse_batch(bytes: &[u8]) -> Result<Frame, Box<dyn Error>> {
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

/// Waits for a producer that publishes one batch, possibly in a separate process.
pub fn await_batch(path: &Path, timeout: std::time::Duration) -> Result<Frame, Box<dyn Error>> {
    let start = std::time::Instant::now();
    loop {
        match load(path) {
            Ok(frame) => return Ok(frame),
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plane {
    width: u32,
    height: u32,
    dxgi_format: u32,
    state: u32,
}

impl Plane {
    fn validate(&self) -> Result<(), Box<dyn Error>> {
        if !(1..=8192).contains(&self.width)
            || !(1..=8192).contains(&self.height)
            || self.dxgi_format == 0
        {
            return Err("dimensiones o formato de presentación inválidos".into());
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Presentation {
    version: u32,
    frame: u64,
    scene: Plane,
    overlay: Option<Plane>,
}

pub fn presentation_size(path: &Path) -> Result<[u32; 2], Box<dyn Error>> {
    let mut bytes = Vec::new();
    File::open(path)?.take(4097).read_to_end(&mut bytes)?;
    if bytes.len() > 4096 {
        return Err("los metadatos de presentación superan 4096 bytes".into());
    }
    let info: Presentation = serde_json::from_slice(&bytes)?;
    if info.version != 1 {
        return Err("versión de presentación no admitida".into());
    }
    info.scene.validate()?;
    if let Some(plane) = &info.overlay {
        plane.validate()?;
    }
    eprintln!(
        "vulkan-demo: fotograma {}, escena {}x{}, DXGI {}, estado {}, interfaz separada: {}",
        info.frame,
        info.scene.width,
        info.scene.height,
        info.scene.dxgi_format,
        info.scene.state,
        info.overlay.is_some()
    );
    Ok([info.scene.width, info.scene.height])
}

pub fn read_rgba(path: &Path, size: [u32; 2]) -> Result<Vec<u8>, Box<dyn Error>> {
    if !size.iter().all(|n| (1..=8192).contains(n)) {
        return Err("dimensiones RGBA fuera de rango".into());
    }
    let length = u64::from(size[0]) * u64::from(size[1]) * 4;
    let mut bytes = Vec::new();
    File::open(path)?.take(length + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != length {
        return Err("el tamaño del archivo no coincide con el ancho y el alto RGBA".into());
    }
    Ok(bytes)
}

pub struct RgbaPlane {
    pub size: [u32; 2],
    bytes: Vec<u8>,
}

impl RgbaPlane {
    pub fn input(&self) -> ([u32; 2], &[u8]) {
        (self.size, &self.bytes)
    }
}

pub fn read_plane(
    args: &mut impl Iterator<Item = std::ffi::OsString>,
) -> Result<RgbaPlane, Box<dyn Error>> {
    let dimension = |value: Option<std::ffi::OsString>| {
        value
            .and_then(|v| v.to_str()?.parse::<u32>().ok())
            .ok_or("la imagen requiere ancho, alto y ruta")
    };
    let size = [dimension(args.next())?, dimension(args.next())?];
    let path = args.next().ok_or("la imagen requiere ancho, alto y ruta")?;
    let bytes = read_rgba(Path::new(&path), size)?;
    Ok(RgbaPlane { size, bytes })
}

pub fn read_png(path: &Path) -> Result<RgbaPlane, Box<dyn Error>> {
    let file = File::open(path)?;
    if file.metadata()?.len() > 64 * 1024 * 1024 {
        return Err("la imagen PNG supera 64 MiB".into());
    }
    let mut reader = image::ImageReader::with_format(BufReader::new(file), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(320 * 1024 * 1024);
    reader.limits(limits);
    let rgba = reader.decode()?.into_rgba8();
    Ok(RgbaPlane {
        size: [rgba.width(), rgba.height()],
        bytes: rgba.into_raw(),
    })
}

pub struct PngFeed {
    directory: std::path::PathBuf,
    last: Option<u64>,
}

impl PngFeed {
    pub fn open(directory: std::path::PathBuf) -> io::Result<Self> {
        std::fs::read_dir(&directory)?;
        Ok(Self {
            directory,
            last: None,
        })
    }

    pub fn mark_presented(&mut self, frame: u64) {
        self.last = Some(frame);
    }

    pub fn next(&self) -> Result<Option<(u64, RgbaPlane)>, Box<dyn Error>> {
        let mut newest = None;
        for entry in std::fs::read_dir(&self.directory)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(frame) = name
                .to_str()
                .and_then(|s| s.strip_prefix("frame-"))
                .and_then(|s| s.strip_suffix(".png"))
                .and_then(|s| s.parse::<u64>().ok())
            else {
                continue;
            };
            if self.last.is_some_and(|last| frame <= last) || !entry.file_type()?.is_file() {
                continue;
            }
            if newest
                .as_ref()
                .is_none_or(|(selected, _)| frame > *selected)
            {
                newest = Some((frame, entry.path()));
            }
        }
        let Some((frame, path)) = newest else {
            return Ok(None);
        };
        match read_png(&path) {
            Ok(image) => Ok(Some((frame, image))),
            // The producer writes directly to the final path. The next poll
            // retries an incomplete capture or selects a newer frame.
            Err(error) if error.is::<image::ImageError>() || error.is::<io::Error>() => Ok(None),
            Err(error) => Err(error),
        }
    }
}
