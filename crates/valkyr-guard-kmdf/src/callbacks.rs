//! Kernel callbacks. Each one first copies the armed state (one spin lock
//! round trip) and returns at once when nothing is armed or the event does
//! not concern the protected game, so the cost on an idle system is a few
//! instructions per callback.

use crate::device::unicode;
use crate::identity;
use crate::state::{self, SHARED};
use core::cell::UnsafeCell;
use core::ptr::null_mut;
use valkyr_sensor_proto::access::{decide, ObjectKind, Request};
use valkyr_sensor_proto::event::EventKind;
use valkyr_sensor_proto::image::{classify, file_name_of, ImageLoad, ImageVerdict};
use wdk_sys::ntddk::{
    IoGetCurrentProcess, ObRegisterCallbacks, ObUnRegisterCallbacks, PsGetCurrentProcessId,
    PsGetProcessId, PsGetThreadProcessId, PsProcessType, PsRemoveCreateThreadNotifyRoutine,
    PsRemoveLoadImageNotifyRoutine, PsSetCreateProcessNotifyRoutineEx,
    PsSetCreateThreadNotifyRoutine, PsSetLoadImageNotifyRoutine, PsThreadType,
};
use wdk_sys::{
    BOOLEAN, HANDLE, NTSTATUS, OB_CALLBACK_REGISTRATION, OB_OPERATION_HANDLE_CREATE,
    OB_OPERATION_HANDLE_DUPLICATE, OB_OPERATION_REGISTRATION, OB_PREOP_CALLBACK_STATUS, PEPROCESS,
    PETHREAD, PIMAGE_INFO, POB_PRE_OPERATION_INFORMATION, PPS_CREATE_NOTIFY_INFO, PUNICODE_STRING,
    PVOID, STATUS_SUCCESS,
};

extern "system" {
    // Exported by ntoskrnl and used by many security drivers; declared
    // here because the WDK headers do not prototype them.
    fn PsGetProcessImageFileName(process: PEPROCESS) -> *const u8;
    fn PsIsProtectedProcessLight(process: PEPROCESS) -> BOOLEAN;
}

const OB_FLT_REGISTRATION_VERSION: u16 = 0x0100;

struct Registration {
    ob_handle: PVOID,
    process: bool,
    thread: bool,
    image: bool,
}

struct RegCell(UnsafeCell<Registration>);
// SAFETY: written in DriverEntry and unload only, both single threaded.
unsafe impl Sync for RegCell {}
static REG: RegCell = RegCell(UnsafeCell::new(Registration {
    ob_handle: null_mut(),
    process: false,
    thread: false,
    image: false,
}));

fn pid(h: HANDLE) -> u32 {
    h as usize as u32
}

/// Image file name (15 ANSI characters at most) of the current process.
///
/// IRQL: `<= DISPATCH_LEVEL`; reads a field of the process object, no
/// allocation.
fn current_image_name() -> [u8; 16] {
    let mut out = [0u8; 16];
    // SAFETY: IoGetCurrentProcess never fails; the returned name points
    // into the process object, NUL terminated within 15 characters.
    unsafe {
        let p = PsGetProcessImageFileName(IoGetCurrentProcess());
        if !p.is_null() {
            for (i, slot) in out.iter_mut().take(15).enumerate() {
                let c = *p.add(i);
                if c == 0 {
                    break;
                }
                *slot = c;
            }
        }
    }
    out
}

fn name_len(n: &[u8; 16]) -> usize {
    n.iter().position(|c| *c == 0).unwrap_or(n.len())
}

