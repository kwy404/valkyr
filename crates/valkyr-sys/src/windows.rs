//! Windows implementations. All Win32 functions are declared here by hand
//! (no external bindings crate) and only ever applied to the current
//! process, the current thread, or window handles for read only queries.

use crate::{CoveringWindow, Probe, WindowRect};
use core::ffi::c_void;

type Handle = *mut c_void;
type Hwnd = *mut c_void;

#[repr(C)]
#[derive(Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

/// x86_64 `CONTEXT` structure as an opaque, correctly sized and aligned
/// byte blob. Only `ContextFlags` and `Dr0` to `Dr3` are accessed, at their
/// documented offsets.
#[cfg(target_arch = "x86_64")]
#[repr(C, align(16))]
struct Context {
    bytes: [u8; CONTEXT_SIZE],
}

#[cfg(target_arch = "x86_64")]
const CONTEXT_SIZE: usize = 1232;
#[cfg(target_arch = "x86_64")]
const CONTEXT_FLAGS_OFFSET: usize = 0x30;
#[cfg(target_arch = "x86_64")]
const DR0_OFFSET: usize = 0x48;
/// `CONTEXT_AMD64 | CONTEXT_DEBUG_REGISTERS`.
#[cfg(target_arch = "x86_64")]
const CONTEXT_DEBUG_REGISTERS: u32 = 0x0010_0010;

const GW_HWNDPREV: u32 = 3;
const GWL_EXSTYLE: i32 = -20;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
const WS_EX_LAYERED: u32 = 0x0008_0000;
/// Upper bound on the z order walk, protects against handle cycles.
const MAX_WINDOWS: usize = 4096;

#[link(name = "kernel32")]
extern "system" {
    fn IsDebuggerPresent() -> i32;
    #[cfg(target_arch = "x86_64")]
    fn GetCurrentThread() -> Handle;
    #[cfg(target_arch = "x86_64")]
    fn GetThreadContext(thread: Handle, context: *mut Context) -> i32;
    fn GetCurrentProcess() -> Handle;
    fn GetCurrentProcessId() -> u32;
    fn K32EnumProcessModules(
        process: Handle,
        modules: *mut Handle,
        cb: u32,
        needed: *mut u32,
    ) -> i32;
    fn GetModuleFileNameW(module: Handle, name: *mut u16, size: u32) -> u32;
    fn GetModuleHandleW(name: *const u16) -> Handle;
}

#[link(name = "user32")]
extern "system" {
    fn IsWindow(hwnd: Hwnd) -> i32;
    fn IsWindowVisible(hwnd: Hwnd) -> i32;
    fn IsIconic(hwnd: Hwnd) -> i32;
    fn GetWindow(hwnd: Hwnd, cmd: u32) -> Hwnd;
    fn GetWindowRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
    fn GetWindowTextW(hwnd: Hwnd, buf: *mut u16, max: i32) -> i32;
    fn GetWindowThreadProcessId(hwnd: Hwnd, pid: *mut u32) -> u32;
    #[cfg(target_pointer_width = "64")]
    fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
    #[cfg(target_pointer_width = "32")]
    fn GetWindowLongW(hwnd: Hwnd, index: i32) -> i32;
}

pub(crate) fn debugger_present() -> Probe {
    // SAFETY: IsDebuggerPresent takes no arguments and only reads the PEB of
    // the current process.
    let r = unsafe { IsDebuggerPresent() };
    Probe::from_detected(r != 0)
}

#[cfg(target_arch = "x86_64")]
pub(crate) fn hardware_breakpoints_on_current_thread() -> Probe {
    let mut ctx = Context {
        bytes: [0u8; CONTEXT_SIZE],
    };
    ctx.bytes[CONTEXT_FLAGS_OFFSET..CONTEXT_FLAGS_OFFSET + 4]
        .copy_from_slice(&CONTEXT_DEBUG_REGISTERS.to_le_bytes());
    // SAFETY: GetCurrentThread returns a pseudo handle that needs no
    // closing. `ctx` is a writable, 16 byte aligned buffer of the exact
    // x86_64 CONTEXT size, with ContextFlags set so only the debug
    // registers are written.
    let ok = unsafe { GetThreadContext(GetCurrentThread(), &mut ctx) };
    if ok == 0 {
        return Probe::Unsupported;
    }
    let any_set = (0..4).any(|i| {
        let off = DR0_OFFSET + i * 8;
        let mut reg = [0u8; 8];
        reg.copy_from_slice(&ctx.bytes[off..off + 8]);
        u64::from_le_bytes(reg) != 0
    });
    Probe::from_detected(any_set)
}

