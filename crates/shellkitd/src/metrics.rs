//! Métricas de apresentação DRM para M4 (SPEC 6.3, ROADMAP M4).
//!
//! Mede:
//! - Jitter vs vblank (p50, p95, p99)
//! - Frames perdidos em 60s
//! - Offset cursor-titlebar em arraste rápido
//! - Latência input→present e commit→present
//! - Suporte a 1 e 2 saídas

use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Amostra de jitter: diferença entre horário previsto do vblank e horário real do present.
#[derive(Debug, Clone, Copy)]
pub struct JitterSample {
    pub target_vblank_ns: u64,
    pub actual_present_ns: u64,
}

impl JitterSample {
    pub fn jitter_ms(&self) -> f64 {
        let diff_ns = self.actual_present_ns as i128 - self.target_vblank_ns as i128;
        diff_ns as f64 / 1_000_000.0
    }
}

/// Amostra de latência input→present.
#[derive(Debug, Clone, Copy)]
pub struct LatencySample {
    pub input_ns: u64,
    pub present_ns: u64,
}

impl LatencySample {
    pub fn latency_ms(&self) -> f64 {
        (self.present_ns as i128 - self.input_ns as i128) as f64 / 1_000_000.0
    }
}

/// Amostra de latência commit→present.
#[derive(Debug, Clone, Copy)]
pub struct CommitLatencySample {
    pub commit_ns: u64,
    pub present_ns: u64,
}

impl CommitLatencySample {
    pub fn latency_ms(&self) -> f64 {
        (self.present_ns as i128 - self.commit_ns as i128) as f64 / 1_000_000.0
    }
}

/// Amostra de offset cursor-titlebar durante arraste.
#[derive(Debug, Clone, Copy)]
pub struct DragOffsetSample {
    pub expected_titlebar_x: f64,
    pub expected_titlebar_y: f64,
    pub actual_titlebar_x: f64,
    pub actual_titlebar_y: f64,
}

impl DragOffsetSample {
    pub fn offset_px(&self) -> f64 {
        let dx = self.actual_titlebar_x - self.expected_titlebar_x;
        let dy = self.actual_titlebar_y - self.expected_titlebar_y;
        (dx * dx + dy * dy).sqrt()
    }
}

/// Percentis calculados.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Percentiles {
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
}

impl Percentiles {
    fn from_sorted(values: &[f64]) -> Self {
        if values.is_empty() {
            return Self {
                p50: f64::NAN,
                p95: f64::NAN,
                p99: f64::NAN,
            };
        }
        let p50 = percentile(values, 0.50);
        let p95 = percentile(values, 0.95);
        let p99 = percentile(values, 0.99);
        Self { p50, p95, p99 }
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    let len = sorted.len();
    if len == 0 {
        return f64::NAN;
    }
    let idx = ((len as f64 - 1.0) * p).round() as usize;
    sorted[idx.min(len - 1)]
}

/// Coletor de métricas por saída.
#[derive(Debug)]
pub struct OutputMetrics {
    pub output_id: u32,
    pub jitter_samples: Vec<JitterSample>,
    pub latency_samples: Vec<LatencySample>,
    pub commit_latency_samples: Vec<CommitLatencySample>,
    pub drag_offset_samples: Vec<DragOffsetSample>,
    pub frames_submitted: u64,
    pub frames_presented: u64,
    /// Lacunas da sequência DRM, quando o driver a fornece.
    pub frames_lost: u64,
    /// Intervalos de refresh sem page-flip, calculados sempre pelos timestamps.
    pub timestamp_frames_lost: u64,
    pub last_vblank_ns: Option<u64>,
    pub last_sequence: Option<u32>,
    pub drm_sequence_valid: Option<bool>,
    pub vblank_interval_ns: u64,
}

impl OutputMetrics {
    pub fn new(output_id: u32, vblank_interval_ns: u64) -> Self {
        Self {
            output_id,
            jitter_samples: Vec::new(),
            latency_samples: Vec::new(),
            commit_latency_samples: Vec::new(),
            drag_offset_samples: Vec::new(),
            frames_submitted: 0,
            frames_presented: 0,
            frames_lost: 0,
            timestamp_frames_lost: 0,
            last_vblank_ns: None,
            last_sequence: None,
            drm_sequence_valid: None,
            vblank_interval_ns,
        }
    }

