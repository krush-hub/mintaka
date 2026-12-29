// SPDX-License-Identifier: GPL-3.0-or-later
//! This PC's load — CPU, memory, network, GPU and the busiest processes —
//! for the PhoneBox-style panel and a future task manager.
//!
//! Deliberately lazy: nothing is sampled until the UI asks
//! (`bridge::pc_stats::PcStats.refresh()`), and repeat asks inside
//! [`MIN_INTERVAL`] return the cached snapshot, so an idle app pays zero
//! and a panel refreshing once a second pays one counter sweep per second.
//! No new dependencies: Windows reads go through the `windows` crate the
//! app already links, Linux through `/proc`.

use std::{
    collections::{HashMap, VecDeque},
    net::{SocketAddr, TcpStream},
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

/// Shortest gap between two real counter sweeps; closer asks get the cache.
pub const MIN_INTERVAL: Duration = Duration::from_millis(900);
/// How many processes a snapshot keeps (busiest first).
pub const TOP_PROCESSES: usize = 30;
/// Shortest gap between two internet-ping probes. A probe is a TCP connect
/// on its own thread, so sampling never waits for it;
/// this only bounds how often the panel's asking may start one.
pub const PING_INTERVAL: Duration = Duration::from_secs(5);
/// Probes kept for the ping average/loss (at [`PING_INTERVAL`], ~100 s).
const PING_HISTORY: usize = 20;
/// One probe's connect timeout, per host tried.
const PING_TIMEOUT: Duration = Duration::from_millis(1200);
/// Stable anycast hosts for the internet ping, tried in order: Cloudflare
/// DNS over HTTPS, then Google DNS. Literal addresses, so no DNS lookup is
/// part of the measurement. TCP connect rather than ICMP echo: no raw
/// socket or elevation on Windows, and routers that drop ICMP still answer
/// a connect — the number is the provider/internet latency the panel
/// promises, not the phone↔PC link round trip.
const PING_HOSTS: [SocketAddr; 2] = [
    SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::new(1, 1, 1, 1)), 443),
    SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::new(8, 8, 8, 8)), 53),
];

/// One process in a snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessLoad {
    pub pid: u32,
    pub name: String,
    /// Share of the whole machine's CPU capacity, 0–100 (Task Manager
    /// style). `None` on the first sweep, before a delta exists.
    pub cpu_percent: Option<f32>,
    /// Resident/working-set bytes.
    pub mem_bytes: u64,
}

/// The GPU the panel should show, when one is found.
#[derive(Debug, Clone, PartialEq)]
pub struct GpuLoad {
    pub name: String,
    /// Dedicated video memory, bytes (0 for shared-memory-only parts).
    pub vram_total: u64,
    /// Video memory in use, bytes, when the driver reports it.
    pub vram_used: Option<u64>,
    /// Engine utilization 0–100. Always `None` for now: on Windows that
    /// needs PDH "GPU Engine" counters (a heavier query per sweep), which
    /// we only add if the panel proves it needs the number.
    pub util_percent: Option<f32>,
}

/// The internet ping as the panel shows it: latest probe, mean of the
/// recent successful ones, and the share of recent probes lost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ping {
    /// Latest probe, milliseconds; `None` when it was lost.
    pub ms: Option<f32>,
    /// Mean of the successful probes in the window; `None` when none landed.
    pub avg_ms: Option<f32>,
    /// Lost probes in the window, 0–100.
    pub loss_percent: f32,
}

/// One reading of the whole machine.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// Whole-machine CPU load 0–100; `None` on the first sweep.
    pub cpu_percent: Option<f32>,
    /// CPU model (e.g. "Intel Xeon E5-2680 v3"); `None` where unreadable.
    pub cpu_name: Option<String>,
    /// Internet ping measured by this PC; `None` before the first probe
    /// lands. Only ever probed while a panel is asking for readings.
    pub ping: Option<Ping>,
    pub mem_total: u64,
    pub mem_used: u64,
    /// Network throughput since the previous sweep; `None` on the first.
    pub net_rx_bps: Option<u64>,
    pub net_tx_bps: Option<u64>,
    pub gpu: Option<GpuLoad>,
    /// Every process seen, before trimming to [`TOP_PROCESSES`].
    pub process_count: usize,
    /// Busiest processes first (CPU, then memory).
    pub processes: Vec<ProcessLoad>,
}