fn module_file_name(module: Handle) -> Option<String> {
    let mut cap: usize = 512;
    loop {
        let mut buf = vec![0u16; cap];
        // SAFETY: `buf` is a writable buffer of `cap` UTF-16 units and the
        // module handle comes from our own process module list.
        let len = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), cap as u32) } as usize;
        if len == 0 {
            return None;
        }
        if len < cap {
            return Some(String::from_utf16_lossy(&buf[..len]));
        }
        if cap >= 32768 {
            return None;
        }
        cap *= 2;
    }
}

pub(crate) fn own_module_paths() -> Option<Vec<String>> {
    let mut modules: Vec<Handle> = vec![core::ptr::null_mut(); 256];
    loop {
        let cb = (modules.len() * core::mem::size_of::<Handle>()) as u32;
        let mut needed: u32 = 0;
        // SAFETY: the pseudo handle from GetCurrentProcess refers to our own
        // process; `modules` is writable for `cb` bytes and `needed` is a
        // valid out pointer.
        let ok = unsafe {
            K32EnumProcessModules(GetCurrentProcess(), modules.as_mut_ptr(), cb, &mut needed)
        };
        if ok == 0 {
            return None;
        }
        let count = needed as usize / core::mem::size_of::<Handle>();
        if needed <= cb {
            modules.truncate(count);
            break;
        }
        if count > 65536 {
            return None;
        }
        modules = vec![core::ptr::null_mut(); count + 16];
    }
    Some(modules.into_iter().filter_map(module_file_name).collect())
}

fn window_rect(hwnd: Hwnd) -> Option<WindowRect> {
    let mut r = Rect::default();
    // SAFETY: `r` is a valid writable RECT; an invalid handle only makes the
    // call fail.
    let ok = unsafe { GetWindowRect(hwnd, &mut r) };
    if ok == 0 {
        return None;
    }
    Some(WindowRect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    })
}

fn ex_style(hwnd: Hwnd) -> u32 {
    #[cfg(target_pointer_width = "64")]
    {
        // SAFETY: read only query of a window attribute.
        (unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) }) as u32
    }
    #[cfg(target_pointer_width = "32")]
    {
        // SAFETY: read only query of a window attribute.
        (unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) }) as u32
    }
}

