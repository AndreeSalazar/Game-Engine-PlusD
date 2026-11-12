use std::{error::Error, fs::File, io::Read, path::Path};

use plusd_audio::{Clip, MAX_WAV_BYTES, Output};

const FEED_CLIP: usize = 0;

pub fn open(feed_sound: Option<&Path>, gain: f32) -> Result<Option<Output>, Box<dyn Error>> {
    let clip = match feed_sound {
        Some(path) => {
            let mut bytes = Vec::new();
            File::open(path)
                .and_then(|file| file.take(MAX_WAV_BYTES as u64 + 1).read_to_end(&mut bytes))
                .map_err(|error| format!("{}: {error}", path.display()))?;
            let clip =
                Clip::from_wav(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
            eprintln!(
                "Game PlusD feeding sound: {} ({} frames at {} Hz)",
                path.display(),
                clip.frame_count(),
                clip.sample_rate()
            );
            clip
        }
        None => Clip::from_wav(include_bytes!("../assets/demo/eat.wav"))?,
    };
    match Output::open(vec![clip], gain) {
        Ok(output) => {
            eprintln!("Game PlusD audio: {}", output.summary());
            Ok(Some(output))
        }
        Err(error) => {
            eprintln!("Game PlusD audio unavailable: {error}");
            Ok(None)
        }
    }
}

pub fn play_feed(output: &mut Output) {
    match output.play(FEED_CLIP, 1.0) {
        Ok(()) => eprintln!("Game PlusD audio event: Fed"),
        Err(error) => eprintln!("Game PlusD audio event skipped: {error}"),
    }
}