impl Snapshot {
    pub fn mem_percent(&self) -> f32 {
        percent(self.mem_used, self.mem_total)
    }
}

/// Cumulative counters from the OS; load is the delta between two sweeps.
#[derive(Default)]
struct Raw {
    cpu_idle: u64,
    cpu_total: u64,
    mem_total: u64,
    mem_avail: u64,
    net_rx: u64,
    net_tx: u64,
    gpu: Option<GpuLoad>,
    /// pid → (name, cumulative CPU nanoseconds, resident bytes)
    procs: Vec<(u32, String, u64, u64)>,
}

/// Stateful sampler: keep one per consumer and call [`Sampler::sample`].
#[derive(Default)]
pub struct Sampler {
    prev: Option<(Instant, Raw)>,
    cached: Option<(Instant, Snapshot)>,
}

impl Sampler {
    /// The current snapshot, sweeping the OS counters at most once per
    /// [`MIN_INTERVAL`]. The first call has no CPU/network deltas yet;
    /// call again after a second for real percentages. Asking is also what
    /// keeps the internet ping probing (at most once per
    /// [`PING_INTERVAL`], on its own thread): no panel asking, no probes.
    pub fn sample(&mut self) -> Snapshot {
        let now = Instant::now();
        let mut snap = if let Some((at, snap)) = &self.cached
            && now.duration_since(*at) < MIN_INTERVAL
        {
            snap.clone()
        } else {
            let raw = read_raw();
            let snap = match self.prev.take() {
                Some((prev_at, prev)) => {
                    let elapsed = now.duration_since(prev_at);
                    build(&prev, &raw, elapsed, logical_cpus())
                }
                None => build(&raw, &raw, Duration::ZERO, logical_cpus()),
            };
            self.prev = Some((now, raw));
            self.cached = Some((now, snap.clone()));
            snap
        };
        // Attached fresh even on a cached sweep, so a probe that landed
        // since shows up without waiting out MIN_INTERVAL.
        snap.cpu_name = cpu_name().map(str::to_owned);
        snap.ping = ping_current();
        snap
    }
}

/// Internet ping, probed off-thread. One probe stream per process, shared
/// by every sampler (the phone panel's and the desktop screen's), so two
/// panels asking never double the probes.
fn ping_state() -> &'static Arc<Mutex<PingState>> {
    static STATE: OnceLock<Arc<Mutex<PingState>>> = OnceLock::new();
    STATE.get_or_init(|| Arc::new(Mutex::new(PingState::default())))
}

#[derive(Default)]
struct PingState {
    last_started: Option<Instant>,
    in_flight: bool,
    /// Recent probes, oldest first; `None` is a lost probe.
    history: VecDeque<Option<f32>>,
}

/// Never blocks: starts a probe when the last one is [`PING_INTERVAL`]
/// old and none is in flight, and answers with whatever the window holds.
fn ping_current() -> Option<Ping> {
    let shared = ping_state();
    let mut state = shared.lock().unwrap_or_else(|e| e.into_inner());
    let due = state.last_started.is_none_or(|at| at.elapsed() >= PING_INTERVAL);
    if due && !state.in_flight {
        state.in_flight = true;
        state.last_started = Some(Instant::now());
        let shared = Arc::clone(shared);
        std::thread::spawn(move || {
            let result = probe_once();
            let mut state = shared.lock().unwrap_or_else(|e| e.into_inner());
            state.in_flight = false;
            state.history.push_back(result);
            while state.history.len() > PING_HISTORY {
                state.history.pop_front();
            }
        });
    }
    summarize_ping(&state.history)
}

/// The window as the panel shows it; `None` before any probe has landed.
fn summarize_ping(history: &VecDeque<Option<f32>>) -> Option<Ping> {
    if history.is_empty() {
        return None;
    }
    let landed: Vec<f32> = history.iter().flatten().copied().collect();
    Some(Ping {
        ms: history.back().copied().flatten(),
        avg_ms: (!landed.is_empty()).then(|| landed.iter().sum::<f32>() / landed.len() as f32),
        loss_percent: (history.len() - landed.len()) as f32 * 100.0 / history.len() as f32,
    })
}