/// Registers every callback. Rolls back on failure.
///
/// IRQL: `PASSIVE_LEVEL`.
///
/// # Safety
///
/// Call once from `DriverEntry`.
pub unsafe fn register() -> NTSTATUS {
    // SAFETY: single threaded (DriverEntry); the registration structures
    // are copied by ObRegisterCallbacks; callbacks are static functions.
    unsafe {
        let reg = &mut *REG.0.get();
        let mut ops = [
            OB_OPERATION_REGISTRATION {
                ObjectType: core::ptr::addr_of!(PsProcessType).read(),
                Operations: OB_OPERATION_HANDLE_CREATE | OB_OPERATION_HANDLE_DUPLICATE,
                PreOperation: Some(pre_operation),
                PostOperation: None,
            },
            OB_OPERATION_REGISTRATION {
                ObjectType: core::ptr::addr_of!(PsThreadType).read(),
                Operations: OB_OPERATION_HANDLE_CREATE | OB_OPERATION_HANDLE_DUPLICATE,
                PreOperation: Some(pre_operation),
                PostOperation: None,
            },
        ];
        let mut cb = OB_CALLBACK_REGISTRATION {
            Version: OB_FLT_REGISTRATION_VERSION,
            OperationRegistrationCount: ops.len() as u16,
            Altitude: unicode(identity::ALTITUDE),
            RegistrationContext: null_mut(),
            OperationRegistration: ops.as_mut_ptr(),
        };
        let status = ObRegisterCallbacks(&mut cb, &mut reg.ob_handle);
        if !wdk_sys::NT_SUCCESS(status) {
            reg.ob_handle = null_mut();
            return status;
        }
        let status = PsSetCreateProcessNotifyRoutineEx(Some(process_notify), 0);
        if !wdk_sys::NT_SUCCESS(status) {
            unregister();
            return status;
        }
        reg.process = true;
        let status = PsSetCreateThreadNotifyRoutine(Some(thread_notify));
        if !wdk_sys::NT_SUCCESS(status) {
            unregister();
            return status;
        }
        reg.thread = true;
        let status = PsSetLoadImageNotifyRoutine(Some(image_notify));
        if !wdk_sys::NT_SUCCESS(status) {
            unregister();
            return status;
        }
        reg.image = true;
    }
    STATUS_SUCCESS
}

/// Removes every registered callback.
///
/// IRQL: `PASSIVE_LEVEL`.
///
/// # Safety
///
/// Call from DriverEntry failure paths or unload only.
pub unsafe fn unregister() {
    // SAFETY: single threaded by contract; each removal matches a
    // successful registration recorded in REG.
    unsafe {
        let reg = &mut *REG.0.get();
        if reg.image {
            let _ = PsRemoveLoadImageNotifyRoutine(Some(image_notify));
            reg.image = false;
        }
        if reg.thread {
            let _ = PsRemoveCreateThreadNotifyRoutine(Some(thread_notify));
            reg.thread = false;
        }
        if reg.process {
            let _ = PsSetCreateProcessNotifyRoutineEx(Some(process_notify), 1);
            reg.process = false;
        }
        if !reg.ob_handle.is_null() {
            ObUnRegisterCallbacks(reg.ob_handle);
            reg.ob_handle = null_mut();
        }
    }
    SHARED.with(|s| s.armed = None);
}

/// Handle create and duplicate on process and thread objects.
///
/// IRQL: `PASSIVE_LEVEL` (documented `<= APC_LEVEL`). Hot path: no
/// allocation, one spin lock round trip when nothing is armed.
unsafe extern "C" fn pre_operation(
    _ctx: PVOID,
    info: POB_PRE_OPERATION_INFORMATION,
) -> OB_PREOP_CALLBACK_STATUS {
    const OB_PREOP_SUCCESS: OB_PREOP_CALLBACK_STATUS = 0;
    let Some(armed) = state::SHARED.armed() else {
        return OB_PREOP_SUCCESS;
    };
    if info.is_null() {
        return OB_PREOP_SUCCESS;
    }
    // SAFETY: the object manager passes a valid structure for the
    // duration of the call. `Flags` (bit 0 is KernelHandle) is the 32 bit
    // word right after `Operation`, read through a raw pointer so the code
    // does not depend on the binding's name for the anonymous union.
    unsafe {
        let i = &mut *info;
        let flags = *(info as *const u32).add(1);
        let process_type = core::ptr::addr_of!(PsProcessType).read();
        let is_process = i.ObjectType == *process_type;
        let target_pid = if is_process {
            pid(PsGetProcessId(i.Object as PEPROCESS))
        } else {
            pid(PsGetThreadProcessId(i.Object as PETHREAD))
        };
        if target_pid != armed.protected_pid {
            return OB_PREOP_SUCCESS;
        }
        let params = i.Parameters;
        if params.is_null() {
            return OB_PREOP_SUCCESS;
        }
        let duplicate = i.Operation == OB_OPERATION_HANDLE_DUPLICATE;
        let desired = if duplicate {
            (*params).DuplicateHandleInformation.DesiredAccess
        } else {
            (*params).CreateHandleInformation.DesiredAccess
        };
        let requester = IoGetCurrentProcess();
        let req = Request {
            kind: if is_process {
                ObjectKind::Process
            } else {
                ObjectKind::Thread
            },
            kernel_handle: flags & 1 != 0,
            requester_pid: pid(PsGetCurrentProcessId()),
            target_pid,
            requester_is_ppl: PsIsProtectedProcessLight(requester) != 0,
            desired,
        };
        let d = decide(Some(&armed), &req);
        if d.stripped == 0 {
            return OB_PREOP_SUCCESS;
        }
        if duplicate {
            (*params).DuplicateHandleInformation.DesiredAccess = d.granted;
        } else {
            (*params).CreateHandleInformation.DesiredAccess = d.granted;
        }
        let name = current_image_name();
        let mut ev = state::event(EventKind::HandleStripped, target_pid, req.requester_pid)
            .with_name_bytes(&name[..name_len(&name)]);
        ev.detail = if is_process { 0 } else { 1 };
        ev.desired = desired;
        ev.stripped = d.stripped;
        SHARED.push(ev);
    }
    OB_PREOP_SUCCESS
}

