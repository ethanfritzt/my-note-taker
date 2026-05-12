mod devices;
mod diagnostics;

use std::{
    fs::{self, File},
    io::{BufWriter, Read},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    sync::{mpsc, Arc, Mutex},
    thread::{self, JoinHandle},
    time::Instant,
};

use cpal::traits::{DeviceTrait, StreamTrait};
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use serde::Serialize;
use tauri::{AppHandle, Manager};
use uuid::Uuid;

pub use devices::InputDeviceInfo;
use devices::{sample_format_label, select_input_config, select_input_device};
pub use diagnostics::RecordingDiagnostics;
use diagnostics::{recording_warning, CaptureStats};

const MIX_SAMPLE_RATE: u32 = devices::PREFERRED_TRANSCRIPTION_SAMPLE_RATE;
const MIX_CHANNELS: u16 = 1;

type SharedWriter = Arc<Mutex<Option<WavWriter<BufWriter<File>>>>>;
type SharedCaptureStats = Arc<Mutex<CaptureStats>>;

#[derive(Clone, Default)]
pub struct RecordingState {
    active: Arc<Mutex<Option<ActiveRecording>>>,
}

struct ActiveRecording {
    meeting_id: String,
    path: PathBuf,
    mic_path: PathBuf,
    system_path: PathBuf,
    started_at: Instant,
    stop_tx: mpsc::Sender<()>,
    done_rx: mpsc::Receiver<Result<RecordingDiagnostics, String>>,
    thread: JoinHandle<()>,
    system_capture: Option<SystemOutputCapture>,
    system_start_warning: Option<String>,
}

struct SystemOutputCapture {
    stop: Arc<AtomicBool>,
    child: Child,
    done_rx: mpsc::Receiver<Result<CaptureStats, String>>,
    thread: JoinHandle<()>,
}

