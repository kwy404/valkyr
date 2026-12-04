//! macOS implementations.

use crate::Probe;

/// `CTL_KERN` from `<sys/sysctl.h>`.
const CTL_KERN: libc::c_int = 1;
/// `KERN_PROC` from `<sys/sysctl.h>`.
const KERN_PROC: libc::c_int = 14;
/// `KERN_PROC_PID` from `<sys/sysctl.h>`.
const KERN_PROC_PID: libc::c_int = 1;
/// `P_TRACED` from `<sys/proc.h>`.
const P_TRACED: i32 = 0x0000_0800;
/// Offset of `kp_proc.p_flag` inside `struct kinfo_proc` on 64 bit macOS:
/// `p_un` (two pointers), `p_vmspace` and `p_sigacts` (one pointer each).
const P_FLAG_OFFSET: usize = 32;

/// Buffer large enough for `struct kinfo_proc` (648 bytes on 64 bit macOS),
/// aligned like the structure.
#[repr(C, align(8))]
struct KinfoBuf([u8; 1024]);

pub(crate) fn debugger_present() -> Probe {
    let mut buf = KinfoBuf([0u8; 1024]);
    let mut size: libc::size_t = core::mem::size_of::<KinfoBuf>();
    // SAFETY: getpid has no preconditions and cannot fail.
    let pid = unsafe { libc::getpid() };
    let mut mib: [libc::c_int; 4] = [CTL_KERN, KERN_PROC, KERN_PROC_PID, pid];
    // SAFETY: `mib` holds 4 valid integers, `buf` is a writable buffer of
    // `size` bytes that outlives the call, `size` points to its length, and
    // no new value is being set (null pointer, zero length).
    let rc = unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            mib.len() as libc::c_uint,
            buf.0.as_mut_ptr().cast::<libc::c_void>(),
            &mut size,
            core::ptr::null_mut(),
            0,
        )
    };
    if rc != 0 || size < P_FLAG_OFFSET + 4 || size > buf.0.len() {
        return Probe::Unsupported;
    }
    let mut flag = [0u8; 4];
    flag.copy_from_slice(&buf.0[P_FLAG_OFFSET..P_FLAG_OFFSET + 4]);
    let p_flag = i32::from_ne_bytes(flag);
    Probe::from_detected(p_flag & P_TRACED != 0)
}
