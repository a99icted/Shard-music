use crate::desktop_audio::{AudioBus, RATE};
use anyhow::{Context, Result, bail, ensure};
use crossbeam_queue::ArrayQueue;
use rodio::cpal::{
    self, Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
};

type Frame = [f32; 2];

struct FrameQueue {
    queue: ArrayQueue<(u64, Frame)>,
    rate: u32,
}

impl FrameQueue {
    fn new(rate: u32) -> Self {
        Self {
            // Bound latency if the output stops consuming for more than 200 ms.
            queue: ArrayQueue::new((rate / 5).max(2) as usize),
            rate,
        }
    }

    fn push(&self, epoch: u64, frame: Frame) {
        self.queue.force_push((epoch, frame));
    }
}

#[derive(Default)]
struct Resampler {
    epoch: u64,
    current: Option<Frame>,
    next: Option<Frame>,
    pending: Option<(u64, Frame)>,
    phase: f64,
    step: f64,
    correction: f64,
    primed: bool,
}

impl Resampler {
    fn pop(&mut self, source: &FrameQueue) -> Option<Frame> {
        while let Some((epoch, frame)) = self.pending.take().or_else(|| source.queue.pop()) {
            if epoch == self.epoch {
                return Some(frame);
            }
            if epoch > self.epoch {
                self.pending = Some((epoch, frame));
                return None;
            }
        }
        None
    }

    fn prepare(&mut self, source: &FrameQueue, epoch: u64, output_rate: u32, frames: usize) {
        if self.epoch != epoch {
            *self = Self {
                epoch,
                pending: self.pending,
                ..Self::default()
            };
        }
        if self.current.is_none() {
            self.current = self.pop(source);
        }
        let ratio = f64::from(source.rate) / f64::from(output_rate);
        let demand = (frames as f64 * ratio).ceil() as usize;
        // Keep another 40 ms available for staggered or delayed callbacks.
        let target = (demand + source.rate as usize / 25).min(source.queue.capacity());
        let buffered = source.queue.len()
            + usize::from(self.current.is_some())
            + usize::from(self.next.is_some());
        self.primed |= buffered >= target;

        // Separate devices run on separate clocks. Adjust the rate gradually
        // around the target fill so normal clock drift cannot empty the buffer.
        let error = (buffered as f64 - target as f64) / f64::from(source.rate);
        let smoothing = (2. * frames as f64 / f64::from(output_rate)).min(1.);
        self.correction += (error.clamp(-0.004, 0.004) - self.correction) * smoothing;
        self.step = ratio * (1. + self.correction);
    }

    fn next(&mut self, source: &FrameQueue) -> Frame {
        if !self.primed {
            return [0.; 2];
        }
        while self.phase >= 1. {
            self.current = self.next.take().or_else(|| self.pop(source));
            self.phase -= 1.;
        }
        let Some(current) = self.current else {
            self.phase = 0.;
            self.primed = false;
            return [0.; 2];
        };
        if self.next.is_none() {
            self.next = self.pop(source);
        }
        let next = self.next.unwrap_or(current);
        let fraction = self.phase as f32;
        self.phase += self.step;
        std::array::from_fn(|i| current[i] + (next[i] - current[i]) * fraction)
    }
}

pub(crate) struct MusicFeed {
    epoch: AtomicU64,
    frames: FrameQueue,
}

impl Default for MusicFeed {
    fn default() -> Self {
        Self {
            epoch: AtomicU64::new(0),
            frames: FrameQueue::new(RATE),
        }
    }
}

impl MusicFeed {
    pub(crate) fn active_epoch(&self) -> Option<u64> {
        let epoch = self.epoch.load(Ordering::Relaxed);
        (epoch % 2 == 1).then_some(epoch)
    }

    pub(crate) fn publish(&self, epoch: u64, frames: &[Frame]) {
        if self.active_epoch() == Some(epoch) {
            for &frame in frames {
                self.frames.push(epoch, frame);
            }
        }
    }

    pub(crate) fn clear(&self) {
        self.epoch.fetch_add(2, Ordering::Relaxed);
    }

    // Odd epochs carry music. Changing the epoch invalidates queued frames and
    // any partial batch held by the local playback callback.
    fn start(&self) {
        self.epoch.fetch_or(1, Ordering::Relaxed);
    }

