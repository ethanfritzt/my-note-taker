use cpal::traits::{DeviceTrait, HostTrait};
use serde::Serialize;

pub(super) const PREFERRED_TRANSCRIPTION_SAMPLE_RATE: u32 = 24_000;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InputDeviceInfo {
    pub name: String,
    pub is_default: bool,
    pub default_config: Option<InputDeviceConfig>,
    pub error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InputDeviceConfig {
    pub sample_format: String,
    pub channels: u16,
    pub sample_rate: u32,
}

pub fn list_input_devices() -> Result<Vec<InputDeviceInfo>, String> {
    let host = cpal::default_host();
    let default_name = host
        .default_input_device()
        .and_then(|device| device.name().ok());
    let devices = host
        .input_devices()
        .map_err(|error| format!("Could not enumerate input devices: {error}"))?;

    Ok(devices
        .map(|device| {
            let name = device
                .name()
                .unwrap_or_else(|error| format!("Unknown input device ({error})"));
            let is_default = default_name.as_ref() == Some(&name);

            match device.default_input_config() {
                Ok(config) => InputDeviceInfo {
                    name,
                    is_default,
                    default_config: Some(InputDeviceConfig {
                        sample_format: sample_format_label(config.sample_format()),
                        channels: config.channels(),
                        sample_rate: config.sample_rate().0,
                    }),
                    error: None,
                },
                Err(error) => InputDeviceInfo {
                    name,
                    is_default,
                    default_config: None,
                    error: Some(format!("Could not read input config: {error}")),
                },
            }
        })
        .collect::<Vec<_>>())
}

pub(super) fn select_input_device(
    host: &cpal::Host,
    selected_device_name: Option<&str>,
) -> Result<cpal::Device, String> {
    if let Some(selected_device_name) = selected_device_name {
        let selected_device_name = selected_device_name.trim();
        let devices = host
            .input_devices()
            .map_err(|error| format!("Could not enumerate input devices: {error}"))?;

        for device in devices {
            let name = device
                .name()
                .unwrap_or_else(|error| format!("Unknown input device ({error})"));

            if name == selected_device_name {
                return Ok(device);
            }
        }

        return Err(format!(
            "Input device '{selected_device_name}' was not found. Refresh input devices and choose another microphone."
        ));
    }

    host.default_input_device()
        .ok_or_else(|| "No default microphone input device found".to_string())
}

pub(super) fn select_input_config(
    device: &cpal::Device,
) -> Result<cpal::SupportedStreamConfig, String> {
    if let Ok(configs) = device.supported_input_configs() {
        for config in configs {
            if config.min_sample_rate().0 <= PREFERRED_TRANSCRIPTION_SAMPLE_RATE
                && config.max_sample_rate().0 >= PREFERRED_TRANSCRIPTION_SAMPLE_RATE
            {
                return Ok(
                    config.with_sample_rate(cpal::SampleRate(PREFERRED_TRANSCRIPTION_SAMPLE_RATE))
                );
            }
        }
    }

    device
        .default_input_config()
        .map_err(|error| format!("Could not read microphone configuration: {error}"))
}

pub(super) fn sample_format_label(sample_format: cpal::SampleFormat) -> String {
    format!("{sample_format:?}")
}
