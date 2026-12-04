//! Control device and I/O control handling.
//!
//! The device is created with the SDDL from the studio identity
//! (`D:P(A;;GA;;;SY)(A;;GA;;;BA)`): only SYSTEM and administrators, which
//! means only the agent service, can open it. The default queue is
//! sequential and runs at `PASSIVE_LEVEL`, so batches are signed outside
//! any lock and the queue owned state needs no synchronization.
//!
//! Every request is validated before it is used:
//!
//! * unknown control codes fail with `STATUS_INVALID_DEVICE_REQUEST`;
//! * input and output sizes are checked by WDF against the minimum the
//!   operation needs, and again against the maximum;
//! * command buffers are parsed by `valkyr_sensor_proto::command`, which
//!   checks the magic, version, operation, lengths and every field;
//! * buffered I/O only: the driver never touches user addresses.

use crate::identity;
use crate::state::{self, SHARED};
use core::ptr::null_mut;
use valkyr_sensor_proto::batch::{BatchWriter, HEADER_LEN, SIG_LEN};
use valkyr_sensor_proto::command::{
    Command, Status, COMMAND_HEADER_LEN, IOCTL_COMMAND, IOCTL_READ_BATCH, IOCTL_STATUS,
    MAX_COMMAND_LEN, STATUS_LEN,
};
use valkyr_sensor_proto::event::EventKind;
use valkyr_sensor_proto::PROTO_VERSION;
use wdk_sys::{
    call_unsafe_wdf_function_binding, NTSTATUS, PVOID, PWDFDEVICE_INIT, STATUS_BUFFER_TOO_SMALL,
    STATUS_DEVICE_NOT_READY, STATUS_INSUFFICIENT_RESOURCES, STATUS_INVALID_DEVICE_REQUEST,
    STATUS_INVALID_PARAMETER, STATUS_SUCCESS, ULONG, UNICODE_STRING, USHORT, WDFDEVICE, WDFDRIVER,
    WDFQUEUE, WDFREQUEST, WDF_IO_QUEUE_CONFIG, WDF_NO_OBJECT_ATTRIBUTES, WDF_OBJECT_ATTRIBUTES,
};

struct DeviceCell(core::cell::UnsafeCell<WDFDEVICE>);
// SAFETY: written in DriverEntry and read in unload, both single threaded.
unsafe impl Sync for DeviceCell {}
static DEVICE: DeviceCell = DeviceCell(core::cell::UnsafeCell::new(null_mut()));

/// A `UNICODE_STRING` over a NUL terminated UTF-16 constant.
pub fn unicode(s: &'static [u16]) -> UNICODE_STRING {
    let chars = s.len().saturating_sub(1);
    UNICODE_STRING {
        Length: (chars * 2) as USHORT,
        MaximumLength: (s.len() * 2) as USHORT,
        Buffer: s.as_ptr().cast_mut(),
    }
}