    pub fn record_submit(&mut self) {
        self.frames_submitted += 1;
    }

    pub fn record_present(&mut self, target_vblank_ns: u64, actual_present_ns: u64) {
        self.jitter_samples.push(JitterSample {
            target_vblank_ns,
            actual_present_ns,
        });
        self.frames_presented += 1;

        self.last_vblank_ns = Some(actual_present_ns);
    }

    pub fn record_drm_present(&mut self, actual_vblank_ns: u64, sequence: u32) {
        let timestamp_delta = self.last_vblank_ns.map(|last_vblank_ns| {
            if self.vblank_interval_ns == 0 {
                1
            } else {
                actual_vblank_ns
                    .saturating_sub(last_vblank_ns)
                    .saturating_add(self.vblank_interval_ns / 2)
                    .checked_div(self.vblank_interval_ns)
                    .unwrap_or(1)
                    .max(1)
            }
        });
        if let Some(delta) = timestamp_delta {
            self.timestamp_frames_lost += delta.saturating_sub(1);
        }

        let mut sequence_delta = None;
        if sequence == 0 {
            // O driver entregou sequência indisponível. A saída usa a contagem
            // independente por timestamps, mantendo a origem explícita.
            self.drm_sequence_valid = Some(false);
            self.last_sequence = None;
        } else if self.drm_sequence_valid != Some(false) {
            let delta = self
                .last_sequence
                .map(|last| sequence.wrapping_sub(last).max(1))
                .unwrap_or(1);
            if self.last_sequence.is_some() {
                self.frames_lost += u64::from(delta.saturating_sub(1));
            }
            self.drm_sequence_valid = Some(true);
            self.last_sequence = Some(sequence);
            sequence_delta = Some(u64::from(delta));
        }

        if let Some(last_vblank_ns) = self.last_vblank_ns {
            // Jitter de scanout: distância entre este page flip e a grade de
            // vblanks derivada do flip anterior e do refresh real do modo KMS.
            // Sem sequência do driver, usa somente timestamps/refresh.
            let cadence_delta = sequence_delta.or(timestamp_delta).unwrap_or(1);
            let target_vblank_ns = last_vblank_ns
                .saturating_add(self.vblank_interval_ns.saturating_mul(cadence_delta));
            self.record_present(target_vblank_ns, actual_vblank_ns);
        } else {
            // O primeiro flip só estabelece a fase; não inventa jitter zero.
            self.frames_presented += 1;
            self.last_vblank_ns = Some(actual_vblank_ns);
        }
    }

    pub fn record_input_latency(&mut self, input_ns: u64, present_ns: u64) {
        self.latency_samples.push(LatencySample {
            input_ns,
            present_ns,
        });
    }

    pub fn record_commit_latency(&mut self, commit_ns: u64, present_ns: u64) {
        self.commit_latency_samples.push(CommitLatencySample {
            commit_ns,
            present_ns,
        });
    }

    pub fn record_drag_offset(&mut self, sample: DragOffsetSample) {
        self.drag_offset_samples.push(sample);
    }

    pub fn jitter_percentiles(&self) -> Percentiles {
        let mut values: Vec<f64> = self.jitter_samples.iter().map(|s| s.jitter_ms()).collect();
        values.sort_by(f64::total_cmp);
        Percentiles::from_sorted(&values)
    }

    pub fn input_latency_percentiles(&self) -> Percentiles {
        let mut values: Vec<f64> = self
            .latency_samples
            .iter()
            .map(|s| s.latency_ms())
            .collect();
        values.sort_by(f64::total_cmp);
        Percentiles::from_sorted(&values)
    }