/// One probe: a TCP connect to the first [`PING_HOSTS`] entry that answers,
/// timed. `None` when every host timed out or refused — a lost probe, the
/// same thing a dropped ICMP echo would say.
fn probe_once() -> Option<f32> {
    for host in PING_HOSTS {
        let started = Instant::now();
        if TcpStream::connect_timeout(&host, PING_TIMEOUT).is_ok() {
            return Some(started.elapsed().as_secs_f32() * 1000.0);
        }
    }
    None
}

/// The CPU model, read once per process: it cannot change under us.
fn cpu_name() -> Option<&'static str> {
    static NAME: OnceLock<Option<String>> = OnceLock::new();
    NAME.get_or_init(|| read_cpu_name().map(|raw| clean_cpu_name(&raw)).filter(|name| !name.is_empty()))
        .as_deref()
}

/// Trims the marketing out of a CPU model so the card can show it whole:
/// "Intel(R) Xeon(R) CPU E5-2680 v3 @ 2.50GHz" → "Intel Xeon E5-2680 v3",
/// "AMD Ryzen 5 5600 6-Core Processor" → "AMD Ryzen 5 5600".
fn clean_cpu_name(raw: &str) -> String {
    let mut name = raw.to_owned();
    for mark in ["(R)", "(TM)", "(r)", "(tm)", "®", "™"] {
        name = name.replace(mark, "");
    }
    // Clock suffix (" @ 2.50GHz") and core-count tail say nothing the
    // model doesn't; cut from whichever comes first.
    for cut in [" @ ", " CPU ", " Processor", "-Core"] {
        if let Some(at) = name.find(cut) {
            // " CPU " sits mid-name ("Xeon CPU E5-…"): drop the word, keep
            // the rest. The others are tails: cut there. A "-Core" tail
            // starts at its core count ("5600 6-Core"), so back over it.
            name = if cut == " CPU " {
                format!("{} {}", &name[..at], &name[at + cut.len()..])
            } else if cut == "-Core" {
                let head = name[..at].trim_end();
                head.rsplit_once(' ').map_or(head.to_owned(), |(before, _)| before.to_owned())
            } else {
                name[..at].to_owned()
            };
        }
    }
    // "…12700K CPU @ 3.60GHz" loses its clock above and leaves the word
    // trailing; drop it there too.
    let name = name.trim_end().strip_suffix(" CPU").unwrap_or(name.trim_end());
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How a process is named on the panel. Our own binary still carries the
/// pre-rename name (`zorya-desktop.exe`); the panel is Zorya's, so
/// it says Zorya. The binary itself is not renamed here — that is the
/// phase-2 rename, with its pairing/installer consequences.
fn display_process_name(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    if lower == "zorya-desktop" || lower == "zorya-desktop.exe" {
        "Zorya".to_owned()
    } else {
        name.to_owned()
    }
}

fn logical_cpus() -> u32 {
    std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1)
}

fn percent(part: u64, whole: u64) -> f32 {
    if whole == 0 { 0.0 } else { (part as f64 * 100.0 / whole as f64) as f32 }
}