fn window_title(hwnd: Hwnd) -> String {
    let mut buf = [0u16; 512];
    // SAFETY: `buf` is writable for 512 UTF-16 units including the
    // terminator. For windows of other processes this reads the cached
    // caption without sending a message.
    let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    let len = usize::try_from(len).unwrap_or(0).min(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

pub(crate) fn windows_covering(game_window: isize) -> Option<Vec<CoveringWindow>> {
    let game = game_window as Hwnd;
    // SAFETY: IsWindow accepts any value and only validates it.
    if game.is_null() || unsafe { IsWindow(game) } == 0 {
        return None;
    }
    let game_rect = window_rect(game)?;
    // SAFETY: no arguments, returns our own process id.
    let own_pid = unsafe { GetCurrentProcessId() };
    let mut out = Vec::new();
    let mut current = game;
    for _ in 0..MAX_WINDOWS {
        // SAFETY: read only z order query; a stale handle makes it return
        // null, which ends the walk.
        current = unsafe { GetWindow(current, GW_HWNDPREV) };
        if current.is_null() {
            break;
        }
        // SAFETY: read only queries on a window handle.
        let visible = unsafe { IsWindowVisible(current) != 0 && IsIconic(current) == 0 };
        if !visible {
            continue;
        }
        let Some(rect) = window_rect(current) else {
            continue;
        };
        if rect.is_empty() || !rect.intersects(&game_rect) {
            continue;
        }
        let mut pid: u32 = 0;
        // SAFETY: `pid` is a valid out pointer; read only query.
        unsafe { GetWindowThreadProcessId(current, &mut pid) };
        let same_process = pid == own_pid;
        let style = ex_style(current);
        out.push(CoveringWindow {
            title: if same_process {
                String::new()
            } else {
                window_title(current)
            },
            rect,
            topmost: style & WS_EX_TOPMOST != 0,
            layered: style & WS_EX_LAYERED != 0,
            transparent: style & WS_EX_TRANSPARENT != 0,
            same_process,
        });
    }
    Some(out)
}

fn read_u16(b: &[u8], off: usize) -> Option<u16> {
    let s = b.get(off..off + 2)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32(b: &[u8], off: usize) -> Option<u32> {
    let s = b.get(off..off + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// Location of the code section inside the main image.
#[derive(Debug, PartialEq, Eq)]
struct SectionSpan {
    rva: usize,
    len: usize,
}

/// Finds `.text` (or the first executable section) in PE headers.
/// `headers` must start at the image base. Pure bounds checked parsing: a
/// section table that does not fit in `headers` yields `None`.
fn find_code_section(headers: &[u8]) -> Option<SectionSpan> {
    const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;
    if headers.get(0..2)? != b"MZ" {
        return None;
    }
    let nt = read_u32(headers, 0x3c)? as usize;
    if headers.get(nt..nt + 4)? != b"PE\0\0" {
        return None;
    }
    let file_header = nt + 4;
    let sections = read_u16(headers, file_header + 2)? as usize;
    let opt_size = read_u16(headers, file_header + 16)? as usize;
    let opt = file_header + 20;
    // SizeOfImage and SizeOfHeaders sit at the same offsets for PE32 and
    // PE32+.
    let size_of_image = read_u32(headers, opt + 56)? as usize;
    let table = opt + opt_size;
    let mut fallback = None;
    for i in 0..sections {
        let s = table + i * 40;
        let name = headers.get(s..s + 8)?;
        let vsize = read_u32(headers, s + 8)? as usize;
        let rva = read_u32(headers, s + 12)? as usize;
        let raw = read_u32(headers, s + 16)? as usize;
        let flags = read_u32(headers, s + 36)?;
        let len = if vsize == 0 { raw } else { vsize };
        if len == 0 || rva.checked_add(len)? > size_of_image {
            continue;
        }
        let span = SectionSpan { rva, len };
        if name == b".text\0\0\0" {
            return Some(span);
        }
        if fallback.is_none() && flags & IMAGE_SCN_MEM_EXECUTE != 0 {
            fallback = Some(span);
        }
    }
    fallback
}

pub(crate) fn own_code_section() -> Option<(usize, Vec<u8>)> {
    const PAGE: usize = 4096;
    // SAFETY: a null name returns the base of the main module of our own
    // process; the handle needs no release.
    let base = unsafe { GetModuleHandleW(core::ptr::null()) } as *const u8;
    if base.is_null() {
        return None;
    }
    // SAFETY: the loader always maps at least the first page of the image
    // (the PE headers) readable for the lifetime of the process.
    let first_page = unsafe { core::slice::from_raw_parts(base, PAGE) };
    let span = find_code_section(first_page)?;
    // SAFETY: `span` was validated to lie inside SizeOfImage of the main
    // module, which stays mapped for the lifetime of the process, and code
    // sections are mapped readable (execute + read).
    let code = unsafe { core::slice::from_raw_parts(base.add(span.rva), span.len) };
    Some((base as usize + span.rva, code.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_pe(section_name: &[u8; 8], flags: u32, size_of_image: u32) -> Vec<u8> {
        let mut h = vec![0u8; 1024];
        h[0..2].copy_from_slice(b"MZ");
        h[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        h[0x80..0x84].copy_from_slice(b"PE\0\0");
        let fh = 0x84;
        h[fh + 2..fh + 4].copy_from_slice(&1u16.to_le_bytes());
        h[fh + 16..fh + 18].copy_from_slice(&240u16.to_le_bytes());
        let opt = fh + 20;
        h[opt + 56..opt + 60].copy_from_slice(&size_of_image.to_le_bytes());
        let s = opt + 240;
        h[s..s + 8].copy_from_slice(section_name);
        h[s + 8..s + 12].copy_from_slice(&0x200u32.to_le_bytes());
        h[s + 12..s + 16].copy_from_slice(&0x1000u32.to_le_bytes());
        h[s + 36..s + 40].copy_from_slice(&flags.to_le_bytes());
        h
    }

    #[test]
    fn parses_text_section() {
        let h = fake_pe(b".text\0\0\0", 0, 0x2000);
        let span = find_code_section(&h).unwrap();
        assert_eq!(
            span,
            SectionSpan {
                rva: 0x1000,
                len: 0x200
            }
        );
    }

    #[test]
    fn falls_back_to_executable_section() {
        let h = fake_pe(b"CODE\0\0\0\0", 0x2000_0000, 0x2000);
        assert!(find_code_section(&h).is_some());
        let h = fake_pe(b"DATA\0\0\0\0", 0, 0x2000);
        assert!(find_code_section(&h).is_none());
    }

    #[test]
    fn rejects_out_of_image_section() {
        let h = fake_pe(b".text\0\0\0", 0, 0x1100);
        assert!(find_code_section(&h).is_none());
        assert!(find_code_section(b"XX").is_none());
    }
}