    pub fn commit_latency_percentiles(&self) -> Percentiles {
        let mut values: Vec<f64> = self
            .commit_latency_samples
            .iter()
            .map(|s| s.latency_ms())
            .collect();
        values.sort_by(f64::total_cmp);
        Percentiles::from_sorted(&values)
    }

    pub fn drag_offset_percentiles(&self) -> Percentiles {
        let mut values: Vec<f64> = self
            .drag_offset_samples
            .iter()
            .map(|s| s.offset_px())
            .collect();
        values.sort_by(f64::total_cmp);
        Percentiles::from_sorted(&values)
    }

    fn frames_lost_source(&self) -> &'static str {
        match self.drm_sequence_valid {
            Some(true) => "drm_sequence",
            Some(false) => "vblank_timestamp_count",
            None => "none",
        }
    }

    fn reported_frames_lost(&self) -> Option<u64> {
        match self.drm_sequence_valid {
            Some(true) => Some(self.frames_lost),
            Some(false) => Some(self.timestamp_frames_lost),
            None => None,
        }
    }

    pub fn to_json(&self) -> serde_json::Value {
        let jitter = self.jitter_percentiles();
        let input_lat = self.input_latency_percentiles();
        let commit_lat = self.commit_latency_percentiles();
        let drag_off = self.drag_offset_percentiles();
        let frames_lost = self.reported_frames_lost();
        let frames_lost_source = self.frames_lost_source();
        let jitter_source = match self.drm_sequence_valid {
            Some(true) => "drm_sequence",
            Some(false) => "vblank_timestamps",
            None => "none",
        };

        serde_json::json!({
            "output_id": self.output_id,
            "frames_submitted": self.frames_submitted,
            "frames_presented": self.frames_presented,
            "frames_lost": frames_lost,
            "frames_lost_source": frames_lost_source,
            "drm_sequence_valid": self.drm_sequence_valid,
            "jitter_source": jitter_source,
            "jitter_ms": { "p50": jitter.p50, "p95": jitter.p95, "p99": jitter.p99 },
            "input_to_present_ms": { "p50": input_lat.p50, "p95": input_lat.p95, "p99": input_lat.p99 },
            "commit_to_present_ms": { "p50": commit_lat.p50, "p95": commit_lat.p95, "p99": commit_lat.p99 },
            "drag_offset_px": { "p50": drag_off.p50, "p95": drag_off.p95, "p99": drag_off.p99 },
            "sample_counts": {
                "jitter": self.jitter_samples.len(),
                "input_latency": self.latency_samples.len(),
                "commit_latency": self.commit_latency_samples.len(),
                "drag_offset": self.drag_offset_samples.len(),
            }
        })
    }
}

/// Agregador global de métricas (múltiplas saídas).
#[derive(Debug, Default)]
pub struct MetricsCollector {
    outputs: Mutex<HashMap<u32, OutputMetrics>>,
    vblank_interval_ns: u64,
    start_ns: AtomicU64,
}

use std::collections::HashMap;

impl MetricsCollector {
    pub fn new(vblank_interval_ns: u64) -> Self {
        Self {
            outputs: Mutex::new(HashMap::new()),
            vblank_interval_ns,
            start_ns: AtomicU64::new(current_time_ns()),
        }
    }

    pub fn begin_measurement(&self) {
        self.start_ns.store(current_time_ns(), Ordering::Relaxed);
    }

    pub fn ensure_output(&self, output_id: u32) {
        let mut outputs = self.outputs.lock().unwrap();
        outputs
            .entry(output_id)
            .or_insert_with(|| OutputMetrics::new(output_id, self.vblank_interval_ns));
    }

    pub fn set_output_interval(&self, output_id: u32, interval_ns: u64) {
        self.ensure_output(output_id);
        self.outputs
            .lock()
            .unwrap()
            .get_mut(&output_id)
            .unwrap()
            .vblank_interval_ns = interval_ns;
    }

    pub fn record_submit(&self, output_id: u32) {
        self.ensure_output(output_id);
        self.outputs
            .lock()
            .unwrap()
            .get_mut(&output_id)
            .unwrap()
            .record_submit();
    }