/// Turns two counter sweeps into a snapshot. `elapsed` zero means "no
/// previous sweep": deltas come out `None` instead of a fake 0%.
fn build(prev: &Raw, raw: &Raw, elapsed: Duration, cpus: u32) -> Snapshot {
    let have_delta = !elapsed.is_zero();
    let cpu_percent = have_delta.then(|| {
        let total = raw.cpu_total.saturating_sub(prev.cpu_total);
        let idle = raw.cpu_idle.saturating_sub(prev.cpu_idle);
        percent(total.saturating_sub(idle), total)
    });
    let per_sec = |now: u64, before: u64| {
        have_delta.then(|| (now.saturating_sub(before) as f64 / elapsed.as_secs_f64()) as u64)
    };
    let prev_cpu: HashMap<u32, u64> = prev.procs.iter().map(|(pid, _, cpu, _)| (*pid, *cpu)).collect();
    let capacity_ns = elapsed.as_nanos() as f64 * f64::from(cpus.max(1));
    let mut processes: Vec<ProcessLoad> = raw
        .procs
        .iter()
        .map(|(pid, name, cpu_ns, mem)| ProcessLoad {
            pid: *pid,
            name: display_process_name(name),
            cpu_percent: (have_delta && capacity_ns > 0.0).then(|| {
                let before = prev_cpu.get(pid).copied().unwrap_or(*cpu_ns);
                (cpu_ns.saturating_sub(before) as f64 * 100.0 / capacity_ns) as f32
            }),
            mem_bytes: *mem,
        })
        .collect();
    let process_count = processes.len();
    processes.sort_by(|a, b| {
        b.cpu_percent
            .unwrap_or(0.0)
            .total_cmp(&a.cpu_percent.unwrap_or(0.0))
            .then(b.mem_bytes.cmp(&a.mem_bytes))
    });
    processes.truncate(TOP_PROCESSES);
    Snapshot {
        cpu_percent,
        // Filled by Sampler::sample: the model is read once per process
        // and the ping probes off-thread, neither is a counter sweep.
        cpu_name: None,
        ping: None,
        mem_total: raw.mem_total,
        mem_used: raw.mem_total.saturating_sub(raw.mem_avail),
        net_rx_bps: per_sec(raw.net_rx, prev.net_rx),
        net_tx_bps: per_sec(raw.net_tx, prev.net_tx),
        gpu: raw.gpu.clone(),
        process_count,
        processes,
    }
}

#[cfg(windows)]
fn read_raw() -> Raw {
    windows_impl::read_raw()
}

#[cfg(target_os = "linux")]
fn read_raw() -> Raw {
    linux_impl::read_raw()
}

#[cfg(not(any(windows, target_os = "linux")))]
fn read_raw() -> Raw {
    Raw::default()
}

#[cfg(windows)]
fn read_cpu_name() -> Option<String> {
    windows_impl::cpu_name()
}

#[cfg(target_os = "linux")]
fn read_cpu_name() -> Option<String> {
    linux_impl::cpu_name()
}

#[cfg(not(any(windows, target_os = "linux")))]
fn read_cpu_name() -> Option<String> {
    None
}

#[cfg(windows)]
mod windows_impl {
    #![allow(unsafe_code)]