#[derive(Clone)]
struct RecordingStartup {
    device_name: String,
    sample_format: String,
    channels: u16,
    sample_rate: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartedRecording {
    pub audio_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoppedRecording {
    pub audio_path: String,
    pub duration_seconds: i64,
    pub diagnostics: RecordingDiagnostics,
}

pub fn list_input_devices() -> Result<Vec<InputDeviceInfo>, String> {
    devices::list_input_devices()
}

pub fn start_recording(
    app: &AppHandle,
    state: &RecordingState,
    meeting_id: &str,
    device_name: Option<String>,
) -> Result<StartedRecording, String> {
    let meeting_id = clean_meeting_id(meeting_id)?;

    let mut active = state
        .active
        .lock()
        .map_err(|_| "Recording state is unavailable".to_string())?;

    if active.is_some() {
        return Err("A recording is already in progress".to_string());
    }

    let recordings_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("Could not resolve app data directory: {error}"))?
        .join("recordings");

    fs::create_dir_all(&recordings_dir)
        .map_err(|error| format!("Could not create recordings directory: {error}"))?;

    let audio_path = recordings_dir.join(format!("{meeting_id}.wav"));
    let mic_path = recordings_dir.join(format!("{meeting_id}.mic.wav"));
    let system_path = recordings_dir.join(format!("{meeting_id}.system.wav"));
    let (ready_tx, ready_rx) = mpsc::channel();
    let (stop_tx, stop_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    let thread_path = mic_path.clone();
    let thread_device_name = clean_selected_device_name(device_name);
    let thread = thread::spawn(move || {
        run_recording_thread(thread_path, thread_device_name, ready_tx, stop_rx, done_tx);
    });

    let startup = ready_rx
        .recv()
        .map_err(|_| "Recording thread stopped before startup completed".to_string())??;

    eprintln!(
        "Recording started: device='{}', format={}, channels={}, sample_rate={}, path={}",
        startup.device_name,
        startup.sample_format,
        startup.channels,
        startup.sample_rate,
        audio_path.to_string_lossy()
    );

    let (system_capture, system_start_warning) = match start_system_output_capture(&system_path) {
        Ok(capture) => {
            eprintln!(
                "System output recording started: path={}",
                system_path.to_string_lossy()
            );
            (Some(capture), None)
        }
        Err(error) => {
            let warning =
                format!("System audio capture unavailable; recorded microphone only: {error}");
            eprintln!("{warning}");
            (None, Some(warning))
        }
    };

    *active = Some(ActiveRecording {
        meeting_id,
        path: audio_path.clone(),
        mic_path,
        system_path,
        started_at: Instant::now(),
        stop_tx,
        done_rx,
        thread,
        system_capture,
        system_start_warning,
    });

    Ok(StartedRecording {
        audio_path: audio_path.to_string_lossy().to_string(),
    })
}

pub fn stop_recording(
    state: &RecordingState,
    meeting_id: &str,
) -> Result<StoppedRecording, String> {
    let meeting_id = clean_meeting_id(meeting_id)?;

    let recording = state
        .active
        .lock()
        .map_err(|_| "Recording state is unavailable".to_string())?
        .take()
        .ok_or_else(|| "No recording is currently in progress".to_string())?;

    if recording.meeting_id != meeting_id {
        let active_meeting = recording.meeting_id.clone();
        state
            .active
            .lock()
            .map_err(|_| "Recording state is unavailable".to_string())?
            .replace(recording);
        return Err(format!(
            "Cannot stop meeting {meeting_id}; meeting {active_meeting} is recording"
        ));
    }

    recording
        .stop_tx
        .send(())
        .map_err(|_| "Could not stop recording thread".to_string())?;

    let mic_diagnostics = recording
        .done_rx
        .recv()
        .map_err(|_| "Recording thread stopped without finalizing the file".to_string())??;

    recording
        .thread
        .join()
        .map_err(|_| "Recording thread panicked".to_string())?;

    let (system_stats, system_warning) = match recording.system_capture {
        Some(capture) => match stop_system_output_capture(capture) {
            Ok(stats) => (Some(stats), None),
            Err(error) => (
                None,
                Some(format!(
                    "System audio capture could not be finalized; recorded microphone only: {error}"
                )),
            ),
        },
        None => (None, recording.system_start_warning),
    };

    let final_diagnostics = finalize_mixed_recording(
        &recording.path,
        &recording.mic_path,
        &recording.system_path,
        &mic_diagnostics,
        system_stats.as_ref(),
        system_warning,
        recording.started_at.elapsed().as_secs() as i64,
    )?;

    eprintln!(
        "Recording stopped: device='{}', samples={}, peak={}, bytes={}, warning={}",
        final_diagnostics.device_name,
        final_diagnostics.sample_count,
        final_diagnostics.peak_amplitude,
        final_diagnostics.file_size_bytes,
        final_diagnostics.warning.as_deref().unwrap_or("none")
    );

    Ok(StoppedRecording {
        audio_path: recording.path.to_string_lossy().to_string(),
        duration_seconds: recording.started_at.elapsed().as_secs() as i64,
        diagnostics: final_diagnostics,
    })
}

fn clean_meeting_id(meeting_id: &str) -> Result<String, String> {
    let meeting_id = meeting_id.trim();

    if meeting_id.is_empty() {
        return Err("Meeting id is required".to_string());
    }

    Uuid::parse_str(meeting_id)
        .map(|uuid| uuid.to_string())
        .map_err(|_| "Meeting id is invalid".to_string())
}

fn run_recording_thread(
    path: PathBuf,
    device_name: Option<String>,
    ready_tx: mpsc::Sender<Result<RecordingStartup, String>>,
    stop_rx: mpsc::Receiver<()>,
    done_tx: mpsc::Sender<Result<RecordingDiagnostics, String>>,
) {
    let startup = start_stream(&path, device_name.as_deref());

    match startup {
        Ok((stream, writer, stats, startup)) => {
            if ready_tx.send(Ok(startup.clone())).is_err() {
                let _ = done_tx.send(finalize_recording(&path, writer, stats, &startup, 0));
                return;
            }

            let started_at = Instant::now();
            let _ = stop_rx.recv();
            drop(stream);
            let duration_seconds = started_at.elapsed().as_secs() as i64;
            let _ = done_tx.send(finalize_recording(
                &path,
                writer,
                stats,
                &startup,
                duration_seconds,
            ));
        }
        Err(error) => {
            let _ = ready_tx.send(Err(error));
        }
    }
}

fn start_stream(
    path: &PathBuf,
    selected_device_name: Option<&str>,
) -> Result<
    (
        cpal::Stream,
        SharedWriter,
        SharedCaptureStats,
        RecordingStartup,
    ),
    String,
> {
    let host = cpal::default_host();
    let device = select_input_device(&host, selected_device_name)?;
    let device_name = device
        .name()
        .unwrap_or_else(|error| format!("Unknown input device ({error})"));
    let config = select_input_config(&device)?;
    let startup = RecordingStartup {
        device_name,
        sample_format: sample_format_label(config.sample_format()),
        channels: config.channels(),
        sample_rate: config.sample_rate().0,
    };

    let writer = create_writer(path, config.channels(), config.sample_rate().0)?;
    let stats = Arc::new(Mutex::new(CaptureStats::default()));
    let stream = build_stream(&device, &config, Arc::clone(&writer), Arc::clone(&stats))?;
    stream
        .play()
        .map_err(|error| format!("Could not start microphone recording: {error}"))?;

    Ok((stream, writer, stats, startup))
}

fn clean_selected_device_name(device_name: Option<String>) -> Option<String> {
    device_name
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
}

fn start_system_output_capture(path: &PathBuf) -> Result<SystemOutputCapture, String> {
    let default_sink = Command::new("pactl")
        .arg("get-default-sink")
        .output()
        .map_err(|error| format!("Could not run pactl: {error}"))?;

    if !default_sink.status.success() {
        return Err(format!(
            "Could not resolve default output sink: {}",
            String::from_utf8_lossy(&default_sink.stderr).trim()
        ));
    }

    let sink_name = String::from_utf8_lossy(&default_sink.stdout)
        .trim()
        .to_string();
    if sink_name.is_empty() {
        return Err("Default output sink was empty".to_string());
    }

    let monitor_source = format!("{sink_name}.monitor");
    let mut child = Command::new("parec")
        .arg("--raw")
        .arg("--format=s16le")
        .arg(format!("--rate={MIX_SAMPLE_RATE}"))
        .arg(format!("--channels={MIX_CHANNELS}"))
        .arg(format!("--device={monitor_source}"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not start system audio capture with parec: {error}"))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Could not read system audio capture output".to_string())?;
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop);
    let thread_path = path.clone();
    let (done_tx, done_rx) = mpsc::channel();

    let thread = thread::spawn(move || {
        let result = record_system_output_stream(stdout, thread_path, thread_stop);
        let _ = done_tx.send(result);
    });

    Ok(SystemOutputCapture {
        stop,
        child,
        done_rx,
        thread,
    })
}

fn stop_system_output_capture(mut capture: SystemOutputCapture) -> Result<CaptureStats, String> {
    capture.stop.store(true, Ordering::SeqCst);
    let _ = capture.child.kill();
    let _ = capture.child.wait();
    capture
        .thread
        .join()
        .map_err(|_| "System audio capture thread panicked".to_string())?;
    capture
        .done_rx
        .recv()
        .map_err(|_| "System audio capture stopped without finalizing".to_string())?
}

fn record_system_output_stream(
    mut stdout: impl Read,
    path: PathBuf,
    stop: Arc<AtomicBool>,
) -> Result<CaptureStats, String> {
    let mut writer = create_wav_writer(&path, MIX_CHANNELS, MIX_SAMPLE_RATE)?;
    let mut stats = CaptureStats::default();
    let mut buffer = [0_u8; 4096];

    loop {
        match stdout.read(&mut buffer) {
            Ok(0) => break,
            Ok(bytes_read) => {
                for chunk in buffer[..bytes_read].chunks_exact(2) {
                    let sample = i16::from_le_bytes([chunk[0], chunk[1]]);
                    writer
                        .write_sample(sample)
                        .map_err(|error| format!("Could not write system audio sample: {error}"))?;
                    stats.sample_count += 1;
                    stats.peak_amplitude = stats.peak_amplitude.max(sample.saturating_abs());
                }

                if stop.load(Ordering::SeqCst) {
                    break;
                }
            }
            Err(error) => return Err(format!("Could not read system audio stream: {error}")),
        }
    }

    writer
        .finalize()
        .map_err(|error| format!("Could not finalize system audio recording: {error}"))?;

    Ok(stats)
}

fn finalize_mixed_recording(
    final_path: &PathBuf,
    mic_path: &PathBuf,
    system_path: &PathBuf,
    mic_diagnostics: &RecordingDiagnostics,
    system_stats: Option<&CaptureStats>,
    system_warning: Option<String>,
    duration_seconds: i64,
) -> Result<RecordingDiagnostics, String> {
    let mic_audio = read_wav_as_mono_i16(mic_path)?;
    let system_audio = match system_stats {
        Some(stats) if stats.sample_count > 0 => match read_wav_as_mono_i16(system_path) {
            Ok(audio) if !audio.samples.is_empty() => Some(audio),
            Ok(_) => None,
            Err(error) => {
                eprintln!(
                    "System audio capture could not be mixed; using microphone only: {error}"
                );
                None
            }
        },
        _ => None,
    };

    let mic_samples = resample_linear(&mic_audio.samples, mic_audio.sample_rate, MIX_SAMPLE_RATE);
    let system_samples = system_audio
        .as_ref()
        .map(|audio| resample_linear(&audio.samples, audio.sample_rate, MIX_SAMPLE_RATE))
        .unwrap_or_default();
    let mixed_samples = mix_samples(&mic_samples, &system_samples);

    write_mono_wav(final_path, &mixed_samples, MIX_SAMPLE_RATE)?;
    let _ = fs::remove_file(mic_path);
    let _ = fs::remove_file(system_path);

    let mut stats = CaptureStats::default();
    for sample in &mixed_samples {
        stats.sample_count += 1;
        stats.peak_amplitude = stats.peak_amplitude.max(sample.saturating_abs());
    }

    let file_size_bytes = fs::metadata(final_path)
        .map(|metadata| metadata.len())
        .unwrap_or(0);
    let mut warnings = Vec::new();
    if let Some(warning) = recording_warning(&stats, file_size_bytes) {
        warnings.push(warning);
    }
    if mic_diagnostics.warning.is_some() {
        warnings.push("Microphone capture appeared silent or incomplete.".to_string());
    }
    if let Some(warning) = system_warning {
        warnings.push(warning);
    } else if system_audio.is_none() {
        warnings.push(
            "No system output audio was captured; recording contains microphone only.".to_string(),
        );
    } else if let Some(stats) = system_stats {
        if stats.peak_amplitude <= diagnostics::SILENCE_PEAK_THRESHOLD {
            warnings.push("System output audio appeared silent.".to_string());
        }
    }

    Ok(RecordingDiagnostics {
        audio_path: final_path.to_string_lossy().to_string(),
        device_name: "microphone + system output".to_string(),
        sample_format: "I16".to_string(),
        channels: MIX_CHANNELS,
        sample_rate: MIX_SAMPLE_RATE,
        sample_count: stats.sample_count,
        peak_amplitude: stats.peak_amplitude,
        file_size_bytes,
        duration_seconds,
        warning: if warnings.is_empty() {
            None
        } else {
            Some(warnings.join(" "))
        },
    })
}

struct MonoAudio {
    sample_rate: u32,
    samples: Vec<i16>,
}

fn read_wav_as_mono_i16(path: &PathBuf) -> Result<MonoAudio, String> {
    let mut reader = WavReader::open(path)
        .map_err(|error| format!("Could not read recording for mixing: {error}"))?;
    let spec = reader.spec();

    if spec.sample_format != SampleFormat::Int || spec.bits_per_sample != 16 {
        return Err(format!(
            "Recording mix requires 16-bit PCM WAV; found {:?} with {} bits per sample",
            spec.sample_format, spec.bits_per_sample
        ));
    }

    let channels = spec.channels.max(1) as usize;
    let raw_samples = reader
        .samples::<i16>()
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Could not read recording samples for mixing: {error}"))?;
    let mut samples = Vec::with_capacity(raw_samples.len() / channels.max(1));

    for frame in raw_samples.chunks(channels) {
        let sum: i32 = frame.iter().map(|sample| *sample as i32).sum();
        samples.push((sum / frame.len() as i32).clamp(i16::MIN as i32, i16::MAX as i32) as i16);
    }

    Ok(MonoAudio {
        sample_rate: spec.sample_rate,
        samples,
    })
}

fn resample_linear(samples: &[i16], input_rate: u32, output_rate: u32) -> Vec<i16> {
    if samples.is_empty() || input_rate == 0 || output_rate == 0 {
        return Vec::new();
    }

    if input_rate == output_rate {
        return samples.to_vec();
    }

    let output_len =
        (samples.len() as u64 * output_rate as u64 / input_rate as u64).max(1) as usize;
    let mut output = Vec::with_capacity(output_len);

    for index in 0..output_len {
        let source_position = index as f64 * input_rate as f64 / output_rate as f64;
        let left_index = source_position.floor() as usize;
        let right_index = (left_index + 1).min(samples.len() - 1);
        let fraction = source_position - left_index as f64;
        let left = samples[left_index] as f64;
        let right = samples[right_index] as f64;
        output.push((left + (right - left) * fraction).round() as i16);
    }

    output
}

fn mix_samples(mic_samples: &[i16], system_samples: &[i16]) -> Vec<i16> {
    let sample_count = mic_samples.len().max(system_samples.len());
    let mut mixed = Vec::with_capacity(sample_count);

    for index in 0..sample_count {
        let mic = mic_samples.get(index).copied().unwrap_or(0) as i32;
        let system = system_samples.get(index).copied().unwrap_or(0) as i32;
        let sample = if mic == 0 {
            system
        } else if system == 0 {
            mic
        } else {
            (mic + system) / 2
        };
        mixed.push(sample.clamp(i16::MIN as i32, i16::MAX as i32) as i16);
    }

    mixed
}

fn write_mono_wav(path: &PathBuf, samples: &[i16], sample_rate: u32) -> Result<(), String> {
    let mut writer = create_wav_writer(path, MIX_CHANNELS, sample_rate)?;

    for sample in samples {
        writer
            .write_sample(*sample)
            .map_err(|error| format!("Could not write mixed recording sample: {error}"))?;
    }

    writer
        .finalize()
        .map_err(|error| format!("Could not finalize mixed recording: {error}"))
}

fn finalize_recording(
    path: &PathBuf,
    writer: SharedWriter,
    stats: SharedCaptureStats,
    startup: &RecordingStartup,
    duration_seconds: i64,
) -> Result<RecordingDiagnostics, String> {
    let mut writer = writer
        .lock()
        .map_err(|_| "Recording writer is unavailable".to_string())?;

    if let Some(writer) = writer.take() {
        writer
            .finalize()
            .map_err(|error| format!("Could not finalize recording: {error}"))?;
    }

    let stats = stats
        .lock()
        .map_err(|_| "Recording capture stats are unavailable".to_string())?;
    let file_size_bytes = fs::metadata(path)
        .map(|metadata| metadata.len())
        .unwrap_or(0);
    let warning = recording_warning(&stats, file_size_bytes);

    if let Some(error) = &stats.write_error {
        return Err(format!("Could not write recording samples: {error}"));
    }

    Ok(RecordingDiagnostics {
        audio_path: path.to_string_lossy().to_string(),
        device_name: startup.device_name.clone(),
        sample_format: startup.sample_format.clone(),
        channels: startup.channels,
        sample_rate: startup.sample_rate,
        sample_count: stats.sample_count,
        peak_amplitude: stats.peak_amplitude,
        file_size_bytes,
        duration_seconds,
        warning,
    })
}

fn create_writer(path: &PathBuf, channels: u16, sample_rate: u32) -> Result<SharedWriter, String> {
    Ok(Arc::new(Mutex::new(Some(create_wav_writer(
        path,
        channels,
        sample_rate,
    )?))))
}

fn create_wav_writer(
    path: &PathBuf,
    channels: u16,
    sample_rate: u32,
) -> Result<WavWriter<BufWriter<File>>, String> {
    let spec = WavSpec {
        channels,
        sample_rate,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };

    let writer = WavWriter::create(path, spec)
        .map_err(|error| format!("Could not create recording file: {error}"))?;

    Ok(writer)
}

fn build_stream(
    device: &cpal::Device,
    config: &cpal::SupportedStreamConfig,
    writer: SharedWriter,
    stats: SharedCaptureStats,
) -> Result<cpal::Stream, String> {
    let stream_config = config.clone().into();
    let error_callback = |error| eprintln!("Audio input stream error: {error}");

    match config.sample_format() {
        cpal::SampleFormat::I16 => device.build_input_stream(
            &stream_config,
            move |data: &[i16], _| write_i16_samples(data, &writer, &stats),
            error_callback,
            None,
        ),
        cpal::SampleFormat::U16 => device.build_input_stream(
            &stream_config,
            move |data: &[u16], _| write_u16_samples(data, &writer, &stats),
            error_callback,
            None,
        ),
        cpal::SampleFormat::U8 => device.build_input_stream(
            &stream_config,
            move |data: &[u8], _| write_u8_samples(data, &writer, &stats),
            error_callback,
            None,
        ),
        cpal::SampleFormat::F32 => device.build_input_stream(
            &stream_config,
            move |data: &[f32], _| write_f32_samples(data, &writer, &stats),
            error_callback,
            None,
        ),
        sample_format => {
            return Err(format!(
                "Unsupported microphone sample format: {sample_format:?}"
            ))
        }
    }
    .map_err(|error| format!("Could not build microphone input stream: {error}"))
}

fn write_i16_samples(samples: &[i16], writer: &SharedWriter, stats: &SharedCaptureStats) {
    if let Ok(mut guard) = writer.lock() {
        if let Some(writer) = guard.as_mut() {
            for sample in samples {
                write_sample(writer, *sample, stats);
            }
        }
    }
}

fn write_u16_samples(samples: &[u16], writer: &SharedWriter, stats: &SharedCaptureStats) {
    if let Ok(mut guard) = writer.lock() {
        if let Some(writer) = guard.as_mut() {
            for sample in samples {
                let centered = *sample as i32 - i16::MAX as i32 - 1;
                let sample = centered.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
                write_sample(writer, sample, stats);
            }
        }
    }
}

fn write_u8_samples(samples: &[u8], writer: &SharedWriter, stats: &SharedCaptureStats) {
    if let Ok(mut guard) = writer.lock() {
        if let Some(writer) = guard.as_mut() {
            for sample in samples {
                let centered = *sample as i32 - 128;
                let sample = (centered * 256).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
                write_sample(writer, sample, stats);
            }
        }
    }
}

fn write_f32_samples(samples: &[f32], writer: &SharedWriter, stats: &SharedCaptureStats) {
    if let Ok(mut guard) = writer.lock() {
        if let Some(writer) = guard.as_mut() {
            for sample in samples {
                let scaled = (sample.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
                write_sample(writer, scaled, stats);
            }
        }
    }
}

fn write_sample(writer: &mut WavWriter<BufWriter<File>>, sample: i16, stats: &SharedCaptureStats) {
    let write_result = writer.write_sample(sample);

    if let Ok(mut stats) = stats.lock() {
        stats.sample_count += 1;
        stats.peak_amplitude = stats.peak_amplitude.max(sample.saturating_abs());

        if let Err(error) = write_result {
            stats.write_error.get_or_insert_with(|| error.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_recording_rejects_empty_meeting_id() {
        let state = RecordingState::default();

        let error = match stop_recording(&state, "  ") {
            Ok(_) => panic!("empty meeting id should fail"),
            Err(error) => error,
        };

        assert_eq!(error, "Meeting id is required");
    }

    #[test]
    fn stop_recording_without_active_recording_returns_error() {
        let state = RecordingState::default();

        let error = match stop_recording(&state, "00000000-0000-0000-0000-000000000001") {
            Ok(_) => panic!("missing recording should fail"),
            Err(error) => error,
        };

        assert_eq!(error, "No recording is currently in progress");
    }

    #[test]
    fn clean_meeting_id_rejects_non_uuid_values() {
        let error = clean_meeting_id("../outside").expect_err("path-like id should fail");

        assert_eq!(error, "Meeting id is invalid");
    }

    #[test]
    fn clean_selected_device_name_trims_empty_values() {
        assert_eq!(clean_selected_device_name(None), None);
        assert_eq!(clean_selected_device_name(Some("   ".to_string())), None);
        assert_eq!(
            clean_selected_device_name(Some("  pipewire  ".to_string())).as_deref(),
            Some("pipewire")
        );
    }
}
