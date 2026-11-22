//! Microphone capture via cpal. Sends interleaved f32 frames at the device rate.

use std::sync::mpsc::Sender;

use ::cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ::cpal::{FromSample, SampleFormat, SizedSample};

use crate::core::error::CoreError;
use crate::core::interfaces::{CaptureMsg, CaptureProvider};
use crate::core::types::{AudioFrame, CaptureInfo};

pub struct CpalProvider {
    device_name: String,
    stream: Option<::cpal::Stream>,
}

impl CpalProvider {
    pub fn new(device_name: &str) -> Self {
        Self { device_name: device_name.to_owned(), stream: None }
    }
}

/// Names of available input devices.
pub fn input_device_names() -> Vec<String> {
    match ::cpal::default_host().input_devices() {
        Ok(devs) => devs
            .filter_map(|d| d.description().ok().map(|desc| desc.name().to_owned()))
            .collect(),
        Err(_) => Vec::new(),
    }
}

fn find_device(name: &str) -> Result<::cpal::Device, CoreError> {
    let host = ::cpal::default_host();
    if name.is_empty() {
        return host
            .default_input_device()
            .ok_or_else(|| CoreError::Audio("no default input device".into()));
    }
    let devices = host.input_devices().map_err(|e| CoreError::Audio(e.to_string()))?;
    for d in devices {
        if d.description().map(|x| x.name() == name).unwrap_or(false) {
            return Ok(d);
        }
    }
    Err(CoreError::Audio(format!("input device not found: {name}")))
}

impl CaptureProvider for CpalProvider {
    fn start(&mut self, sink: Sender<CaptureMsg>) -> Result<CaptureInfo, CoreError> {
        self.stop();
        let device = find_device(&self.device_name)?;
        let device_name = device
            .description()
            .map(|d| d.name().to_owned())
            .unwrap_or_else(|_| "<unknown>".into());
        let supported = device
            .default_input_config()
            .map_err(|e| CoreError::Audio(e.to_string()))?;
        let format = supported.sample_format();
        let config = supported.config();
        let info = CaptureInfo {
            device_name,
            sample_rate: config.sample_rate,
            channels: config.channels,
        };

        let name = info.device_name.clone();
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, config, sink, name),
            SampleFormat::F64 => build::<f64>(&device, config, sink, name),
            SampleFormat::I8 => build::<i8>(&device, config, sink, name),
            SampleFormat::I16 => build::<i16>(&device, config, sink, name),
            SampleFormat::I24 => build::<::cpal::I24>(&device, config, sink, name),
            SampleFormat::I32 => build::<i32>(&device, config, sink, name),
            SampleFormat::U8 => build::<u8>(&device, config, sink, name),
            SampleFormat::U16 => build::<u16>(&device, config, sink, name),
            SampleFormat::U32 => build::<u32>(&device, config, sink, name),
            other => return Err(CoreError::Audio(format!("unsupported sample format {other:?}"))),
        }?;
        stream.play().map_err(|e| CoreError::Audio(e.to_string()))?;
        self.stream = Some(stream);
        Ok(info)
    }

    fn stop(&mut self) {
        // Dropping the stream stops capture and drops the sink sender.
        self.stream = None;
    }
}

fn build<T>(
    device: &::cpal::Device,
    config: ::cpal::StreamConfig,
    sink: Sender<CaptureMsg>,
    name: String,
) -> Result<::cpal::Stream, CoreError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = config.channels;
    let sample_rate = config.sample_rate;
    let err_sink = sink.clone();
    device
        .build_input_stream::<T, _, _>(
            config,
            move |data: &[T], _| {
                let samples = data.iter().map(|s| s.to_sample::<f32>()).collect();
                // Receiver gone = session ended; nothing to do.
                let _ = sink.send(CaptureMsg::Frame(AudioFrame { samples, channels, sample_rate }));
            },
            move |err: ::cpal::Error| {
                if ends_capture(err.kind()) {
                    let _ = err_sink.send(CaptureMsg::Error(format!("input device disconnected: {name}")));
                } else {
                    // Glitches, a changed Windows default device (the stream stays on its
                    // device), refused real-time priority: recording goes on. Log only, no app
                    // error (it would play the error sound). If audio really stops arriving,
                    // the segmenter ends the session after a stall.
                    log::warn!("audio capture: {err}");
                }
            },
            None,
        )
        .map_err(|e| CoreError::Audio(e.to_string()))
}

/// Only a device that is gone ends the session at once. A muted microphone is not an error at
/// all: it keeps delivering (silent) audio.
fn ends_capture(kind: ::cpal::ErrorKind) -> bool {
    matches!(kind, ::cpal::ErrorKind::DeviceNotAvailable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::cpal::ErrorKind;

    #[test]
    fn only_a_missing_device_ends_capture() {
        assert!(ends_capture(ErrorKind::DeviceNotAvailable));
        for kind in [ErrorKind::Xrun, ErrorKind::DeviceChanged, ErrorKind::StreamInvalidated, ErrorKind::RealtimeDenied] {
            assert!(!ends_capture(kind), "{kind:?}");
        }
    }
}