    pub fn record_drm_present(&self, output_id: u32, actual_vblank_ns: u64, sequence: u32) {
        self.ensure_output(output_id);
        self.outputs
            .lock()
            .unwrap()
            .get_mut(&output_id)
            .unwrap()
            .record_drm_present(actual_vblank_ns, sequence);
    }

    pub fn record_input_latency(&self, output_id: u32, input_ns: u64, present_ns: u64) {
        self.ensure_output(output_id);
        self.outputs
            .lock()
            .unwrap()
            .get_mut(&output_id)
            .unwrap()
            .record_input_latency(input_ns, present_ns);
    }

    pub fn record_commit_latency(&self, output_id: u32, commit_ns: u64, present_ns: u64) {
        self.ensure_output(output_id);
        self.outputs
            .lock()
            .unwrap()
            .get_mut(&output_id)
            .unwrap()
            .record_commit_latency(commit_ns, present_ns);
    }

    pub fn record_drag_offset(&self, output_id: u32, sample: DragOffsetSample) {
        self.ensure_output(output_id);
        self.outputs
            .lock()
            .unwrap()
            .get_mut(&output_id)
            .unwrap()
            .record_drag_offset(sample);
    }

    pub fn to_json(&self) -> serde_json::Value {
        let outputs = self.outputs.lock().unwrap();
        let mut entries = outputs.iter().collect::<Vec<_>>();
        entries.sort_by_key(|(id, _)| **id);
        let arr = entries
            .into_iter()
            .map(|(_, metrics)| metrics.to_json())
            .collect::<Vec<_>>();
        let start_ns = self.start_ns.load(Ordering::Relaxed);
        let end_ns = current_time_ns();
        serde_json::json!({
            "start_ns": start_ns,
            "end_ns": end_ns,
            "duration_s": end_ns.saturating_sub(start_ns) as f64 / 1e9,
            "vblank_interval_ns": self.vblank_interval_ns,
            "outputs": arr,
        })
    }

    pub fn log_summary(&self) {
        let outputs = self.outputs.lock().unwrap();
        for (id, metrics) in outputs.iter() {
            let jitter = metrics.jitter_percentiles();
            let input_lat = metrics.input_latency_percentiles();
            let commit_lat = metrics.commit_latency_percentiles();
            let drag_off = metrics.drag_offset_percentiles();
            let (lost, jitter_source) = match metrics.drm_sequence_valid {
                Some(true) => (
                    format!("{} (drm_sequence)", metrics.frames_lost),
                    "drm_sequence",
                ),
                Some(false) => (
                    format!("{} (vblank_timestamp_count)", metrics.timestamp_frames_lost),
                    "vblank_timestamps",
                ),
                None => ("no-data".to_owned(), "none"),
            };

            println!(
                "[metrics] Output {}: frames={} lost={} jitter_source={} jitter(p50/p95/p99)={:.2}/{:.2}/{:.2}ms input(p95)={:.2}ms commit(p95)={:.2}ms drag(p95)={:.2}px",
                id,
                metrics.frames_presented,
                lost,
                jitter_source,
                jitter.p50,
                jitter.p95,
                jitter.p99,
                input_lat.p95,
                commit_lat.p95,
                drag_off.p95
            );
            let _ = std::io::stdout().flush();
        }
    }
}