/// Creates the control device, its symbolic link and the default queue.
///
/// IRQL: `PASSIVE_LEVEL`.
///
/// # Safety
///
/// Call once from `DriverEntry` with the framework driver handle.
pub unsafe fn create(driver: WDFDRIVER) -> NTSTATUS {
    let sddl = unicode(identity::DEVICE_SDDL);
    let name = unicode(identity::DEVICE_NAME);
    let link = unicode(identity::SYMLINK_NAME);
    // SAFETY: every pointer passed below is a valid local or static for
    // the duration of the call; failure paths free the init structure as
    // the framework requires.
    unsafe {
        let mut init: PWDFDEVICE_INIT =
            call_unsafe_wdf_function_binding!(WdfControlDeviceInitAllocate, driver, &sddl);
        if init.is_null() {
            return STATUS_INSUFFICIENT_RESOURCES;
        }
        call_unsafe_wdf_function_binding!(
            WdfDeviceInitSetIoType,
            init,
            wdk_sys::_WDF_DEVICE_IO_TYPE::WdfDeviceIoBuffered
        );
        let status = call_unsafe_wdf_function_binding!(WdfDeviceInitAssignName, init, &name);
        if !wdk_sys::NT_SUCCESS(status) {
            call_unsafe_wdf_function_binding!(WdfDeviceInitFree, init);
            return status;
        }
        let mut attributes = WDF_OBJECT_ATTRIBUTES {
            Size: core::mem::size_of::<WDF_OBJECT_ATTRIBUTES>() as ULONG,
            ExecutionLevel: wdk_sys::_WDF_EXECUTION_LEVEL::WdfExecutionLevelPassive,
            SynchronizationScope:
                wdk_sys::_WDF_SYNCHRONIZATION_SCOPE::WdfSynchronizationScopeInheritFromParent,
            ..WDF_OBJECT_ATTRIBUTES::default()
        };
        let mut device: WDFDEVICE = null_mut();
        let status = call_unsafe_wdf_function_binding!(
            WdfDeviceCreate,
            &mut init,
            &mut attributes,
            &mut device
        );
        if !wdk_sys::NT_SUCCESS(status) {
            if !init.is_null() {
                call_unsafe_wdf_function_binding!(WdfDeviceInitFree, init);
            }
            return status;
        }
        *DEVICE.0.get() = device;
        let status = call_unsafe_wdf_function_binding!(WdfDeviceCreateSymbolicLink, device, &link);
        if !wdk_sys::NT_SUCCESS(status) {
            delete();
            return status;
        }
        let mut queue_config = WDF_IO_QUEUE_CONFIG {
            Size: core::mem::size_of::<WDF_IO_QUEUE_CONFIG>() as ULONG,
            PowerManaged: wdk_sys::_WDF_TRI_STATE::WdfFalse,
            DefaultQueue: 1,
            DispatchType: wdk_sys::_WDF_IO_QUEUE_DISPATCH_TYPE::WdfIoQueueDispatchSequential,
            EvtIoDeviceControl: Some(evt_io_device_control),
            ..WDF_IO_QUEUE_CONFIG::default()
        };
        let mut queue: WDFQUEUE = null_mut();
        let status = call_unsafe_wdf_function_binding!(
            WdfIoQueueCreate,
            device,
            &mut queue_config,
            WDF_NO_OBJECT_ATTRIBUTES,
            &mut queue
        );
        if !wdk_sys::NT_SUCCESS(status) {
            delete();
            return status;
        }
        call_unsafe_wdf_function_binding!(WdfControlFinishInitializing, device);
    }
    STATUS_SUCCESS
}

/// Deletes the control device (and with it the link and the queue).
///
/// IRQL: `PASSIVE_LEVEL`.
///
/// # Safety
///
/// Call from DriverEntry failure paths or unload only.
pub unsafe fn delete() {
    // SAFETY: single threaded by contract; the handle is either null or a
    // device this driver created.
    unsafe {
        let device = *DEVICE.0.get();
        if !device.is_null() {
            call_unsafe_wdf_function_binding!(WdfObjectDelete, device as wdk_sys::WDFOBJECT);
            *DEVICE.0.get() = null_mut();
        }
    }
}

/// Sequential queue handler.
///
/// IRQL: `PASSIVE_LEVEL` (the device sets a passive execution level).
unsafe extern "C" fn evt_io_device_control(
    _queue: WDFQUEUE,
    request: WDFREQUEST,
    _output_len: usize,
    _input_len: usize,
    code: ULONG,
) {
    // SAFETY: `request` is a live request of this queue.
    let (status, info) = unsafe {
        match code {
            IOCTL_COMMAND => handle_command(request),
            IOCTL_READ_BATCH => handle_read_batch(request),
            IOCTL_STATUS => handle_status(request),
            _ => (STATUS_INVALID_DEVICE_REQUEST, 0),
        }
    };
    // SAFETY: completes the request exactly once.
    unsafe {
        call_unsafe_wdf_function_binding!(
            WdfRequestCompleteWithInformation,
            request,
            status,
            info as u64
        )
    };
}

/// Retrieves the input buffer as a slice of at least `min` bytes.
unsafe fn input<'a>(request: WDFREQUEST, min: usize) -> Result<&'a [u8], NTSTATUS> {
    let mut buf: PVOID = null_mut();
    let mut len: usize = 0;
    // SAFETY: WDF validates `min` and returns the system buffer of a
    // buffered request, valid until the request completes.
    unsafe {
        let status = call_unsafe_wdf_function_binding!(
            WdfRequestRetrieveInputBuffer,
            request,
            min,
            &mut buf,
            &mut len
        );
        if !wdk_sys::NT_SUCCESS(status) {
            return Err(status);
        }
        if buf.is_null() {
            return Err(STATUS_INVALID_PARAMETER);
        }
        Ok(core::slice::from_raw_parts(buf.cast::<u8>(), len))
    }
}

