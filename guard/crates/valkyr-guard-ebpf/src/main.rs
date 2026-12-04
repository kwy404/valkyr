//! eBPF programs of the valkyr Linux sensor.
//!
//! * `ptrace_access_check` (BPF LSM): denies, with `-EPERM`, attach mode
//!   access to the protected game from any process that is not the game
//!   itself or on the trusted list. The kernel runs this check for
//!   `ptrace(PTRACE_ATTACH | PTRACE_SEIZE)`, `process_vm_readv`,
//!   `process_vm_writev` and opening `/proc/<pid>/mem`. Read mode checks
//!   (used by `ps`, `top` and `/proc/<pid>/stat`) are never denied.
//! * Three tracepoints report the same attempts with their exact kind;
//!   when the BPF LSM is not enabled they are the only programs loaded
//!   and nothing is blocked.
//!
//! Maps, filled by the agent:
//!
//! | Map | Type | Content |
//! |---|---|---|
//! | `PROTECTED` | hash u32 to u8 | tgid of the protected game |
//! | `TRUSTED` | hash u32 to u8 | tgids allowed to access it (the agent) |
//! | `CONFIG` | array u32 | 0: byte offset of `task_struct.tgid`, 1: LSM active |
//! | `EVENTS` | ring buffer | 40 byte records, see `valkyr_sensor_proto::linux_wire` |
//!
//! The programs read no memory of any process and keep no state besides
//! these maps. They are loaded when a protected game starts and unloaded
//! when it exits.

#![no_std]
#![no_main]

use aya_ebpf::helpers::{
    bpf_get_current_comm, bpf_get_current_pid_tgid, bpf_ktime_get_ns, bpf_probe_read_kernel,
};
use aya_ebpf::macros::{lsm, map, tracepoint};
use aya_ebpf::maps::{Array, HashMap, RingBuf};
use aya_ebpf::programs::{LsmContext, TracePointContext};

const KIND_PTRACE: u8 = 7;
const KIND_VM_READ: u8 = 8;
const KIND_VM_WRITE: u8 = 9;
const PTRACE_MODE_ATTACH: u32 = 0x02;
const PTRACE_ATTACH: i64 = 16;
const PTRACE_SEIZE: i64 = 0x4206;
const EPERM: i32 = 1;

/// Ring buffer record, 40 bytes, matching `linux_wire`.
#[repr(C)]
struct Wire {
    kind: u8,
    blocked: u8,
    zero: u16,
    target: u32,
    actor: u32,
    zero2: u32,
    time: u64,
    comm: [u8; 16],
}

#[map]
static PROTECTED: HashMap<u32, u8> = HashMap::with_max_entries(4, 0);
#[map]
static TRUSTED: HashMap<u32, u8> = HashMap::with_max_entries(8, 0);
#[map]
static CONFIG: Array<u32> = Array::with_max_entries(2, 0);
#[map]
static EVENTS: RingBuf = RingBuf::with_byte_size(64 * 1024, 0);

fn config(i: u32) -> u32 {
    CONFIG.get(i).copied().unwrap_or(0)
}

fn current_tgid() -> u32 {
    (bpf_get_current_pid_tgid() >> 32) as u32
}

fn is_protected(tgid: u32) -> bool {
    // SAFETY: map lookups return a pointer into the map value, only read.
    unsafe { PROTECTED.get(&tgid).is_some() }
}

fn is_trusted(tgid: u32) -> bool {
    // SAFETY: as above.
    unsafe { TRUSTED.get(&tgid).is_some() }
}

fn emit(kind: u8, blocked: u8, target: u32, actor: u32) {
    if let Some(mut slot) = EVENTS.reserve::<Wire>(0) {
        slot.write(Wire {
            kind,
            blocked,
            zero: 0,
            target,
            actor,
            zero2: 0,
            // SAFETY: helper without arguments.
            time: unsafe { bpf_ktime_get_ns() },
            comm: bpf_get_current_comm().unwrap_or([0; 16]),
        });
        slot.submit(0);
    }
}

/// `security_ptrace_access_check(struct task_struct *child, unsigned int mode)`.
#[lsm(hook = "ptrace_access_check")]
pub fn ptrace_access_check(ctx: LsmContext) -> i32 {
    // SAFETY: argument 0 is the child task pointer, 1 the mode and 2 the
    // return value of the previous LSM program, as the hook defines.
    let (child, mode, previous): (*const u8, u32, i32) =
        unsafe { (ctx.arg(0), ctx.arg(1), ctx.arg(2)) };
    if previous != 0 {
        return previous;
    }
    if mode & PTRACE_MODE_ATTACH == 0 {
        return 0;
    }
    let offset = config(0);
    if offset == 0 || child.is_null() {
        return 0;
    }
    // SAFETY: reads 4 bytes of the child's task_struct at the offset the
    // agent found in the running kernel's BTF; probe_read fails safely.
    let target = match unsafe { bpf_probe_read_kernel(child.add(offset as usize) as *const u32) } {
        Ok(t) => t,
        Err(_) => return 0,
    };
    if !is_protected(target) {
        return 0;
    }
    let actor = current_tgid();
    if actor == target || is_trusted(actor) {
        return 0;
    }
    emit(KIND_PTRACE, 1, target, actor);
    -EPERM
}

fn report(kind: u8, target: u32) {
    if !is_protected(target) {
        return;
    }
    let actor = current_tgid();
    if actor == target || is_trusted(actor) {
        return;
    }
    // With the LSM active the attempt is denied there.
    emit(kind, config(1).min(1) as u8, target, actor);
}

/// `syscalls:sys_enter_ptrace`: request at offset 16, pid at 24.
#[tracepoint]
pub fn sys_enter_ptrace(ctx: TracePointContext) -> u32 {
    // SAFETY: offsets from the tracepoint format (common header, then the
    // syscall number padded to 8 bytes, then the arguments).
    let (request, pid): (i64, i64) =
        unsafe { (ctx.read_at(16).unwrap_or(0), ctx.read_at(24).unwrap_or(0)) };
    if request == PTRACE_ATTACH || request == PTRACE_SEIZE {
        report(KIND_PTRACE, pid as u32);
    }
    0
}

/// `syscalls:sys_enter_process_vm_readv`: pid at offset 16.
#[tracepoint]
pub fn sys_enter_vm_readv(ctx: TracePointContext) -> u32 {
    // SAFETY: first syscall argument.
    let pid: i64 = unsafe { ctx.read_at(16).unwrap_or(0) };
    report(KIND_VM_READ, pid as u32);
    0
}

/// `syscalls:sys_enter_process_vm_writev`: pid at offset 16.
#[tracepoint]
pub fn sys_enter_vm_writev(ctx: TracePointContext) -> u32 {
    // SAFETY: first syscall argument.
    let pid: i64 = unsafe { ctx.read_at(16).unwrap_or(0) };
    report(KIND_VM_WRITE, pid as u32);
    0
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    // SAFETY: the verifier rejects programs that could reach a panic, so
    // this is never executed.
    unsafe { core::hint::unreachable_unchecked() }
}

#[no_mangle]
#[link_section = "license"]
pub static LICENSE: [u8; 13] = *b"Dual MIT/GPL\0";