    use windows::{
        Win32::{
            Foundation::{CloseHandle, ERROR_SUCCESS, FILETIME},
            Graphics::Dxgi::{
                CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_ERROR_NOT_FOUND,
                DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter3, IDXGIFactory1,
            },
            NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2},
            System::{
                Diagnostics::ToolHelp::{
                    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                    TH32CS_SNAPPROCESS,
                },
                ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
                Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW},
                SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
                Threading::{
                    GetProcessTimes, GetSystemTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
                },
            },
        },
        core::{HSTRING, Interface},
    };

    use super::{GpuLoad, Raw};

    fn filetime_ns(t: FILETIME) -> u64 {
        // 100 ns units since 1601; only deltas matter.
        ((u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)) * 100
    }

    /// CPU model from the registry value Windows itself shows in Task
    /// Manager (`ProcessorNameString` of the first processor).
    pub fn cpu_name() -> Option<String> {
        let mut buffer = [0u16; 256];
        let mut size = (buffer.len() * 2) as u32;
        // SAFETY: buffer/size describe a live 512-byte buffer; RegGetValueW
        // writes at most `size` bytes and reports what it wrote.
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                &HSTRING::from(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"),
                &HSTRING::from("ProcessorNameString"),
                RRF_RT_REG_SZ,
                None,
                Some(buffer.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let units = (size as usize / 2).min(buffer.len());
        let name = String::from_utf16_lossy(&buffer[..units]);
        let name = name.trim_end_matches('\0').trim();
        (!name.is_empty()).then(|| name.to_owned())
    }

    pub fn read_raw() -> Raw {
        let mut raw = Raw::default();
        cpu(&mut raw);
        memory(&mut raw);
        network(&mut raw);
        raw.gpu = gpu();
        processes(&mut raw);
        raw
    }

    fn cpu(raw: &mut Raw) {
        let (mut idle, mut kernel, mut user) =
            (FILETIME::default(), FILETIME::default(), FILETIME::default());
        // SAFETY: three writable FILETIMEs.
        if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_ok() {
            raw.cpu_idle = filetime_ns(idle);
            // Kernel time already includes idle time.
            raw.cpu_total = filetime_ns(kernel) + filetime_ns(user);
        }
    }

    fn memory(raw: &mut Raw) {
        let mut status =
            MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        // SAFETY: `status` is a MEMORYSTATUSEX with its length set.
        if unsafe { GlobalMemoryStatusEx(&mut status) }.is_ok() {
            raw.mem_total = status.ullTotalPhys;
            raw.mem_avail = status.ullAvailPhys;
        }
    }

    fn network(raw: &mut Raw) {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        // SAFETY: GetIfTable2 allocates the table; freed below.
        if unsafe { GetIfTable2(&mut table) }.0 != 0 || table.is_null() {
            return;
        }
        // SAFETY: the table holds NumEntries rows right after the header.
        let rows = unsafe {
            let count = (*table).NumEntries as usize;
            std::slice::from_raw_parts((*table).Table.as_ptr(), count)
        };
        for row in rows {
            // 24 = software loopback; OperStatus 1 = up. Count the rest
            // (Ethernet, Wi-Fi, VPN tunnels) like Task Manager's total.
            if row.Type != 24 && row.OperStatus.0 == 1 {
                raw.net_rx += row.InOctets;
                raw.net_tx += row.OutOctets;
            }
        }
        // SAFETY: allocated by GetIfTable2 above.
        unsafe { FreeMibTable(table.cast()) };
    }

    /// The adapter with the most dedicated VRAM (the discrete GPU when
    /// there is one), its name and how much VRAM is in use. Utilization
    /// stays `None` — see [`GpuLoad::util_percent`].
    fn gpu() -> Option<GpuLoad> {
        // SAFETY: enumeration returns owned COM interfaces.
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
            let mut best: Option<GpuLoad> = None;
            for index in 0.. {
                let adapter = match factory.EnumAdapters1(index) {
                    Ok(adapter) => adapter,
                    Err(error) if error.code() == DXGI_ERROR_NOT_FOUND => break,
                    Err(_) => continue,
                };
                let Ok(desc) = adapter.GetDesc1() else { continue };
                if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                    continue;
                }
                let name =
                    String::from_utf16_lossy(&desc.Description).trim_end_matches('\0').trim().to_owned();
                let vram_used = adapter.cast::<IDXGIAdapter3>().ok().and_then(|a3| {
                    let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
                    a3.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info as *mut _)
                        .ok()
                        .map(|()| info.CurrentUsage)
                });
                let candidate = GpuLoad {
                    name,
                    vram_total: desc.DedicatedVideoMemory as u64,
                    vram_used,
                    util_percent: None,
                };
                if best.as_ref().is_none_or(|b| candidate.vram_total > b.vram_total) {
                    best = Some(candidate);
                }
            }
            best
        }
    }

    fn processes(raw: &mut Raw) {
        // SAFETY: a snapshot handle, closed below.
        let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else { return };
        let mut entry =
            PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        // SAFETY: `entry` is a valid, sized PROCESSENTRY32W.
        let mut more = unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok();
        while more {
            let pid = entry.th32ProcessID;
            if pid != 0 {
                let name = String::from_utf16_lossy(&entry.szExeFile).trim_end_matches('\0').to_owned();
                let (cpu_ns, mem) = process_counters(pid);
                raw.procs.push((pid, name, cpu_ns, mem));
            }
            // SAFETY: as above.
            more = unsafe { Process32NextW(snapshot, &mut entry) }.is_ok();
        }
        // SAFETY: opened above.
        let _ = unsafe { CloseHandle(snapshot) };
    }

    /// Cumulative CPU nanoseconds and working set for one process; zeros
    /// for protected/system processes Windows won't open.
    fn process_counters(pid: u32) -> (u64, u64) {
        // SAFETY: limited-information handle, closed below.
        let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
            return (0, 0);
        };
        let (mut created, mut exited, mut kernel, mut user) =
            (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        // SAFETY: four writable FILETIMEs and a live handle.
        let cpu_ns = if unsafe { GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) }
            .is_ok()
        {
            filetime_ns(kernel) + filetime_ns(user)
        } else {
            0
        };
        let mut counters = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        // SAFETY: `counters` is sized as given.
        let mem = if unsafe { GetProcessMemoryInfo(handle, &mut counters, counters.cb) }.is_ok() {
            counters.WorkingSetSize as u64
        } else {
            0
        };
        // SAFETY: opened above.
        let _ = unsafe { CloseHandle(handle) };
        (cpu_ns, mem)
    }
}

