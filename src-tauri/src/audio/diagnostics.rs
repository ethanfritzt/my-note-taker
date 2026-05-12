use serde::Serialize;

pub(super) const SILENCE_PEAK_THRESHOLD: i16 = 64;

#[derive(Default)]
pub(super) struct CaptureStats {
    pub sample_count: u64,
    pub peak_amplitude: i16,
    pub write_error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingDiagnostics {
    pub audio_path: String,
    pub device_name: String,
    pub sample_format: String,
    pub channels: u16,
    pub sample_rate: u32,
    pub sample_count: u64,
    pub peak_amplitude: i16,
    pub file_size_bytes: u64,
    pub duration_seconds: i64,
    pub warning: Option<String>,
}

pub(super) fn recording_warning(stats: &CaptureStats, file_size_bytes: u64) -> Option<String> {
    if stats.sample_count == 0 || file_size_bytes <= 44 {
        return Some(
            "No microphone samples were captured. The selected input may be wrong or muted."
                .to_string(),
        );
    }

    if stats.peak_amplitude <= SILENCE_PEAK_THRESHOLD {
        return Some(format!(
            "Recording appears silent. Peak amplitude was {}, which usually means the microphone source is muted or not routed to this app.",
            stats.peak_amplitude
        ));
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_warning_reports_empty_capture() {
        let stats = CaptureStats::default();

        let warning = recording_warning(&stats, 44).expect("empty recording should warn");

        assert!(warning.contains("No microphone samples"));
    }

    #[test]
    fn recording_warning_reports_silent_capture() {
        let stats = CaptureStats {
            sample_count: 1024,
            peak_amplitude: SILENCE_PEAK_THRESHOLD,
            write_error: None,
        };

        let warning = recording_warning(&stats, 4096).expect("silent recording should warn");

        assert!(warning.contains("appears silent"));
    }

    #[test]
    fn recording_warning_accepts_audible_capture() {
        let stats = CaptureStats {
            sample_count: 1024,
            peak_amplitude: SILENCE_PEAK_THRESHOLD + 1,
            write_error: None,
        };

        assert!(recording_warning(&stats, 4096).is_none());
    }
}
