//! Linux backend: eBPF programs from `crates/valkyr-guard-ebpf`, loaded
//! with aya while a protected game runs and unloaded when it exits.
//!
//! * `lsm/ptrace_access_check` denies ptrace attach, `process_vm_readv`,
//!   `process_vm_writev` and `/proc/<pid>/mem` access to the game from any
//!   process that is not the game itself or a trusted process. It needs
//!   the BPF LSM (`lsm=...,bpf` on the kernel command line).
//! * When the BPF LSM is not enabled, tracepoints on
//!   `sys_enter_ptrace`, `sys_enter_process_vm_readv` and
//!   `sys_enter_process_vm_writev` report the same attempts without
//!   blocking them, and the dashboard says so.
//!
//! Only root can load these programs and read their ring buffer, and the
//! agent does both itself, so the events need no signature.

use super::{Output, Sensor};
use aya::maps::{Array as BpfArray, HashMap as BpfHashMap, RingBuf};
use aya::programs::{Lsm, TracePoint};
use aya::{Btf, Ebpf};
use valkyr_sensor_proto::access::MAX_TRUSTED;
use valkyr_sensor_proto::command::Session;
use valkyr_sensor_proto::linux_wire;
use valkyr_tiers::SensorAvailability;

/// The compiled eBPF object, embedded at build time.
static OBJECT: &[u8] = include_bytes!(env!("VALKYR_EBPF_OBJECT"));

/// Loaded eBPF sensor.
pub struct EbpfSensor {
    bpf: Option<Ebpf>,
    ring: Option<RingBuf<aya::maps::MapData>>,
    blocking: bool,
}

impl Default for EbpfSensor {
    fn default() -> Self {
        Self::new()
    }
}

impl EbpfSensor {
    /// Creates an unloaded sensor.
    pub fn new() -> Self {
        EbpfSensor {
            bpf: None,
            ring: None,
            blocking: false,
        }
    }

    fn bpf_lsm_enabled() -> bool {
        std::fs::read_to_string("/sys/kernel/security/lsm")
            .map(|s| s.split(',').any(|m| m.trim() == "bpf"))
            .unwrap_or(false)
    }
}

impl Sensor for EbpfSensor {
    fn name(&self) -> String {
        if self.blocking {
            "valkyr eBPF sensor (LSM, blocking)".into()
        } else {
            "valkyr eBPF sensor".into()
        }
    }

    fn availability(&mut self) -> SensorAvailability {
        if !std::path::Path::new("/sys/kernel/btf/vmlinux").exists() {
            return SensorAvailability::Unsupported("the kernel has no BTF information".into());
        }
        SensorAvailability::Available
    }

    fn install(&mut self) -> Result<(), String> {
        // Nothing to install: the programs are embedded in the agent and
        // only loaded while a game runs.
        Ok(())
    }

    fn uninstall(&mut self) -> Result<(), String> {
        self.disarm()
    }

    fn arm(
        &mut self,
        pid: u32,
        trusted: [u32; MAX_TRUSTED],
        _session: Session,
    ) -> Result<(), String> {
        let mut bpf = Ebpf::load(OBJECT).map_err(|e| format!("load eBPF object: {e}"))?;
        // The LSM program needs the offset of task_struct.tgid in this
        // kernel; without it only the report only tracepoints are used.
        let tgid_offset = std::fs::read("/sys/kernel/btf/vmlinux")
            .ok()
            .and_then(|b| super::btf::member_offset(&b, "task_struct", "tgid"))
            .unwrap_or(0);
        self.blocking = Self::bpf_lsm_enabled() && tgid_offset != 0;
        {
            let mut config: BpfArray<_, u32> =
                BpfArray::try_from(bpf.map_mut("CONFIG").ok_or("missing CONFIG map")?)
                    .map_err(|e| format!("{e}"))?;
            config.set(0, tgid_offset, 0).map_err(|e| format!("{e}"))?;
            config
                .set(1, u32::from(self.blocking), 0)
                .map_err(|e| format!("{e}"))?;
        }
        if self.blocking {
            let btf = Btf::from_sys_fs().map_err(|e| format!("BTF: {e}"))?;
            let prog: &mut Lsm = bpf
                .program_mut("ptrace_access_check")
                .ok_or("missing lsm program")?
                .try_into()
                .map_err(|e| format!("{e}"))?;
            prog.load("ptrace_access_check", &btf)
                .map_err(|e| format!("load lsm: {e}"))?;
            prog.attach().map_err(|e| format!("attach lsm: {e}"))?;
        }
        for (prog_name, tp) in [
            ("sys_enter_ptrace", "sys_enter_ptrace"),
            ("sys_enter_vm_readv", "sys_enter_process_vm_readv"),
            ("sys_enter_vm_writev", "sys_enter_process_vm_writev"),
        ] {
            let prog: &mut TracePoint = bpf
                .program_mut(prog_name)
                .ok_or("missing tracepoint program")?
                .try_into()
                .map_err(|e| format!("{e}"))?;
            prog.load().map_err(|e| format!("load {prog_name}: {e}"))?;
            prog.attach("syscalls", tp)
                .map_err(|e| format!("attach {tp}: {e}"))?;
        }
        {
            let mut protected: BpfHashMap<_, u32, u8> =
                BpfHashMap::try_from(bpf.map_mut("PROTECTED").ok_or("missing PROTECTED map")?)
                    .map_err(|e| format!("{e}"))?;
            protected.insert(pid, 1, 0).map_err(|e| format!("{e}"))?;
        }
        {
            let mut allow: BpfHashMap<_, u32, u8> =
                BpfHashMap::try_from(bpf.map_mut("TRUSTED").ok_or("missing TRUSTED map")?)
                    .map_err(|e| format!("{e}"))?;
            for t in trusted.into_iter().filter(|&t| t != 0) {
                allow.insert(t, 1, 0).map_err(|e| format!("{e}"))?;
            }
        }
        let ring = RingBuf::try_from(bpf.take_map("EVENTS").ok_or("missing EVENTS map")?)
            .map_err(|e| format!("{e}"))?;
        self.ring = Some(ring);
        self.bpf = Some(bpf);
        Ok(())
    }

    fn disarm(&mut self) -> Result<(), String> {
        // Dropping the handles detaches and unloads every program.
        self.ring = None;
        self.bpf = None;
        Ok(())
    }

    fn poll(&mut self) -> Result<Vec<Output>, String> {
        let mut out = Vec::new();
        if let Some(ring) = self.ring.as_mut() {
            while let Some(item) = ring.next() {
                if let Ok(e) = linux_wire::parse(&item) {
                    out.push(Output::Local(e));
                }
                if out.len() >= 1024 {
                    break;
                }
            }
        }
        Ok(out)
    }
}
