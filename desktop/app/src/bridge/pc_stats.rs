// SPDX-License-Identifier: GPL-3.0-or-later
//! `PcStats`: this PC's load for the panel/task-manager screens. Nothing
//! is sampled until QML calls `refresh()` (a visible panel does that once
//! a second); with no screen open the collector costs nothing. The scalar
//! properties cover the gauges; `snapshotJson` carries the process list
//! and GPU detail until a screen wants a real list model.

use std::{pin::Pin, sync::Mutex};

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use serde_json::json;

use crate::pc_stats::{Sampler, Snapshot};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        /// Goes up on every `refresh()`, for bindings reading the rest.
        #[qproperty(i32, revision)]
        /// Whole-machine CPU load 0–100, or -1 before the second sweep.
        #[qproperty(f64, cpu_percent, cxx_name = "cpuPercent")]
        /// CPU model, "" when unreadable.
        #[qproperty(QString, cpu_name, cxx_name = "cpuName")]
        /// Internet ping this PC measured, ms, or -1 before a probe lands
        /// (or when the latest was lost). Probed only while a screen asks.
        #[qproperty(f64, ping_ms, cxx_name = "pingMs")]
        /// Mean of recent successful probes, ms, or -1 when none landed.
        #[qproperty(f64, ping_avg_ms, cxx_name = "pingAvgMs")]
        /// Recent probes lost, 0–100, or -1 before any probe lands.
        #[qproperty(f64, ping_loss_percent, cxx_name = "pingLossPercent")]
        /// Physical memory in use, 0–100.
        #[qproperty(f64, mem_percent, cxx_name = "memPercent")]
        #[qproperty(f64, mem_used_bytes, cxx_name = "memUsedBytes")]
        #[qproperty(f64, mem_total_bytes, cxx_name = "memTotalBytes")]
        /// Network throughput in bytes/s, or -1 before the second sweep.
        #[qproperty(f64, net_rx_bps, cxx_name = "netRxBps")]
        #[qproperty(f64, net_tx_bps, cxx_name = "netTxBps")]
        /// GPU name, "" when none was found.
        #[qproperty(QString, gpu_name, cxx_name = "gpuName")]
        /// Video memory in use 0–100, or -1 when unknown.
        #[qproperty(f64, gpu_vram_percent, cxx_name = "gpuVramPercent")]
        /// Every process seen, before the top-30 trim.
        #[qproperty(i32, process_count, cxx_name = "processCount")]
        /// Full snapshot as JSON: scalars plus `processes`
        /// (`pid`, `name`, `cpuPercent`, `memBytes`) and `gpu`
        /// (`name`, `vramTotal`, `vramUsed`, `utilPercent`).
        #[qproperty(QString, snapshot_json, cxx_name = "snapshotJson")]
        type PcStats = super::PcStatsRust;
    }

    impl cxx_qt::Threading for PcStats {}
    impl cxx_qt::Initialize for PcStats {}

    unsafe extern "RustQt" {
        /// Sweeps the OS counters (at most once per 900 ms; closer calls
        /// reuse the cache) and republishes every property.
        #[qinvokable]
        fn refresh(self: Pin<&mut PcStats>);
    }
}

pub struct PcStatsRust {
    revision: i32,
    cpu_percent: f64,
    cpu_name: QString,
    ping_ms: f64,
    ping_avg_ms: f64,
    ping_loss_percent: f64,
    mem_percent: f64,
    mem_used_bytes: f64,
    mem_total_bytes: f64,
    net_rx_bps: f64,
    net_tx_bps: f64,
    gpu_name: QString,
    gpu_vram_percent: f64,
    process_count: i32,
    snapshot_json: QString,
    sampler: Mutex<Sampler>,
}

