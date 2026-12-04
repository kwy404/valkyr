//! Handle access filtering decisions.
//!
//! The Windows driver registers `ObRegisterCallbacks` pre operation
//! callbacks for process and thread handles. For every handle opened (or
//! duplicated) to the protected game it asks [`decide`] which rights to
//! remove. The callback runs at `PASSIVE_LEVEL` or `APC_LEVEL`; [`decide`]
//! is a pure function with no allocation, no locks and no loops longer than
//! [`MAX_TRUSTED`], so it is safe there.
//!
//! Only rights that let another process read, write or execute inside the
//! game are removed. Rights a normal desktop needs (terminate from Task
//! Manager, query limited information, synchronize) are always left alone,
//! so a player can always end the game.

/// Windows `PROCESS_TERMINATE`.
pub const PROCESS_TERMINATE: u32 = 0x0001;
/// Windows `PROCESS_CREATE_THREAD`.
pub const PROCESS_CREATE_THREAD: u32 = 0x0002;
/// Windows `PROCESS_VM_OPERATION`.
pub const PROCESS_VM_OPERATION: u32 = 0x0008;
/// Windows `PROCESS_VM_READ`.
pub const PROCESS_VM_READ: u32 = 0x0010;
/// Windows `PROCESS_VM_WRITE`.
pub const PROCESS_VM_WRITE: u32 = 0x0020;
/// Windows `PROCESS_DUP_HANDLE`.
pub const PROCESS_DUP_HANDLE: u32 = 0x0040;
/// Windows `PROCESS_SUSPEND_RESUME`.
pub const PROCESS_SUSPEND_RESUME: u32 = 0x0800;
/// Windows `PROCESS_QUERY_LIMITED_INFORMATION`.
pub const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
/// Windows `THREAD_SUSPEND_RESUME`.
pub const THREAD_SUSPEND_RESUME: u32 = 0x0002;
/// Windows `THREAD_GET_CONTEXT`.
pub const THREAD_GET_CONTEXT: u32 = 0x0008;
/// Windows `THREAD_SET_CONTEXT`.
pub const THREAD_SET_CONTEXT: u32 = 0x0010;
/// Windows `SYNCHRONIZE`.
pub const SYNCHRONIZE: u32 = 0x0010_0000;

/// Rights removed from untrusted process handles to the protected game:
/// reading, writing and mapping its memory, starting threads in it,
/// duplicating its handles and freezing it.
pub const PROCESS_STRIP: u32 = PROCESS_VM_READ
    | PROCESS_VM_WRITE
    | PROCESS_VM_OPERATION
    | PROCESS_CREATE_THREAD
    | PROCESS_DUP_HANDLE
    | PROCESS_SUSPEND_RESUME;

/// Rights removed from untrusted thread handles into the protected game:
/// reading or changing register state (used to hijack threads) and
/// suspending them.
pub const THREAD_STRIP: u32 = THREAD_GET_CONTEXT | THREAD_SET_CONTEXT | THREAD_SUSPEND_RESUME;

/// Largest number of extra trusted process ids the agent may register.
pub const MAX_TRUSTED: usize = 8;

/// Windows System process id. Always trusted.
pub const SYSTEM_PID: u32 = 4;

/// Kind of handle being opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectKind {
    /// A process handle.
    Process,
    /// A thread handle (filtered when the thread belongs to the game).
    Thread,
}

/// Everything [`decide`] needs, gathered by the callback.
#[derive(Debug, Clone, Copy)]
pub struct Request {
    /// Process or thread handle.
    pub kind: ObjectKind,
    /// The handle is a kernel handle (`OB_PRE_OPERATION_INFORMATION.KernelHandle`).
    pub kernel_handle: bool,
    /// Process id of the opener.
    pub requester_pid: u32,
    /// Process id that owns the target object.
    pub target_pid: u32,
    /// The opener is a protected process light (csrss, antimalware
    /// services). Those are signed by Microsoft and needed by the desktop.
    pub requester_is_ppl: bool,
    /// Access mask the opener asked for.
    pub desired: u32,
}

/// The armed protection state the agent configured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Armed {
    /// Process id of the protected game.
    pub protected_pid: u32,
    /// Extra trusted openers (the agent itself, the game launcher).
    /// Unused slots are 0.
    pub trusted: [u32; MAX_TRUSTED],
}

impl Armed {
    /// Returns `true` when `pid` is in the trusted list. Zero is never
    /// trusted (the idle process cannot open handles).
    pub fn is_trusted(&self, pid: u32) -> bool {
        pid != 0 && self.trusted.contains(&pid)
    }
}

