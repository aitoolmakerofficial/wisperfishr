//! Microphone capture via cpal. Produces mono f32 chunks at the device rate.

use std::sync::mpsc::Sender;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Sample, SampleFormat, SizedSample};

use crate::error::{AppError, Result};

/// Messages sent from the audio callback to the processing worker.
pub enum AudioMsg {
    Samples(Vec<f32>),
    Error(String),
}

/// An active capture stream. Dropping it stops capture.
pub struct Capture {
    _stream: cpal::Stream,
    pub sample_rate: u32,
    pub device_name: String,
}

pub fn input_device_names() -> Vec<String> {
    let host = cpal::default_host();
    match host.input_devices() {
        Ok(devs) => devs
            .filter_map(|d| d.description().ok().map(|desc| desc.name().to_owned()))
            .collect(),
        Err(_) => Vec::new(),
    }
}

fn find_device(name: &str) -> Result<cpal::Device> {
    let host = cpal::default_host();
    if !name.is_empty() {
        let devices = host
            .input_devices()
            .map_err(|e| AppError::Audio(e.to_string()))?;
        for d in devices {
            if d.description().map(|x| x.name() == name).unwrap_or(false) {
                return Ok(d);
            }
        }
        return Err(AppError::Audio(format!("input device not found: {name}")));
    }
    host.default_input_device()
        .ok_or_else(|| AppError::Audio("no default input device".into()))
}

/// Start capturing from `device_name` (empty = default). Mono chunks go to `tx`.
pub fn start(device_name: &str, tx: Sender<AudioMsg>) -> Result<Capture> {
    let device = find_device(device_name)?;
    let name = device
        .description()
        .map(|d| d.name().to_owned())
        .unwrap_or_else(|_| "<unknown>".into());
    let supported = device
        .default_input_config()
        .map_err(|e| AppError::Audio(e.to_string()))?;
    let format = supported.sample_format();
    let config = supported.config();
    let channels = usize::from(config.channels);
    let sample_rate = config.sample_rate;

    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, config, channels, tx),
        SampleFormat::F64 => build::<f64>(&device, config, channels, tx),
        SampleFormat::I8 => build::<i8>(&device, config, channels, tx),
        SampleFormat::I16 => build::<i16>(&device, config, channels, tx),
        SampleFormat::I24 => build::<cpal::I24>(&device, config, channels, tx),
        SampleFormat::I32 => build::<i32>(&device, config, channels, tx),
        SampleFormat::U8 => build::<u8>(&device, config, channels, tx),
        SampleFormat::U16 => build::<u16>(&device, config, channels, tx),
        SampleFormat::U32 => build::<u32>(&device, config, channels, tx),
        other => return Err(AppError::Audio(format!("unsupported sample format {other:?}"))),
    }?;
    stream.play().map_err(|e| AppError::Audio(e.to_string()))?;

    Ok(Capture {
        _stream: stream,
        sample_rate,
        device_name: name,
    })
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    channels: usize,
    tx: Sender<AudioMsg>,
) -> Result<cpal::Stream>
where
    T: SizedSample,
    f32: cpal::FromSample<T>,
{
    let err_tx = tx.clone();
    device
        .build_input_stream::<T, _, _>(
            config,
            move |data: &[T], _| {
                let mono = downmix(data, channels);
                // Receiver gone = session ended; nothing to do.
                let _ = tx.send(AudioMsg::Samples(mono));
            },
            move |err| {
                let _ = err_tx.send(AudioMsg::Error(err.to_string()));
            },
            None,
        )
        .map_err(|e| AppError::Audio(e.to_string()))
}

/// Average interleaved channels into mono f32.
pub fn downmix<T>(data: &[T], channels: usize) -> Vec<f32>
where
    T: Sample,
    f32: cpal::FromSample<T>,
{
    let channels = channels.max(1);
    data.chunks_exact(channels)
        .map(|frame| {
            frame.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / channels as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downmix_stereo_f32() {
        let data = [1.0f32, 0.0, 0.5, 0.5, -1.0, 1.0];
        assert_eq!(downmix(&data, 2), vec![0.5, 0.5, 0.0]);
    }

    #[test]
    fn downmix_mono_passthrough() {
        let data = [0.1f32, -0.2, 0.3];
        assert_eq!(downmix(&data, 1), data.to_vec());
    }

    #[test]
    fn downmix_i16_scales() {
        let data = [i16::MAX, i16::MAX];
        let out = downmix(&data, 2);
        assert!((out[0] - 1.0).abs() < 1e-3);
    }

    #[test]
    fn downmix_drops_partial_frame() {
        let data = [0.0f32, 0.0, 1.0];
        assert_eq!(downmix(&data, 2).len(), 1);
    }
}