impl Default for PcStatsRust {
    fn default() -> Self {
        Self {
            revision: 0,
            cpu_percent: -1.0,
            cpu_name: QString::default(),
            ping_ms: -1.0,
            ping_avg_ms: -1.0,
            ping_loss_percent: -1.0,
            mem_percent: 0.0,
            mem_used_bytes: 0.0,
            mem_total_bytes: 0.0,
            net_rx_bps: -1.0,
            net_tx_bps: -1.0,
            gpu_name: QString::default(),
            gpu_vram_percent: -1.0,
            process_count: 0,
            snapshot_json: QString::from("{}"),
            sampler: Mutex::new(Sampler::default()),
        }
    }
}

impl cxx_qt::Initialize for qobject::PcStats {
    fn initialize(self: Pin<&mut Self>) {
        // No first sweep here: sampling starts when a screen asks.
    }
}

fn snapshot_json(snap: &Snapshot) -> String {
    json!({
        "cpuPercent": snap.cpu_percent,
        "cpuName": snap.cpu_name,
        "pingMs": snap.ping.and_then(|ping| ping.ms),
        "pingAvgMs": snap.ping.and_then(|ping| ping.avg_ms),
        "pingLossPercent": snap.ping.map(|ping| ping.loss_percent),
        "memPercent": snap.mem_percent(),
        "memUsedBytes": snap.mem_used,
        "memTotalBytes": snap.mem_total,
        "netRxBps": snap.net_rx_bps,
        "netTxBps": snap.net_tx_bps,
        "processCount": snap.process_count,
        "gpu": snap.gpu.as_ref().map(|gpu| json!({
            "name": gpu.name,
            "vramTotal": gpu.vram_total,
            "vramUsed": gpu.vram_used,
            "utilPercent": gpu.util_percent,
        })),
        "processes": snap.processes.iter().map(|proc_| json!({
            "pid": proc_.pid,
            "name": proc_.name,
            "cpuPercent": proc_.cpu_percent,
            "memBytes": proc_.mem_bytes,
        })).collect::<Vec<_>>(),
    })
    .to_string()
}

impl qobject::PcStats {
    pub fn refresh(mut self: Pin<&mut Self>) {
        let snap = self
            .rust()
            .sampler
            .lock()
            .map(|mut sampler| sampler.sample())
            .unwrap_or_else(|poisoned| poisoned.into_inner().sample());
        self.as_mut().set_cpu_percent(snap.cpu_percent.map_or(-1.0, f64::from));
        self.as_mut().set_cpu_name(QString::from(snap.cpu_name.as_deref().unwrap_or("")));
        self.as_mut().set_ping_ms(snap.ping.and_then(|ping| ping.ms).map_or(-1.0, f64::from));
        self.as_mut().set_ping_avg_ms(snap.ping.and_then(|ping| ping.avg_ms).map_or(-1.0, f64::from));
        self.as_mut().set_ping_loss_percent(snap.ping.map_or(-1.0, |ping| f64::from(ping.loss_percent)));
        self.as_mut().set_mem_percent(f64::from(snap.mem_percent()));
        self.as_mut().set_mem_used_bytes(snap.mem_used as f64);
        self.as_mut().set_mem_total_bytes(snap.mem_total as f64);
        self.as_mut().set_net_rx_bps(snap.net_rx_bps.map_or(-1.0, |v| v as f64));
        self.as_mut().set_net_tx_bps(snap.net_tx_bps.map_or(-1.0, |v| v as f64));
        let (gpu_name, gpu_vram_percent) = match &snap.gpu {
            Some(gpu) => (
                gpu.name.clone(),
                gpu.vram_used
                    .filter(|_| gpu.vram_total > 0)
                    .map_or(-1.0, |used| used as f64 * 100.0 / gpu.vram_total as f64),
            ),
            None => (String::new(), -1.0),
        };
        self.as_mut().set_gpu_name(QString::from(&gpu_name));
        self.as_mut().set_gpu_vram_percent(gpu_vram_percent);
        self.as_mut().set_process_count(snap.process_count as i32);
        self.as_mut().set_snapshot_json(QString::from(&snapshot_json(&snap)));
        let next = self.rust().revision.wrapping_add(1);
        self.as_mut().set_revision(next);
    }
}