#[cfg(target_os = "linux")]
mod linux_impl {
    #![allow(unsafe_code)]

    use super::Raw;

    /// CPU model from `/proc/cpuinfo` ("model name" on x86; some ARM
    /// kernels only name the SoC under "Hardware"/"Model").
    pub fn cpu_name() -> Option<String> {
        let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").ok()?;
        for key in ["model name", "Hardware", "Model"] {
            for line in cpuinfo.lines() {
                if let Some((name, value)) = line.split_once(':')
                    && name.trim() == key
                    && !value.trim().is_empty()
                {
                    return Some(value.trim().to_owned());
                }
            }
        }
        None
    }

    pub fn read_raw() -> Raw {
        let mut raw = Raw::default();
        if let Ok(stat) = std::fs::read_to_string("/proc/stat")
            && let Some(line) = stat.lines().next()
        {
            let fields: Vec<u64> = line.split_whitespace().skip(1).filter_map(|f| f.parse().ok()).collect();
            if fields.len() >= 5 {
                raw.cpu_idle = fields[3] + fields[4]; // idle + iowait
                raw.cpu_total = fields.iter().sum();
            }
        }
        if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
            for line in meminfo.lines() {
                let mut parts = line.split_whitespace();
                match (parts.next(), parts.next().and_then(|v| v.parse::<u64>().ok())) {
                    (Some("MemTotal:"), Some(kb)) => raw.mem_total = kb * 1024,
                    (Some("MemAvailable:"), Some(kb)) => raw.mem_avail = kb * 1024,
                    _ => {}
                }
            }
        }
        if let Ok(dev) = std::fs::read_to_string("/proc/net/dev") {
            for line in dev.lines().skip(2) {
                let Some((iface, rest)) = line.split_once(':') else { continue };
                if iface.trim() == "lo" {
                    continue;
                }
                let fields: Vec<u64> = rest.split_whitespace().filter_map(|f| f.parse().ok()).collect();
                if fields.len() >= 9 {
                    raw.net_rx += fields[0];
                    raw.net_tx += fields[8];
                }
            }
        }
        processes(&mut raw);
        raw
    }

    fn processes(raw: &mut Raw) {
        // SAFETY: sysconf with a valid name.
        let ticks = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as u64;
        // SAFETY: as above.
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(1) as u64;
        let Ok(entries) = std::fs::read_dir("/proc") else { return };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(pid) = name.to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
            let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else { continue };
            // comm sits in parentheses and may itself contain spaces/parens.
            let (Some(open), Some(close)) = (stat.find('('), stat.rfind(')')) else { continue };
            let comm = &stat[open + 1..close];
            let rest: Vec<&str> = stat[close + 2..].split_whitespace().collect();
            // rest[0] is field 3 (state); utime/stime are fields 14/15,
            // rss (pages) is field 24.
            let field = |n: usize| rest.get(n - 3).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
            let cpu_ns = (field(14) + field(15)) * 1_000_000_000 / ticks;
            raw.procs.push((pid, comm.to_owned(), cpu_ns, field(24) * page));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(cpu_idle: u64, cpu_total: u64, procs: Vec<(u32, &str, u64, u64)>) -> Raw {
        Raw {
            cpu_idle,
            cpu_total,
            mem_total: 32 << 30,
            mem_avail: 8 << 30,
            net_rx: 1_000_000,
            net_tx: 500_000,
            gpu: None,
            procs: procs.into_iter().map(|(p, n, c, m)| (p, n.to_owned(), c, m)).collect(),
        }
    }

    #[test]
    fn deltas_become_percentages_and_rates() {
        let prev = raw(500, 1000, vec![(10, "busy.exe", 0, 100), (11, "idle.exe", 0, 900)]);
        let mut now = raw(750, 2000, vec![(10, "busy.exe", 500_000_000, 100), (11, "idle.exe", 0, 900)]);
        now.net_rx += 2_000_000;
        now.net_tx += 1_000_000;
        // 1 s on 2 CPUs: busy.exe used 0.5 CPU-second = 25% of capacity.
        let snap = build(&prev, &now, Duration::from_secs(1), 2);
        assert_eq!(snap.cpu_percent, Some(75.0));
        assert_eq!(snap.mem_percent(), 75.0);
        assert_eq!(snap.net_rx_bps, Some(2_000_000));
        assert_eq!(snap.net_tx_bps, Some(1_000_000));
        assert_eq!(snap.process_count, 2);
        assert_eq!(snap.processes[0].name, "busy.exe");
        assert_eq!(snap.processes[0].cpu_percent, Some(25.0));
        assert_eq!(snap.processes[1].cpu_percent, Some(0.0));
    }

    #[test]
    fn first_sweep_has_no_fake_deltas() {
        let only = raw(500, 1000, vec![(10, "a.exe", 123, 100)]);
        let snap = build(&only, &only, Duration::ZERO, 4);
        assert_eq!(snap.cpu_percent, None);
        assert_eq!(snap.net_rx_bps, None);
        assert_eq!(snap.processes[0].cpu_percent, None);
        assert_eq!(snap.mem_used, 24 << 30);
    }

    #[test]
    fn processes_trim_to_the_busiest() {
        let many: Vec<(u32, &str, u64, u64)> =
            (0..100).map(|i| (i, "p.exe", u64::from(i) * 1_000_000, 0)).collect();
        let prev = raw(0, 0, many.iter().map(|(p, n, _, m)| (*p, *n, 0, *m)).collect());
        let now = raw(0, 1000, many);
        let snap = build(&prev, &now, Duration::from_secs(1), 1);
        assert_eq!(snap.process_count, 100);
        assert_eq!(snap.processes.len(), TOP_PROCESSES);
        assert_eq!(snap.processes[0].pid, 99);
    }

    #[test]
    fn cpu_model_loses_the_marketing() {
        assert_eq!(clean_cpu_name("Intel(R) Xeon(R) CPU E5-2680 v3 @ 2.50GHz"), "Intel Xeon E5-2680 v3");
        assert_eq!(clean_cpu_name("AMD Ryzen 5 5600 6-Core Processor"), "AMD Ryzen 5 5600");
        assert_eq!(clean_cpu_name("Intel(R) Core(TM) i7-12700K CPU @ 3.60GHz"), "Intel Core i7-12700K");
        assert_eq!(clean_cpu_name("  Apple M2  "), "Apple M2");
    }

    #[test]
    fn our_process_is_zorya_on_the_panel() {
        assert_eq!(display_process_name("zorya-desktop.exe"), "Zorya");
        assert_eq!(display_process_name("zorya-desktop"), "Zorya");
        assert_eq!(display_process_name("Zorya-Desktop.EXE"), "Zorya");
        assert_eq!(display_process_name("chrome.exe"), "chrome.exe");
        // And through build(), where the panel list is made.
        let only = raw(0, 0, vec![(10, "zorya-desktop.exe", 0, 100)]);
        let snap = build(&only, &only, Duration::ZERO, 1);
        assert_eq!(snap.processes[0].name, "Zorya");
    }

    #[test]
    fn ping_window_averages_what_landed() {
        assert_eq!(summarize_ping(&VecDeque::new()), None);
        let history: VecDeque<Option<f32>> = [Some(30.0), None, Some(40.0)].into_iter().collect();
        let ping = summarize_ping(&history).unwrap();
        assert_eq!(ping.ms, Some(40.0));
        assert_eq!(ping.avg_ms, Some(35.0));
        assert!((ping.loss_percent - 100.0 / 3.0).abs() < 0.01);
        // Latest lost: no current number, average/loss still real.
        let history: VecDeque<Option<f32>> = [Some(30.0), None].into_iter().collect();
        let ping = summarize_ping(&history).unwrap();
        assert_eq!(ping.ms, None);
        assert_eq!(ping.avg_ms, Some(30.0));
        assert_eq!(ping.loss_percent, 50.0);
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn this_machine_answers() {
        let mut sampler = Sampler::default();
        let first = sampler.sample();
        assert!(first.mem_total > 0, "memory total");
        assert!(first.process_count > 0, "processes seen");
        assert!(first.processes.iter().any(|p| p.pid == std::process::id()), "own process listed");
        // Inside MIN_INTERVAL the cache answers, same reading.
        assert_eq!(sampler.sample(), first);
    }
}