    fn stop(&self) {
        self.epoch.fetch_add(1, Ordering::Relaxed);
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Route {
    pub microphone: Option<String>,
    pub output: Option<String>,
}

pub struct Soundpad {
    _output: Stream,
    _input: Stream,
    bus: AudioBus,
    gain: Arc<AtomicU32>,
    interrupted: Arc<AtomicBool>,
}

impl Soundpad {
    pub fn start(route: &Route, bus: AudioBus, gain: f32) -> Result<Self> {
        let host = cpal::default_host();
        let microphone = route.microphone.as_deref().context("Select a microphone")?;
        let destination = route
            .output
            .as_deref()
            .context("Select a virtual cable output")?;
        ensure!(
            microphone != destination
                && !(microphone.starts_with("CABLE")
                    && microphone.replacen("Output", "Input", 1) == destination),
            crate::localized_format!(
                "Выберите физический микрофон вместо входа того же кабеля.",
                "Choose a physical microphone instead of the recording end of the same cable."
            )
        );
        let input = find_device(host.input_devices()?, microphone)
            .with_context(|| format!("Microphone unavailable: {microphone}"))?;
        let output = find_device(host.output_devices()?, destination)
            .with_context(|| format!("Soundpad output unavailable: {destination}"))?;
        let input_format = input.default_input_config()?;
        let output_format = output.default_output_config()?;
        ensure!(
            input_format.channels() > 0 && output_format.channels() > 0,
            "Invalid audio channel count"
        );
        let voice = Arc::new(FrameQueue::new(input_format.sample_rate().0));
        let gain = Arc::new(AtomicU32::new(gain.to_bits()));
        let interrupted = Arc::new(AtomicBool::new(false));
        let input = match input_format.sample_format() {
            SampleFormat::F32 => capture::<f32>,
            SampleFormat::I16 => capture::<i16>,
            SampleFormat::I32 => capture::<i32>,
            SampleFormat::U16 => capture::<u16>,
            _ => bail!("Unsupported microphone sample format"),
        }(
            &input,
            &input_format.config(),
            voice.clone(),
            interrupted.clone(),
        )?;
        let render = match output_format.sample_format() {
            SampleFormat::F32 => render::<f32>,
            SampleFormat::I16 => render::<i16>,
            SampleFormat::I32 => render::<i32>,
            SampleFormat::U16 => render::<u16>,
            _ => bail!("Unsupported virtual output sample format"),
        };
        let open = |config| {
            render(
                &output,
                config,
                bus.clone(),
                voice.clone(),
                gain.clone(),
                interrupted.clone(),
            )
        };
        let config = output_format.config();
        #[cfg(windows)]
        let output = {
            // Give WASAPI enough queued audio to ride out late wake-ups.
            let buffered = StreamConfig {
                buffer_size: cpal::BufferSize::Fixed((config.sample_rate.0 * 3 / 100).max(1)),
                ..config
            };
            open(&buffered).or_else(|_| open(&config))?
        };
        #[cfg(not(windows))]
        let output = open(&config)?;
        input.play()?;
        output.play()?;
        bus.music_feed().start();
        Ok(Self {
            _input: input,
            _output: output,
            bus,
            gain,
            interrupted,
        })
    }

    pub fn set_gain(&self, gain: f32) {
        self.gain.store(gain.to_bits(), Ordering::Relaxed);
    }

    pub fn interrupted(&self) -> bool {
        self.interrupted.load(Ordering::Relaxed)
    }
}

impl Drop for Soundpad {
    fn drop(&mut self) {
        self.bus.music_feed().stop();
    }
}

fn find_device(devices: impl Iterator<Item = Device>, name: &str) -> Option<Device> {
    devices
        .into_iter()
        .find(|device| device.name().is_ok_and(|value| value == name))
}

pub fn input_devices() -> Vec<String> {
    let mut names: Vec<_> = cpal::default_host()
        .input_devices()
        .into_iter()
        .flatten()
        .filter_map(|device| device.name().ok())
        .collect();
    names.sort();
    names.dedup();
    names
}

fn capture<T: SizedSample>(
    device: &Device,
    config: &StreamConfig,
    voice: Arc<FrameQueue>,
    interrupted: Arc<AtomicBool>,
) -> Result<Stream>
where
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels);
    Ok(device.build_input_stream(
        config,
        move |data: &[T], _| {
            for frame in data.chunks_exact(channels) {
                let left = frame[0].to_sample::<f32>();
                let right = frame
                    .get(1)
                    .map_or(left, |sample| sample.to_sample::<f32>());
                let mono = (left + right) * 0.5;
                voice.push(0, [mono; 2]);
            }
        },
        move |_| interrupted.store(true, Ordering::Relaxed),
        None,
    )?)
}

fn mix(voice: Frame, music: Frame, gain: f32) -> Frame {
    std::array::from_fn(|i| (voice[i] + music[i] * gain).clamp(-1., 1.))
}

