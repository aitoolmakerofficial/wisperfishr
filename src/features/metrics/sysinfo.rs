//! Process and system resource usage via sysinfo.

use ::sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

use crate::core::types::MetricsSnapshot;

pub struct SysinfoProvider {
    /// None if the platform does not support sysinfo; metrics then stay at zero.
    sys: Option<System>,
    pid: Option<Pid>,
    cores: usize,
}

impl SysinfoProvider {
    pub fn new() -> Self {
        let mut sys = System::new().ok();
        if let Some(s) = sys.as_mut() {
            s.refresh_cpu_usage();
        }
        Self {
            sys,
            pid: ::sysinfo::get_current_pid().ok(),
            cores: std::thread::available_parallelism().map_or(1, |n| n.get()),
        }
    }

    /// Call periodically (>= ~200 ms apart for meaningful CPU values).
    pub fn sample(&mut self) -> MetricsSnapshot {
        let Some(sys) = self.sys.as_mut() else {
            return MetricsSnapshot::default();
        };
        sys.refresh_cpu_usage();
        let mut snap = MetricsSnapshot { system_cpu: sys.global_cpu_usage(), ..Default::default() };
        if let Some(pid) = self.pid {
            sys.refresh_processes_specifics(
                ProcessesToUpdate::Some(&[pid]),
                true,
                ProcessRefreshKind::nothing().with_cpu().with_memory(),
            );
            if let Some(p) = sys.process(pid) {
                snap.process_cpu = normalize_cpu(p.cpu_usage(), self.cores);
                snap.process_mem_mib = p.memory() as f32 / (1024.0 * 1024.0);
            }
        }
        snap
    }
}

/// sysinfo reports process CPU as % of one core; convert to % of all cores.
pub fn normalize_cpu(per_core_percent: f32, cores: usize) -> f32 {
    (per_core_percent / cores.max(1) as f32).clamp(0.0, 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize() {
        assert_eq!(normalize_cpu(400.0, 8), 50.0);
        assert_eq!(normalize_cpu(900.0, 8), 100.0);
        assert_eq!(normalize_cpu(50.0, 0), 50.0);
    }
}
