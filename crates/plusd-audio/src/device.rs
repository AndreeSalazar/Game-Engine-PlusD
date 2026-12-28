use alloc::{boxed::Box, format, string::String, sync::Arc, vec::Vec};
use core::{
    error::Error,
    sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed},
};

use cpal::{
    FromSample, SampleFormat, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::{Clip, Mixer, Spatial, validate_play};

const COMMAND_CAPACITY: usize = 32;

#[derive(Clone, Copy, Debug)]
pub struct OutputStats {
    pub callbacks: u64,
    pub signal_frames: u64,
    pub completed_voices: u64,
    pub dropped_voices: u64,
    pub stream_errors: u64,
}

#[derive(Default)]
struct Counters {
    callbacks: AtomicU64,
    signal_frames: AtomicU64,
    completed_voices: AtomicU64,
    dropped_voices: AtomicU64,
    stream_errors: AtomicU64,
    stopped: AtomicBool,
}

struct Play {
    clip: usize,
    gain: f32,
    looped: bool,
    spatial: Option<Spatial>,
}

pub struct Output {
    _stream: cpal::Stream,
    commands: Producer<Play>,
    clip_count: usize,
    summary: String,
    counters: Arc<Counters>,
    loop_level: Arc<AtomicU32>,
    loop_tone: Arc<AtomicU32>,
}

impl Output {
    pub fn open(clips: Vec<Clip>, master_gain: f32) -> Result<Self, Box<dyn Error>> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or("no default audio output device")?;
        let name = device.description()?;
        let supported = device.default_output_config()?;
        let config = supported.config();
        if config.channels == 0 {
            return Err("audio output has no channels".into());
        }
        let format = supported.sample_format();
        let summary = format!(
            "{} / {} / {} Hz / {} ch / {format}",
            host.id().name(),
            name.name(),
            config.sample_rate,
            config.channels,
        );
        let clip_count = clips.len();
        let mixer = Mixer::new(clips, config.sample_rate, master_gain)?;
        let (commands, consumer) = RingBuffer::new(COMMAND_CAPACITY);
        let counters = Arc::new(Counters::default());
        let loop_level = Arc::new(AtomicU32::new(1.0_f32.to_bits()));
        let loop_tone = Arc::new(AtomicU32::new(1.0_f32.to_bits()));
        macro_rules! output {
            ($sample:ty) => {
                stream::<$sample>(
                    &device,
                    config,
                    mixer,
                    consumer,
                    Arc::clone(&counters),
                    Arc::clone(&loop_level),
                    Arc::clone(&loop_tone),
                )
            };
        }
        let stream = match format {
            SampleFormat::F32 => output!(f32),
            SampleFormat::F64 => output!(f64),
            SampleFormat::I8 => output!(i8),
            SampleFormat::I16 => output!(i16),
            SampleFormat::I24 => output!(cpal::I24),
            SampleFormat::I32 => output!(i32),
            SampleFormat::I64 => output!(i64),
            SampleFormat::U8 => output!(u8),
            SampleFormat::U16 => output!(u16),
            SampleFormat::U24 => output!(cpal::U24),
            SampleFormat::U32 => output!(u32),
            SampleFormat::U64 => output!(u64),
            _ => return Err("unsupported audio output sample format".into()),
        }?;
        stream.play()?;
        Ok(Self {
            _stream: stream,
            commands,
            clip_count,
            summary,
            counters,
            loop_level,
            loop_tone,
        })
    }

    /// Set without enqueuing a new audio voice or changing system volume.
    pub fn set_loop_level(&self, level: f32) {
        if level.is_finite() {
            self.loop_level
                .store(level.clamp(0.0, 2.0).to_bits(), Relaxed);
        }
    }

    pub fn set_loop_tone(&self, tone: f32) {
        if tone.is_finite() {
            self.loop_tone
                .store(tone.clamp(0.0, 1.0).to_bits(), Relaxed);
        }
    }

    pub fn play(&mut self, clip: usize, gain: f32) -> Result<(), &'static str> {
        self.enqueue(clip, gain, false, None)
    }

    pub fn play_looped(&mut self, clip: usize, gain: f32) -> Result<(), &'static str> {
        self.enqueue(clip, gain, true, None)
    }

    pub fn play_spatial(
        &mut self,
        clip: usize,
        gain: f32,
        spatial: Spatial,
    ) -> Result<(), &'static str> {
        if !spatial.valid() {
            return Err("invalid spatial voice");
        }
        self.enqueue(clip, gain, false, Some(spatial))
    }
    fn enqueue(
        &mut self,
        clip: usize,
        gain: f32,
        looped: bool,
        spatial: Option<Spatial>,
    ) -> Result<(), &'static str> {
        validate_play(clip, self.clip_count, gain)?;
        if self.counters.stopped.load(Relaxed) {
            return Err("audio stream stopped");
        }
        self.commands
            .push(Play {
                clip,
                gain,
                looped,
                spatial,
            })
            .map_err(|_| "audio command queue is full")
    }

    pub fn summary(&self) -> &str {
        &self.summary
    }

    pub fn stats(&self) -> OutputStats {
        let counters = &self.counters;
        OutputStats {
            callbacks: counters.callbacks.load(Relaxed),
            signal_frames: counters.signal_frames.load(Relaxed),
            completed_voices: counters.completed_voices.load(Relaxed),
            dropped_voices: counters.dropped_voices.load(Relaxed),
            stream_errors: counters.stream_errors.load(Relaxed),
        }
    }
}