/// Retrieves the output buffer as a slice of at least `min` bytes.
unsafe fn output<'a>(request: WDFREQUEST, min: usize) -> Result<&'a mut [u8], NTSTATUS> {
    let mut buf: PVOID = null_mut();
    let mut len: usize = 0;
    // SAFETY: as for `input`; the output system buffer is writable.
    unsafe {
        let status = call_unsafe_wdf_function_binding!(
            WdfRequestRetrieveOutputBuffer,
            request,
            min,
            &mut buf,
            &mut len
        );
        if !wdk_sys::NT_SUCCESS(status) {
            return Err(status);
        }
        if buf.is_null() {
            return Err(STATUS_INVALID_PARAMETER);
        }
        Ok(core::slice::from_raw_parts_mut(buf.cast::<u8>(), len))
    }
}

unsafe fn handle_command(request: WDFREQUEST) -> (NTSTATUS, usize) {
    // SAFETY: called from the queue handler with a live request.
    let buf = match unsafe { input(request, COMMAND_HEADER_LEN) } {
        Ok(b) => b,
        Err(s) => return (s, 0),
    };
    if buf.len() > MAX_COMMAND_LEN {
        return (STATUS_INVALID_PARAMETER, 0);
    }
    let Ok(cmd) = Command::parse(buf) else {
        return (STATUS_INVALID_PARAMETER, 0);
    };
    // SAFETY: we are in the sequential queue handler.
    let q = unsafe { state::queue() };
    match cmd {
        Command::Arm { armed, session } => {
            q.writer = Some(BatchWriter::new(session));
            let ev = state::event(EventKind::Armed, armed.protected_pid, 0);
            SHARED.with(|s| {
                s.ring.clear();
                s.armed = Some(armed);
                let _ = s.ring.push(ev);
            });
        }
        Command::Disarm => {
            let ev = state::event(EventKind::Disarmed, 0, 0);
            SHARED.with(|s| {
                let pid = s.armed.map(|a| a.protected_pid).unwrap_or(0);
                s.armed = None;
                let mut ev = ev;
                ev.target_pid = pid;
                if !s.ring.push(ev) {
                    s.dropped_total = s.dropped_total.saturating_add(1);
                }
            });
        }
    }
    (STATUS_SUCCESS, 0)
}

unsafe fn handle_read_batch(request: WDFREQUEST) -> (NTSTATUS, usize) {
    // SAFETY: called from the queue handler with a live request.
    let out = match unsafe { output(request, HEADER_LEN + SIG_LEN) } {
        Ok(b) => b,
        Err(s) => return (s, 0),
    };
    // SAFETY: we are in the sequential queue handler.
    let q = unsafe { state::queue() };
    let (Some(writer), Some(key)) = (q.writer.as_mut(), state::signing_key()) else {
        return (STATUS_DEVICE_NOT_READY, 0);
    };
    // Drain under the lock (a copy per event), sign without it.
    let room = q
        .scratch
        .len()
        .min((out.len() - HEADER_LEN - SIG_LEN) / valkyr_sensor_proto::batch::RECORD_LEN);
    let (n, dropped) = SHARED.with(|s| {
        let mut n = 0;
        while n < room {
            match s.ring.pop() {
                Some(e) => {
                    q.scratch[n] = e;
                    n += 1;
                }
                None => break,
            }
        }
        (n, s.ring.take_dropped())
    });
    let mut i = 0;
    let written = writer.write(
        key,
        dropped,
        || {
            let e = (i < n).then(|| q.scratch[i]);
            i += 1;
            e
        },
        &mut q.out[..],
    );
    match written {
        Ok(len) if len <= out.len() => {
            out[..len].copy_from_slice(&q.out[..len]);
            (STATUS_SUCCESS, len)
        }
        Ok(_) => (STATUS_BUFFER_TOO_SMALL, 0),
        Err(_) => (STATUS_INVALID_PARAMETER, 0),
    }
}

unsafe fn handle_status(request: WDFREQUEST) -> (NTSTATUS, usize) {
    // SAFETY: called from the queue handler with a live request.
    let out = match unsafe { output(request, STATUS_LEN) } {
        Ok(b) => b,
        Err(s) => return (s, 0),
    };
    let (armed, pending, dropped_total) =
        SHARED.with(|s| (s.armed, s.ring.len() as u32, s.dropped_total));
    let status = Status {
        version: PROTO_VERSION,
        armed: armed.is_some(),
        protected_pid: armed.map(|a| a.protected_pid).unwrap_or(0),
        pending,
        dropped_total,
        public_key: identity::REPORT_PUBLIC_KEY,
    };
    match status.encode(out) {
        Ok(len) => (STATUS_SUCCESS, len),
        Err(_) => (STATUS_BUFFER_TOO_SMALL, 0),
    }
}
