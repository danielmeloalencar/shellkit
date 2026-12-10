//! Métricas de apresentação DRM para M4 (SPEC 6.3, ROADMAP M4).
//!
//! Mede:
//! - Jitter vs vblank (p50, p95, p99)
//! - Frames perdidos em 60s
//! - Offset cursor-titlebar em arraste rápido
//! - Latência input→present e commit→present
//! - Suporte a 1 e 2 saídas

use std::collections::VecDeque;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Amostra de jitter: diferença entre horário previsto do vblank e horário real do present.
#[derive(Debug, Clone, Copy)]
pub struct JitterSample {
    pub target_vblank_ns: u64,
    pub actual_present_ns: u64,
    pub output_id: u32,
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
    pub output_id: u32,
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
    pub output_id: u32,
}

impl CommitLatencySample {
    pub fn latency_ms(&self) -> f64 {
        (self.present_ns as i128 - self.commit_ns as i128) as f64 / 1_000_000.0
    }
}

/// Amostra de offset cursor-titlebar durante arraste.
#[derive(Debug, Clone, Copy)]
pub struct DragOffsetSample {
    pub cursor_x: f64,
    pub cursor_y: f64,
    pub titlebar_x: f64,
    pub titlebar_y: f64,
    pub output_id: u32,
}

impl DragOffsetSample {
    pub fn offset_px(&self) -> f64 {
        let dx = self.cursor_x - self.titlebar_x;
        let dy = self.cursor_y - self.titlebar_y;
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
            return Self { p50: f64::NAN, p95: f64::NAN, p99: f64::NAN };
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
    pub frames_presented: u64,
    pub frames_lost: u64,
    pub last_vblank_ns: Option<u64>,
    pub vblank_interval_ns: u64, // ~16.67ms para 60Hz
}

impl OutputMetrics {
    pub fn new(output_id: u32, vblank_interval_ns: u64) -> Self {
        Self {
            output_id,
            jitter_samples: Vec::new(),
            latency_samples: Vec::new(),
            commit_latency_samples: Vec::new(),
            drag_offset_samples: Vec::new(),
            frames_presented: 0,
            frames_lost: 0,
            last_vblank_ns: None,
            vblank_interval_ns,
        }
    }

    pub fn record_present(&mut self, target_vblank_ns: u64, actual_present_ns: u64) {
        self.jitter_samples.push(JitterSample {
            target_vblank_ns,
            actual_present_ns,
            output_id: self.output_id,
        });
        self.frames_presented += 1;

        // Detecta frames perdidos: se o intervalo entre presents > 1.5 * vblank_interval
        if let Some(last) = self.last_vblank_ns {
            let interval = actual_present_ns.saturating_sub(last);
            if interval > self.vblank_interval_ns * 3 / 2 {
                self.frames_lost += (interval / self.vblank_interval_ns).saturating_sub(1);
            }
        }
        self.last_vblank_ns = Some(actual_present_ns);
    }

    pub fn record_input_latency(&mut self, input_ns: u64, present_ns: u64) {
        self.latency_samples.push(LatencySample {
            input_ns,
            present_ns,
            output_id: self.output_id,
        });
    }

    pub fn record_commit_latency(&mut self, commit_ns: u64, present_ns: u64) {
        self.commit_latency_samples.push(CommitLatencySample {
            commit_ns,
            present_ns,
            output_id: self.output_id,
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
        let mut values: Vec<f64> = self.latency_samples.iter().map(|s| s.latency_ms()).collect();
        values.sort_by(f64::total_cmp);
        Percentiles::from_sorted(&values)
    }

    pub fn commit_latency_percentiles(&self) -> Percentiles {
        let mut values: Vec<f64> = self.commit_latency_samples.iter().map(|s| s.latency_ms()).collect();
        values.sort_by(f64::total_cmp);
        Percentiles::from_sorted(&values)
    }

    pub fn drag_offset_percentiles(&self) -> Percentiles {
        let mut values: Vec<f64> = self.drag_offset_samples.iter().map(|s| s.offset_px()).collect();
        values.sort_by(f64::total_cmp);
        Percentiles::from_sorted(&values)
    }

    pub fn to_json(&self) -> serde_json::Value {
        let jitter = self.jitter_percentiles();
        let input_lat = self.input_latency_percentiles();
        let commit_lat = self.commit_latency_percentiles();
        let drag_off = self.drag_offset_percentiles();

        serde_json::json!({
            "output_id": self.output_id,
            "frames_presented": self.frames_presented,
            "frames_lost": self.frames_lost,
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
    start_ns: u64,
}

use std::collections::HashMap;

impl MetricsCollector {
    pub fn new(vblank_interval_ns: u64) -> Self {
        Self {
            outputs: Mutex::new(HashMap::new()),
            vblank_interval_ns,
            start_ns: current_time_ns(),
        }
    }

    pub fn ensure_output(&self, output_id: u32) {
        let mut outputs = self.outputs.lock().unwrap();
        outputs.entry(output_id).or_insert_with(|| OutputMetrics::new(output_id, self.vblank_interval_ns));
    }

    pub fn record_present(&self, output_id: u32, target_vblank_ns: u64, actual_present_ns: u64) {
        self.ensure_output(output_id);
        self.outputs.lock().unwrap().get_mut(&output_id).unwrap().record_present(target_vblank_ns, actual_present_ns);
    }

    pub fn record_input_latency(&self, output_id: u32, input_ns: u64, present_ns: u64) {
        self.ensure_output(output_id);
        self.outputs.lock().unwrap().get_mut(&output_id).unwrap().record_input_latency(input_ns, present_ns);
    }

    pub fn record_commit_latency(&self, output_id: u32, commit_ns: u64, present_ns: u64) {
        self.ensure_output(output_id);
        self.outputs.lock().unwrap().get_mut(&output_id).unwrap().record_commit_latency(commit_ns, present_ns);
    }

    pub fn record_drag_offset(&self, output_id: u32, sample: DragOffsetSample) {
        self.ensure_output(output_id);
        self.outputs.lock().unwrap().get_mut(&output_id).unwrap().record_drag_offset(sample);
    }

    pub fn to_json(&self) -> serde_json::Value {
        let outputs = self.outputs.lock().unwrap();
        let mut arr = Vec::new();
        for (_, metrics) in outputs.iter() {
            arr.push(metrics.to_json());
        }
        serde_json::json!({
            "start_ns": self.start_ns,
            "end_ns": current_time_ns(),
            "duration_s": (current_time_ns() - self.start_ns) as f64 / 1e9,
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

            println!("[metrics] Output {}: frames={} lost={} jitter(p50/p95/p99)={:.2}/{:.2}/{:.2}ms input(p95)={:.2}ms commit(p95)={:.2}ms drag(p95)={:.2}px",
                id,
                metrics.frames_presented,
                metrics.frames_lost,
                jitter.p50, jitter.p95, jitter.p99,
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
        let s = JitterSample { target_vblank_ns: 1_000_000, actual_present_ns: 2_000_000, output_id: 0 };
        assert!((s.jitter_ms() - 1.0).abs() < 0.01);
    }
}