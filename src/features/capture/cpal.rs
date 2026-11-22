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
                if is_transient(err.kind()) {
                    // Glitches the stream recovers from by itself: log only, no app error
                    // (an app error would play the error sound on every glitch).
                    log::warn!("audio capture glitch: {err}");
                } else {
                    let msg = stream_error_message(err.kind(), &err.to_string(), &name);
                    let _ = err_sink.send(CaptureMsg::Error(msg));
                }
            },
            None,
        )
        .map_err(|e| CoreError::Audio(e.to_string()))
}

/// Text of a stream error that ends capture; an unplugged device says so plainly.
fn stream_error_message(kind: ::cpal::ErrorKind, raw: &str, device: &str) -> String {
    match kind {
        ::cpal::ErrorKind::DeviceNotAvailable => format!("input device disconnected: {device}"),
        _ => raw.to_owned(),
    }
}

/// Stream errors that do not stop capture: buffer xruns and automatic rerouting.
fn is_transient(kind: ::cpal::ErrorKind) -> bool {
    matches!(kind, ::cpal::ErrorKind::Xrun | ::cpal::ErrorKind::DeviceChanged)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xrun_and_reroute_are_transient_device_loss_is_not() {
        assert!(is_transient(::cpal::ErrorKind::Xrun));
        assert!(is_transient(::cpal::ErrorKind::DeviceChanged));
        assert!(!is_transient(::cpal::ErrorKind::DeviceNotAvailable));
    }

    #[test]
    fn unplugged_device_is_named() {
        let m = stream_error_message(::cpal::ErrorKind::DeviceNotAvailable, "raw", "Mic (USB)");
        assert_eq!(m, "input device disconnected: Mic (USB)");
        assert_eq!(stream_error_message(::cpal::ErrorKind::Xrun, "raw", "Mic"), "raw");
    }
}