/// Process creation and exit. Disarms when the protected game exits.
///
/// IRQL: `PASSIVE_LEVEL`.
unsafe extern "C" fn process_notify(
    _process: PEPROCESS,
    process_id: HANDLE,
    create_info: PPS_CREATE_NOTIFY_INFO,
) {
    if !create_info.is_null() {
        return;
    }
    let exiting = pid(process_id);
    let ev = state::event(EventKind::GameExited, exiting, 0);
    SHARED.with(|s| {
        if s.armed.is_some_and(|a| a.protected_pid == exiting) {
            s.armed = None;
            if !s.ring.push(ev) {
                s.dropped_total = s.dropped_total.saturating_add(1);
            }
        }
    });
}

/// Thread creation. Runs in the context of the creating thread, so the
/// current process is the creator.
///
/// IRQL: `PASSIVE_LEVEL`.
unsafe extern "C" fn thread_notify(process_id: HANDLE, _thread_id: HANDLE, create: BOOLEAN) {
    if create == 0 {
        return;
    }
    let Some(armed) = SHARED.armed() else { return };
    let target = pid(process_id);
    if target != armed.protected_pid {
        return;
    }
    // SAFETY: plain query of the current process id.
    let creator = pid(unsafe { PsGetCurrentProcessId() });
    if creator == target
        || creator == valkyr_sensor_proto::access::SYSTEM_PID
        || armed.is_trusted(creator)
    {
        return;
    }
    let name = current_image_name();
    SHARED.push(
        state::event(EventKind::RemoteThread, target, creator)
            .with_name_bytes(&name[..name_len(&name)]),
    );
}

/// Image loads. Only kernel drivers are classified, and only while armed.
///
/// IRQL: `PASSIVE_LEVEL`.
unsafe extern "C" fn image_notify(
    full_name: PUNICODE_STRING,
    _process_id: HANDLE,
    info: PIMAGE_INFO,
) {
    if info.is_null() || full_name.is_null() {
        return;
    }
    let Some(armed) = SHARED.armed() else { return };
    // SAFETY: IMAGE_INFO starts with the 32 bit `Properties` word:
    // bit 8 SystemModeImage, bit 10 ExtendedInfoPresent, bits 12..15
    // ImageSignatureLevel. The name buffer holds `Length` bytes.
    let (properties, name) = unsafe {
        let props = *(info as *const u32);
        let n = &*full_name;
        let units = if n.Buffer.is_null() {
            &[][..]
        } else {
            core::slice::from_raw_parts(n.Buffer, (n.Length / 2) as usize)
        };
        (props, units)
    };
    let system_mode = properties & (1 << 8) != 0;
    if !system_mode {
        return;
    }
    let extended = properties & (1 << 10) != 0;
    let file = file_name_of(name);
    let verdict = classify(&ImageLoad {
        system_mode,
        signature_level: extended.then_some(((properties >> 12) & 0xf) as u8),
        file_name: file,
    });
    if verdict == ImageVerdict::Ok {
        return;
    }
    let mut ev = state::event(EventKind::DriverLoad, armed.protected_pid, 0).with_name(file);
    ev.detail = verdict as u8;
    SHARED.push(ev);
}