fn current_time_ns() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_basic() {
        let vals = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let p = Percentiles::from_sorted(&vals);
        assert!((p.p50 - 3.0).abs() < 0.01);
        assert!((p.p95 - 5.0).abs() < 0.01);
        assert!((p.p99 - 5.0).abs() < 0.01);
    }

    #[test]
    fn jitter_sample_calculation() {
        // 1ms = 1_000_000 ns
        let s = JitterSample {
            target_vblank_ns: 1_000_000,
            actual_present_ns: 2_000_000,
        };
        assert!((s.jitter_ms() - 1.0).abs() < 0.01);
    }

    #[test]
    fn drm_jitter_uses_real_vblank_cadence() {
        let mut metrics = OutputMetrics::new(0, 10_000_000);
        metrics.record_drm_present(1_000_000_000, 40);
        assert_eq!(metrics.frames_presented, 1);
        assert_eq!(metrics.jitter_samples.len(), 0);

        metrics.record_drm_present(1_012_000_000, 41);
        assert_eq!(metrics.frames_presented, 2);
        assert_eq!(metrics.frames_lost, 0);
        assert_eq!(metrics.jitter_samples.len(), 1);
        assert!((metrics.jitter_samples[0].jitter_ms() - 2.0).abs() < 0.001);
    }

    #[test]
    fn drm_sequence_gap_counts_loss_once() {
        let mut metrics = OutputMetrics::new(0, 10_000_000);
        metrics.record_drm_present(1_000_000_000, 40);
        metrics.record_drm_present(1_030_000_000, 43);
        assert_eq!(metrics.frames_presented, 2);
        assert_eq!(metrics.frames_lost, 2);
        assert_eq!(metrics.drm_sequence_valid, Some(true));
        assert_eq!(metrics.jitter_samples.len(), 1);
        assert!(metrics.jitter_samples[0].jitter_ms().abs() < 0.001);
        let json = metrics.to_json();
        assert_eq!(json["frames_lost"], 2);
        assert_eq!(json["frames_lost_source"], "drm_sequence");
        assert_eq!(json["drm_sequence_valid"], true);
        assert_eq!(json["jitter_source"], "drm_sequence");
    }

    #[test]
    fn drm_zero_sequence_counts_missed_vblanks_by_timestamps() {
        let mut metrics = OutputMetrics::new(0, 10_000_000);
        metrics.record_drm_present(1_000_000_000, 0);
        metrics.record_drm_present(1_030_000_000, 0);
        assert_eq!(metrics.frames_presented, 2);
        assert_eq!(metrics.drm_sequence_valid, Some(false));
        assert_eq!(metrics.last_sequence, None);
        assert_eq!(metrics.timestamp_frames_lost, 2);
        assert_eq!(metrics.jitter_samples.len(), 1);
        assert!(metrics.jitter_samples[0].jitter_ms().abs() < 0.001);
        let json = metrics.to_json();
        assert_eq!(json["frames_lost"], 2);
        assert_eq!(json["frames_lost_source"], "vblank_timestamp_count");
        assert_eq!(json["drm_sequence_valid"], false);
        assert_eq!(json["jitter_source"], "vblank_timestamps");
    }

    #[test]
    fn drm_zero_sequence_invalidates_previously_counted_losses() {
        let mut metrics = OutputMetrics::new(0, 10_000_000);
        metrics.record_drm_present(1_000_000_000, 40);
        metrics.record_drm_present(1_030_000_000, 43);
        assert_eq!(metrics.frames_lost, 2);

        metrics.record_drm_present(1_040_000_000, 0);
        metrics.record_drm_present(1_060_000_000, 44);
        let json = metrics.to_json();
        assert_eq!(metrics.timestamp_frames_lost, 3);
        assert_eq!(json["frames_lost"], 3);
        assert_eq!(json["frames_lost_source"], "vblank_timestamp_count");
        assert_eq!(json["drm_sequence_valid"], false);
        assert_eq!(json["jitter_source"], "vblank_timestamps");
        assert_eq!(metrics.last_sequence, None);
    }

    #[test]
    fn drm_sequence_wrap_counts_real_gap() {
        let mut metrics = OutputMetrics::new(0, 10_000_000);
        metrics.record_drm_present(1_000_000_000, u32::MAX - 1);
        metrics.record_drm_present(1_030_000_000, 1);
        assert_eq!(metrics.frames_lost, 2);
        let json = metrics.to_json();
        assert_eq!(json["frames_lost"], 2);
        assert_eq!(json["frames_lost_source"], "drm_sequence");
        assert_eq!(json["drm_sequence_valid"], true);
    }
}