fn render<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: &StreamConfig,
    bus: AudioBus,
    voice: Arc<FrameQueue>,
    gain: Arc<AtomicU32>,
    interrupted: Arc<AtomicBool>,
) -> Result<Stream> {
    let channels = usize::from(config.channels);
    let rate = config.sample_rate.0;
    let mut voice_reader = Resampler::default();
    let mut music_reader = Resampler::default();
    Ok(device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            let frames = data.len() / channels;
            let music = bus.music_feed();
            let music_epoch = music.active_epoch();
            voice_reader.prepare(&voice, 0, rate, frames);
            if let Some(epoch) = music_epoch {
                music_reader.prepare(&music.frames, epoch, rate, frames);
            }
            let gain = f32::from_bits(gain.load(Ordering::Relaxed));
            for frame in data.chunks_exact_mut(channels) {
                let voice = voice_reader.next(&voice);
                let music = music_epoch.map_or([0.; 2], |_| music_reader.next(&music.frames));
                let [left, right] = mix(voice, music, gain);
                frame[0] = T::from_sample(if channels == 1 {
                    (left + right) * 0.5
                } else {
                    left
                });
                if let Some(second) = frame.get_mut(1) {
                    *second = T::from_sample(right);
                    frame[2..].fill(T::from_sample(0.));
                }
            }
        },
        move |_| interrupted.store(true, Ordering::Relaxed),
        None,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn music_gain_leaves_the_microphone_audible_and_clips_safely() {
        assert_eq!(mix([0.2; 2], [0.8, -0.4], 0.), [0.2; 2]);
        assert_eq!(mix([0.2; 2], [0.8, -0.4], 0.5), [0.6, 0.]);
        assert_eq!(mix([0.8; 2], [0.8, -0.8], 1.), [1., 0.]);
    }

    #[test]
    fn resamples_microphone_and_caps_buffered_latency() {
        let frames = FrameQueue::new(24_000);
        let mut reader = Resampler::default();
        frames.push(0, [0.; 2]);
        reader.prepare(&frames, 0, 48_000, 480);
        assert_eq!(reader.next(&frames), [0.; 2]);
        frames.push(0, [0.8; 2]);
        for _ in 2..1_200 {
            frames.push(0, [0.8; 2]);
        }
        reader.prepare(&frames, 0, 48_000, 480);
        for expected in [0., 0.4, 0.8] {
            assert!((reader.next(&frames)[0] - expected).abs() < 0.001);
        }
        let capacity = frames.queue.capacity();
        for value in 0..capacity + 3 {
            frames.push(0, [value as f32; 2]);
        }
        assert_eq!(frames.queue.len(), capacity);
        assert_eq!(frames.queue.pop(), Some((0, [3.; 2])));
    }

    #[test]
    fn playback_gain_and_soundpad_music_take_separate_paths() {
        let bus = AudioBus::default();
        let feed = bus.music_feed();
        feed.start();
        bus.set_playback_gain(0.);
        let input = rodio::buffer::SamplesBuffer::new(2, RATE, vec![0.75_f32; 4_800]);
        assert!(bus.playback_tap(input).all(|sample| sample == 0.));
        let mut reader = Resampler::default();
        reader.prepare(&feed.frames, feed.active_epoch().unwrap(), RATE, 240);
        assert_eq!(reader.next(&feed.frames), [0.75; 2]);
        assert_eq!(mix([0.2; 2], reader.next(&feed.frames), 0.4), [0.5; 2]);
    }

    #[test]
    fn cable_playback_survives_callback_jitter_and_clock_drift() {
        let sample = [0.5, -0.25];
        for drift in [-1, 1] {
            let frames = FrameQueue::new(RATE);
            let mut reader = Resampler::default();
            for _ in 0..2_880 {
                frames.push(0, sample);
            }
            for tick in 0..6_000 {
                // Every 300 ms the producer arrives late and delivers two
                // periods together. Its clock also runs about 1,000 ppm off.
                let incoming = match tick % 30 {
                    0 => 0,
                    1 => 960 + drift,
                    n => 480 + drift * (n % 2),
                };
                for _ in 0..incoming {
                    frames.push(0, sample);
                }
                reader.prepare(&frames, 0, RATE, 480);
                for _ in 0..480 {
                    assert_eq!(reader.next(&frames), sample);
                }
                assert!(frames.queue.len() < frames.queue.capacity());
            }
        }
    }

    #[test]
    fn clearing_music_discards_queued_samples_and_partial_batches() {
        let bus = AudioBus::default();
        let feed = bus.music_feed();
        feed.start();
        let source = [vec![0.75_f32; 4_801], vec![0.25; 4_801]].concat();
        let mut tap = bus.playback_tap(rodio::buffer::SamplesBuffer::new(2, RATE, source));
        assert_eq!(tap.by_ref().take(4_801).count(), 4_801);
        let mut reader = Resampler::default();
        reader.prepare(&feed.frames, feed.active_epoch().unwrap(), RATE, 240);
        assert_eq!(reader.next(&feed.frames), [0.75; 2]);

        bus.clear_soundpad_music();
        assert_eq!(tap.count(), 4_801);
        reader.prepare(&feed.frames, feed.active_epoch().unwrap(), RATE, 240);
        assert_eq!(reader.next(&feed.frames), [0.25; 2]);
    }
}