/// Result of [`decide`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decision {
    /// Access mask to write back into the operation information.
    pub granted: u32,
    /// Rights that were removed. Zero means the request passes untouched
    /// and nothing is reported.
    pub stripped: u32,
}

impl Decision {
    fn pass(desired: u32) -> Decision {
        Decision {
            granted: desired,
            stripped: 0,
        }
    }
}

/// Decides which rights an open of the protected game keeps.
///
/// Passes untouched when: nothing is armed, the target is not the game,
/// the handle is a kernel handle, the opener is the game itself, the System
/// process, a protected process light, or in the trusted list.
pub fn decide(armed: Option<&Armed>, req: &Request) -> Decision {
    let Some(armed) = armed else {
        return Decision::pass(req.desired);
    };
    if armed.protected_pid == 0
        || req.target_pid != armed.protected_pid
        || req.kernel_handle
        || req.requester_pid == armed.protected_pid
        || req.requester_pid == SYSTEM_PID
        || req.requester_is_ppl
        || armed.is_trusted(req.requester_pid)
    {
        return Decision::pass(req.desired);
    }
    let strip = match req.kind {
        ObjectKind::Process => PROCESS_STRIP,
        ObjectKind::Thread => THREAD_STRIP,
    };
    let stripped = req.desired & strip;
    Decision {
        granted: req.desired & !strip,
        stripped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn armed() -> Armed {
        let mut trusted = [0; MAX_TRUSTED];
        trusted[0] = 900;
        Armed {
            protected_pid: 1000,
            trusted,
        }
    }

    fn req(requester: u32, desired: u32) -> Request {
        Request {
            kind: ObjectKind::Process,
            kernel_handle: false,
            requester_pid: requester,
            target_pid: 1000,
            requester_is_ppl: false,
            desired,
        }
    }

    #[test]
    fn strips_vm_rights_from_untrusted() {
        let d = decide(
            Some(&armed()),
            &req(2000, PROCESS_VM_READ | PROCESS_VM_WRITE | PROCESS_TERMINATE),
        );
        assert_eq!(d.granted, PROCESS_TERMINATE);
        assert_eq!(d.stripped, PROCESS_VM_READ | PROCESS_VM_WRITE);
    }

    #[test]
    fn terminate_and_query_always_survive() {
        let all = 0x001F_FFFF;
        let d = decide(Some(&armed()), &req(2000, all));
        assert_ne!(d.granted & PROCESS_TERMINATE, 0);
        assert_ne!(d.granted & PROCESS_QUERY_LIMITED_INFORMATION, 0);
        assert_ne!(d.granted & SYNCHRONIZE, 0);
        assert_eq!(d.granted & PROCESS_STRIP, 0);
        assert_eq!(d.granted | d.stripped, all);
    }

    #[test]
    fn passes_for_exempt_openers() {
        let a = armed();
        let want = PROCESS_VM_READ;
        for r in [1000, SYSTEM_PID, 900] {
            assert_eq!(decide(Some(&a), &req(r, want)).stripped, 0, "requester {r}");
        }
        let mut k = req(2000, want);
        k.kernel_handle = true;
        assert_eq!(decide(Some(&a), &k).stripped, 0);
        let mut p = req(2000, want);
        p.requester_is_ppl = true;
        assert_eq!(decide(Some(&a), &p).stripped, 0);
    }

    #[test]
    fn passes_when_not_armed_or_other_target() {
        assert_eq!(decide(None, &req(2000, PROCESS_VM_READ)).stripped, 0);
        let mut other = req(2000, PROCESS_VM_READ);
        other.target_pid = 1001;
        assert_eq!(decide(Some(&armed()), &other).stripped, 0);
        let zero = Armed {
            protected_pid: 0,
            trusted: [0; MAX_TRUSTED],
        };
        let mut z = req(2000, PROCESS_VM_READ);
        z.target_pid = 0;
        assert_eq!(decide(Some(&zero), &z).stripped, 0);
    }

    #[test]
    fn zero_pid_is_never_trusted() {
        assert!(!armed().is_trusted(0));
    }

    #[test]
    fn thread_handles_lose_context_rights() {
        let mut r = req(2000, THREAD_SET_CONTEXT | THREAD_GET_CONTEXT | SYNCHRONIZE);
        r.kind = ObjectKind::Thread;
        let d = decide(Some(&armed()), &r);
        assert_eq!(d.granted, SYNCHRONIZE);
        assert_eq!(d.stripped, THREAD_SET_CONTEXT | THREAD_GET_CONTEXT);
    }
}