fn stream<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut mixer: Mixer,
    mut commands: Consumer<Play>,
    counters: Arc<Counters>,
    loop_level: Arc<AtomicU32>,
    loop_tone: Arc<AtomicU32>,
) -> Result<cpal::Stream, cpal::Error> {
    let channels = usize::from(config.channels);
    let errors = Arc::clone(&counters);
    device.build_output_stream(
        config,
        move |buffer: &mut [T], _| {
            mixer.set_loop_level(f32::from_bits(loop_level.load(Relaxed)));
            mixer.set_loop_tone(f32::from_bits(loop_tone.load(Relaxed)));
            let mut dropped = 0;
            for _ in 0..COMMAND_CAPACITY {
                let Ok(command) = commands.pop() else {
                    break;
                };
                let result = if let Some(spatial) = command.spatial {
                    mixer.play_spatial(command.clip, command.gain, spatial)
                } else if command.looped {
                    mixer.play_looped(command.clip, command.gain)
                } else {
                    mixer.play(command.clip, command.gain)
                };
                if result.is_err() {
                    dropped += 1;
                }
            }
            let mut signal = 0;
            let mut frames = buffer.chunks_exact_mut(channels);
            for frame in &mut frames {
                let [left, right] = mixer.next_frame();
                let (left, right) = if channels == 1 {
                    ((left + right) * 0.5, 0.0)
                } else {
                    (left, right)
                };
                frame[0] = T::from_sample(left);
                if let Some((second, remaining)) = frame[1..].split_first_mut() {
                    *second = T::from_sample(right);
                    remaining.fill(T::from_sample(0.0));
                }
                signal += u64::from(left != 0.0 || right != 0.0);
            }
            frames.into_remainder().fill(T::from_sample(0.0));
            counters.signal_frames.fetch_add(signal, Relaxed);
            counters
                .completed_voices
                .store(mixer.completed_voices(), Relaxed);
            counters.dropped_voices.fetch_add(dropped, Relaxed);
            counters.callbacks.fetch_add(1, Relaxed);
        },
        move |error| {
            errors.stream_errors.fetch_add(1, Relaxed);
            if !matches!(
                error.kind(),
                cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied
            ) {
                errors.stopped.store(true, Relaxed);
            }
        },
        None,
    )
}
