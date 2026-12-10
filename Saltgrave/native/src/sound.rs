//! Sound out: the game's mixer on the system's audio device (cpal). The game only queues
//! commands (`Game::take_sounds`); they're sent here each frame, and the audio callback applies
//! them and asks the mixer for samples. Built without the `audio` feature, or with no device
//! to play on, the game runs silent.

use sg_engine::audio::Cmd;

#[cfg(feature = "audio")]
mod out {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};
    use sg_engine::audio::{Cmd, Mixer};
    use std::sync::mpsc::{channel, Receiver, Sender};

    pub struct Sound {
        tx: Sender<Cmd>,
        _stream: cpal::Stream,
    }

    impl Sound {
        pub fn open() -> Result<Sound, String> {
            let host = cpal::default_host();
            let device = host.default_output_device().ok_or("no audio output device")?;
            let config = device.default_output_config().map_err(|e| e.to_string())?;
            let format = config.sample_format();
            let config: StreamConfig = config.into();
            let (tx, rx) = channel();
            let stream = match format {
                SampleFormat::F32 => build::<f32>(&device, config, rx),
                SampleFormat::I16 => build::<i16>(&device, config, rx),
                SampleFormat::U16 => build::<u16>(&device, config, rx),
                SampleFormat::I32 => build::<i32>(&device, config, rx),
                SampleFormat::F64 => build::<f64>(&device, config, rx),
                f => Err(format!("unsupported sample format {f}")),
            }?;
            stream.play().map_err(|e| e.to_string())?;
            Ok(Sound { tx, _stream: stream })
        }

        pub fn send(&self, cmds: Vec<super::Cmd>) {
            for c in cmds {
                let _ = self.tx.send(c);
            }
        }
    }

    fn build<T>(device: &cpal::Device, config: StreamConfig, rx: Receiver<Cmd>) -> Result<cpal::Stream, String>
    where
        T: SizedSample + FromSample<f32>,
    {
        let channels = config.channels.max(1) as usize;
        let mut mixer = Mixer::new(config.sample_rate);
        let mut stereo: Vec<f32> = Vec::new();
        device
            .build_output_stream(
                config,
                move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                    for c in rx.try_iter() {
                        mixer.apply(c);
                    }
                    let frames = data.len() / channels;
                    stereo.resize(frames * 2, 0.0);
                    mixer.render(&mut stereo);
                    for (f, frame) in data.chunks_mut(channels).enumerate() {
                        let (l, r) = (stereo[f * 2], stereo[f * 2 + 1]);
                        for (ch, s) in frame.iter_mut().enumerate() {
                            let v = match (channels, ch) {
                                (1, _) => (l + r) * 0.5,
                                (_, 0) => l,
                                (_, 1) => r,
                                _ => 0.0,
                            };
                            *s = T::from_sample(v);
                        }
                    }
                },
                |e| eprintln!("audio: {e}"),
                None,
            )
            .map_err(|e| e.to_string())
    }
}

/// The audio output, if there is one.
pub struct Audio {
    #[cfg(feature = "audio")]
    out: Option<out::Sound>,
}

impl Audio {
    /// Open the default output device. `off` (the `--mute` flag) skips it.
    pub fn open(off: bool) -> Audio {
        #[cfg(feature = "audio")]
        {
            if off {
                return Audio { out: None };
            }
            match out::Sound::open() {
                Ok(s) => Audio { out: Some(s) },
                Err(e) => {
                    eprintln!("No sound: {e}");
                    Audio { out: None }
                }
            }
        }
        #[cfg(not(feature = "audio"))]
        {
            let _ = off;
            Audio {}
        }
    }

    /// Play what the game queued this frame.
    pub fn send(&self, cmds: Vec<Cmd>) {
        #[cfg(feature = "audio")]
        if let Some(o) = &self.out {
            o.send(cmds);
        }
        #[cfg(not(feature = "audio"))]
        let _ = cmds;
    }
}
