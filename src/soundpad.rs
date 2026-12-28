use crate::desktop_audio::{AudioBus, RATE};
use anyhow::{Context, Result, bail, ensure};
use rodio::cpal::{
    self, Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

type Frame = [f32; 2];

// Each source has its own clock. Limit its lag instead of letting the clocks
// slowly push the voice and music farther behind the virtual microphone.
struct Frames {
    queue: VecDeque<Frame>,
    capacity: usize,
    rate: u32,
    phase: f64,
    primed: bool,
}

impl Frames {
    fn new(rate: u32) -> Self {
        let capacity = (rate / 16).max(2) as usize;
        Self {
            queue: VecDeque::with_capacity(capacity),
            capacity,
            rate,
            phase: 0.,
            primed: false,
        }
    }

    fn push(&mut self, frame: Frame) {
        if self.queue.len() == self.capacity {
            self.queue.pop_front();
            self.phase = 0.;
        }
        self.queue.push_back(frame);
    }

    fn next(&mut self, output_rate: u32) -> Frame {
        if !self.primed {
            if self.queue.len() < ((self.rate / 100) as usize).max(1) {
                return [0.; 2];
            }
            self.primed = true;
        }
        while self.phase >= 1. && self.queue.pop_front().is_some() {
            self.phase -= 1.;
        }
        let Some(&[left, right]) = self.queue.front() else {
            self.phase = 0.;
            self.primed = false;
            return [0.; 2];
        };
        let &[next_left, next_right] = self.queue.get(1).unwrap_or(&self.queue[0]);
        let fraction = self.phase.min(1.) as f32;
        self.phase += f64::from(self.rate) / f64::from(output_rate);
        [
            left + (next_left - left) * fraction,
            right + (next_right - right) * fraction,
        ]
    }
}

#[derive(Default)]
pub(crate) struct MusicFeed {
    active: AtomicBool,
    frames: Mutex<Option<Frames>>,
}

impl MusicFeed {
    pub(crate) fn enabled(&self) -> bool {
        self.active.load(Ordering::Relaxed)
    }

    pub(crate) fn publish(&self, frames: &[Frame]) {
        if let Ok(mut feed) = self.frames.try_lock()
            && let Some(feed) = feed.as_mut()
        {
            for &frame in frames {
                feed.push(frame);
            }
        }
    }

    pub(crate) fn clear(&self) {
        if self.enabled()
            && let Some(feed) = self.frames.lock().unwrap().as_mut()
        {
            feed.queue.clear();
            feed.phase = 0.;
            feed.primed = false;
        }
    }

    fn set_active(&self, active: bool) {
        *self.frames.lock().unwrap() = active.then(|| Frames::new(RATE));
        self.active.store(active, Ordering::Relaxed);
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
        let voice = Arc::new(Mutex::new(Frames::new(input_format.sample_rate().0)));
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
        let output = match output_format.sample_format() {
            SampleFormat::F32 => render::<f32>,
            SampleFormat::I16 => render::<i16>,
            SampleFormat::I32 => render::<i32>,
            SampleFormat::U16 => render::<u16>,
            _ => bail!("Unsupported virtual output sample format"),
        }(
            &output,
            &output_format.config(),
            bus.clone(),
            voice,
            gain.clone(),
            interrupted.clone(),
        )?;
        input.play()?;
        output.play()?;
        bus.music_feed().set_active(true);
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
        self.bus.music_feed().set_active(false);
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
    voice: Arc<Mutex<Frames>>,
    interrupted: Arc<AtomicBool>,
) -> Result<Stream>
where
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels);
    Ok(device.build_input_stream(
        config,
        move |data: &[T], _| {
            if let Ok(mut voice) = voice.try_lock() {
                for frame in data.chunks_exact(channels) {
                    let left = frame[0].to_sample::<f32>();
                    let right = frame
                        .get(1)
                        .map_or(left, |sample| sample.to_sample::<f32>());
                    let mono = (left + right) * 0.5;
                    voice.push([mono; 2]);
                }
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
    voice: Arc<Mutex<Frames>>,
    gain: Arc<AtomicU32>,
    interrupted: Arc<AtomicBool>,
) -> Result<Stream> {
    let channels = usize::from(config.channels);
    let rate = config.sample_rate.0;
    Ok(device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            let mut voice = voice.try_lock().ok();
            let mut music = bus.music_feed().frames.try_lock().ok();
            let gain = f32::from_bits(gain.load(Ordering::Relaxed));
            for frame in data.chunks_exact_mut(channels) {
                let voice = voice.as_mut().map_or([0.; 2], |voice| voice.next(rate));
                let music = music
                    .as_mut()
                    .and_then(|music| music.as_mut())
                    .map_or([0.; 2], |music| music.next(rate));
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
        let mut frames = Frames::new(24_000);
        frames.push([0.; 2]);
        assert_eq!(frames.next(48_000), [0.; 2]);
        frames.push([0.8; 2]);
        for _ in 2..240 {
            frames.push([0.8; 2]);
        }
        assert_eq!(frames.next(48_000), [0.; 2]);
        assert_eq!(frames.next(48_000), [0.4; 2]);
        assert_eq!(frames.next(48_000), [0.8; 2]);
        for value in 0..frames.capacity + 3 {
            frames.push([value as f32; 2]);
        }
        assert_eq!(frames.queue.len(), frames.capacity);
        assert_eq!(frames.next(24_000), [3.; 2]);
    }

    #[test]
    fn playback_gain_and_soundpad_music_take_separate_paths() {
        let bus = AudioBus::default();
        bus.music_feed().set_active(true);
        bus.set_playback_gain(0.);
        let input = rodio::buffer::SamplesBuffer::new(2, RATE, vec![0.75_f32; 960]);
        assert!(bus.playback_tap(input).all(|sample| sample == 0.));
        let mut feed = bus.music_feed().frames.lock().unwrap();
        let feed = feed.as_mut().unwrap();
        assert_eq!(feed.next(RATE), [0.75; 2]);
        assert_eq!(mix([0.2; 2], feed.next(RATE), 0.4), [0.5; 2]);
    }
}
