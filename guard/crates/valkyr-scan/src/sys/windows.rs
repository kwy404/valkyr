//! Windows probes.
//!
//! Scope rules, enforced by what this file calls:
//!
//! * Memory reads go through `ReadProcessMemory` on the game's own process
//!   (`GetCurrentProcess`), never another process.
//! * Other processes are only seen through system wide metadata: the
//!   Toolhelp process list (file names), the system handle table (filtered
//!   at once to handles that point at the game), top level windows (class
//!   name and styles; titles are never read) and the driver list.
//! * Signature checks use `WinVerifyTrust` with cache only URL retrieval
//!   and no revocation check, so they never go to the network.

use crate::debugreg::{DebugRegs, ExceptionCounts};
use crate::handles::HandleEntry;
use crate::memory::{Backing, Region};
use crate::model::{file_name, ModuleInfo, Section};
use crate::pe::{self, Export, Import};
use crate::scanner::{Probes, Trust, WindowInfo};
use crate::threads::ThreadInfo;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use windows_sys::Wdk::System::SystemInformation::NtQuerySystemInformation;
use windows_sys::Wdk::System::Threading::{
    NtQueryInformationProcess, NtQueryInformationThread, ProcessDebugPort,
    ThreadQuerySetWin32StartAddress,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, BOOL, HANDLE, HMODULE, HWND, INVALID_HANDLE_VALUE, LPARAM, RECT,
};
use windows_sys::Win32::Security::WinTrust::{
    WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0,
    WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE, WTD_REVOCATION_CHECK_NONE,
    WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
};
use windows_sys::Win32::System::Diagnostics::Debug::{
    AddVectoredExceptionHandler, ReadProcessMemory, EXCEPTION_POINTERS,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, Thread32First, Thread32Next,
    PROCESSENTRY32W, TH32CS_SNAPPROCESS, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Memory::{
    VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, MEM_IMAGE, MEM_MAPPED, PAGE_GUARD,
};
use windows_sys::Win32::System::ProcessStatus::{
    K32EnumDeviceDrivers, K32EnumProcessModules, K32GetDeviceDriverBaseNameW,
    K32GetModuleFileNameExW, K32GetModuleInformation, MODULEINFO,
};
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, EnumServicesStatusExW, OpenSCManagerW, ENUM_SERVICE_STATUS_PROCESSW,
    SC_ENUM_PROCESS_INFO, SC_MANAGER_ENUMERATE_SERVICE, SERVICE_ACTIVE, SERVICE_DRIVER,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenThread, PROCESS_QUERY_LIMITED_INFORMATION,
    THREAD_GET_CONTEXT, THREAD_QUERY_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible, GWL_EXSTYLE, WS_EX_LAYERED, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

/// Owned handle closed on drop.
struct Owned(HANDLE);

impl Owned {
    fn new(h: HANDLE) -> Option<Owned> {
        (!h.is_null() && h != INVALID_HANDLE_VALUE).then_some(Owned(h))
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: the handle was returned open by the OS and is closed once.
        unsafe { CloseHandle(self.0) };
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

// Exception observer. Counters only: the handler never touches the
// exception and always lets the search continue.
static SINGLE_STEP: AtomicU64 = AtomicU64::new(0);
static GUARD_PAGE: AtomicU64 = AtomicU64::new(0);
static BREAKPOINT: AtomicU64 = AtomicU64::new(0);
static OBSERVER: AtomicBool = AtomicBool::new(false);

const STATUS_GUARD_PAGE_VIOLATION: i32 = 0x8000_0001u32 as i32;
const STATUS_BREAKPOINT: i32 = 0x8000_0003u32 as i32;
const STATUS_SINGLE_STEP: i32 = 0x8000_0004u32 as i32;
const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004u32 as i32;
const EXCEPTION_CONTINUE_SEARCH: i32 = 0;

unsafe extern "system" fn observer(info: *mut EXCEPTION_POINTERS) -> i32 {
    // SAFETY: the OS passes valid exception pointers to vectored handlers;
    // both pointers are checked for null before use.
    let code = unsafe {
        if info.is_null() || (*info).ExceptionRecord.is_null() {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        (*(*info).ExceptionRecord).ExceptionCode
    };
    match code {
        STATUS_SINGLE_STEP => SINGLE_STEP.fetch_add(1, Ordering::Relaxed),
        STATUS_GUARD_PAGE_VIOLATION => GUARD_PAGE.fetch_add(1, Ordering::Relaxed),
        STATUS_BREAKPOINT => BREAKPOINT.fetch_add(1, Ordering::Relaxed),
        _ => 0,
    };
    EXCEPTION_CONTINUE_SEARCH
}

/// Windows implementation of [`Probes`].
pub struct SystemProbes {
    game_window: Option<isize>,
    trust_cache: HashMap<String, Trust>,
    windows_dir: String,
}

impl Default for SystemProbes {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemProbes {
    /// Creates the probes and registers the exception observer (once per
    /// process, as the first vectored handler).
    pub fn new() -> Self {
        if !OBSERVER.swap(true, Ordering::SeqCst) {
            // SAFETY: `observer` matches PVECTORED_EXCEPTION_HANDLER, has
            // a static lifetime and only touches atomics.
            unsafe { AddVectoredExceptionHandler(1, Some(observer)) };
        }
        let windows_dir = std::env::var("SystemRoot")
            .unwrap_or_else(|_| "C:\\Windows".into())
            .to_ascii_lowercase();
        SystemProbes {
            game_window: None,
            trust_cache: HashMap::new(),
            windows_dir,
        }
    }

    /// Sets the game's main window (raw `HWND`), used to decide which
    /// windows cover it.
    pub fn with_game_window(mut self, hwnd: isize) -> Self {
        self.game_window = Some(hwnd);
        self
    }

    fn module_handles() -> Vec<HMODULE> {
        let mut mods: Vec<HMODULE> = vec![std::ptr::null_mut(); 1024];
        let mut needed = 0u32;
        // SAFETY: the buffer holds `mods.len()` handles and its byte size
        // is passed; `needed` receives the size required.
        let ok = unsafe {
            K32EnumProcessModules(
                GetCurrentProcess(),
                mods.as_mut_ptr(),
                (mods.len() * 8) as u32,
                &mut needed,
            )
        };
        if ok == 0 {
            return Vec::new();
        }
        let n = (needed as usize / std::mem::size_of::<HMODULE>()).min(mods.len());
        mods.truncate(n);
        mods
    }

    fn reader(&mut self) -> impl FnMut(u64, usize) -> Option<Vec<u8>> {
        |a, l| read_self(a, l)
    }
}

fn read_self(addr: u64, len: usize) -> Option<Vec<u8>> {
    if len == 0 || len > 64 << 20 || addr == 0 {
        return None;
    }
    let mut buf = vec![0u8; len];
    let mut done = 0usize;
    // SAFETY: reads from our own process into a buffer of `len` bytes;
    // the call fails cleanly (instead of faulting) on unmapped pages.
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            addr as usize as *const c_void,
            buf.as_mut_ptr().cast(),
            len,
            &mut done,
        )
    };
    (ok != 0 && done == len).then_some(buf)
}

fn proc_address(module: &str, name: &str) -> Option<u64> {
    let m = wide(module);
    let n: Vec<u8> = name.bytes().chain(std::iter::once(0)).collect();
    // SAFETY: both strings are NUL terminated; the module is only looked
    // up (no reference taken), and GetProcAddress tolerates a null module.
    unsafe {
        let h = GetModuleHandleW(m.as_ptr());
        if h.is_null() {
            return None;
        }
        GetProcAddress(h, n.as_ptr()).map(|f| f as usize as u64)
    }
}

fn file_sha256(path: &str) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > 512 << 20 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    Some(crate::hex::encode(&Sha256::digest(&bytes)))
}

fn verify_signature(path: &str) -> bool {
    let wpath = wide(path);
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: wpath.as_ptr(),
        hFile: std::ptr::null_mut(),
        pgKnownSubject: std::ptr::null_mut(),
    };
    // SAFETY: an all zero WINTRUST_DATA is a valid starting value (null
    // pointers and zero flags); the fields used are set below.
    let mut data: WINTRUST_DATA = unsafe { std::mem::zeroed() };
    data.cbStruct = std::mem::size_of::<WINTRUST_DATA>() as u32;
    data.dwUIChoice = WTD_UI_NONE;
    data.fdwRevocationChecks = WTD_REVOKE_NONE;
    data.dwUnionChoice = WTD_CHOICE_FILE;
    data.Anonymous = WINTRUST_DATA_0 { pFile: &mut file };
    data.dwStateAction = WTD_STATEACTION_VERIFY;
    data.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE;
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    // SAFETY: `data`, `file` and `wpath` outlive both calls; the second
    // call releases the state the first one allocated.
    unsafe {
        let r = WinVerifyTrust(
            std::ptr::null_mut(),
            &mut action,
            (&mut data as *mut WINTRUST_DATA).cast(),
        );
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(
            std::ptr::null_mut(),
            &mut action,
            (&mut data as *mut WINTRUST_DATA).cast(),
        );
        r == 0
    }
}

struct EnumState {
    me: u32,
    game: Option<(isize, RECT)>,
    above_game: bool,
    out: Vec<WindowInfo>,
}

fn intersects(a: &RECT, b: &RECT) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

unsafe extern "system" fn enum_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam is the EnumState pointer passed by `windows()` below,
    // alive for the duration of EnumWindows.
    let st = unsafe { &mut *(lparam as *mut EnumState) };
    if let Some((g, _)) = st.game {
        if hwnd as isize == g {
            st.above_game = false;
            return 1;
        }
    }
    // SAFETY: plain queries on a window handle supplied by EnumWindows;
    // buffers are sized and passed with their length.
    unsafe {
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return 1;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == st.me {
            return 1;
        }
        let mut class = [0u16; 128];
        let n = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let mut rect: RECT = std::mem::zeroed();
        let covers = match st.game {
            Some((_, g)) if st.above_game && GetWindowRect(hwnd, &mut rect) != 0 => {
                intersects(&rect, &g)
            }
            _ => false,
        };
        st.out.push(WindowInfo {
            pid,
            class: if n > 0 {
                from_wide(&class[..n as usize])
            } else {
                String::new()
            },
            covers_game: covers,
            layered: ex & WS_EX_LAYERED != 0,
            transparent: ex & WS_EX_TRANSPARENT != 0,
            topmost: ex & WS_EX_TOPMOST != 0,
        });
    }
    1
}

#[repr(C)]
#[derive(Clone, Copy)]
struct HandleEntryEx {
    object: usize,
    pid: usize,
    handle: usize,
    access: u32,
    creator_back_trace: u16,
    object_type: u16,
    attributes: u32,
    reserved: u32,
}

const SYSTEM_EXTENDED_HANDLE_INFORMATION: i32 = 64;

impl Probes for SystemProbes {
    fn modules(&mut self) -> Option<Vec<ModuleInfo>> {
        let mut out = Vec::new();
        for h in Self::module_handles() {
            let mut info = MODULEINFO {
                lpBaseOfDll: std::ptr::null_mut(),
                SizeOfImage: 0,
                EntryPoint: std::ptr::null_mut(),
            };
            let mut path = [0u16; 1024];
            // SAFETY: `h` is a module handle of our own process; buffers
            // are passed with their sizes.
            let (ok, n) = unsafe {
                (
                    K32GetModuleInformation(
                        GetCurrentProcess(),
                        h,
                        &mut info,
                        std::mem::size_of::<MODULEINFO>() as u32,
                    ),
                    K32GetModuleFileNameExW(
                        GetCurrentProcess(),
                        h,
                        path.as_mut_ptr(),
                        path.len() as u32,
                    ),
                )
            };
            if ok == 0 {
                continue;
            }
            let path = from_wide(&path[..n as usize]);
            out.push(ModuleInfo {
                base: info.lpBaseOfDll as usize as u64,
                size: info.SizeOfImage as u64,
                name: file_name(&path),
                path,
            });
        }
        (!out.is_empty()).then_some(out)
    }

    fn read(&mut self, addr: u64, len: usize) -> Option<Vec<u8>> {
        read_self(addr, len)
    }

    fn sections(&mut self, m: &ModuleInfo) -> Option<Vec<Section>> {
        pe::headers(&mut self.reader(), m.base).map(|h| h.sections)
    }

    fn exports(&mut self, m: &ModuleInfo) -> Option<Vec<Export>> {
        let mut r = self.reader();
        let h = pe::headers(&mut r, m.base)?;
        Some(pe::exports(&mut r, m.base, &h))
    }

    fn imports(&mut self, m: &ModuleInfo) -> Option<Vec<Import>> {
        let mut r = self.reader();
        let h = pe::headers(&mut r, m.base)?;
        Some(pe::imports(&mut r, m.base, &h))
    }

    fn regions(&mut self) -> Option<Vec<Region>> {
        let mut out = Vec::new();
        let mut addr: usize = 0x10000;
        let limit: usize = if cfg!(target_pointer_width = "64") {
            0x7fff_ffff_0000
        } else {
            0x7fff_0000
        };
        while addr < limit && out.len() < 200_000 {
            // SAFETY: an all zero MEMORY_BASIC_INFORMATION is valid; the
            // query only describes our own address space.
            let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            // SAFETY: the buffer size passed matches the struct.
            let n = unsafe {
                VirtualQuery(
                    addr as *const c_void,
                    &mut mbi,
                    std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
                )
            };
            if n == 0 || mbi.RegionSize == 0 {
                break;
            }
            if mbi.State == MEM_COMMIT && mbi.Protect & PAGE_GUARD == 0 {
                let p = mbi.Protect & 0xff;
                let exec = matches!(p, 0x10 | 0x20 | 0x40 | 0x80);
                let write = matches!(p, 0x04 | 0x08 | 0x40 | 0x80);
                let backing = match mbi.Type {
                    MEM_IMAGE => Backing::Image,
                    MEM_MAPPED => Backing::Mapped,
                    _ => Backing::Private,
                };
                out.push(Region {
                    base: mbi.BaseAddress as usize as u64,
                    size: mbi.RegionSize as u64,
                    backing,
                    exec,
                    write,
                });
            }
            addr = (mbi.BaseAddress as usize).saturating_add(mbi.RegionSize);
        }
        Some(out)
    }

    fn threads(&mut self) -> Option<Vec<ThreadInfo>> {
        let me = std::process::id();
        // SAFETY: snapshot handle owned by `Owned`; the entry struct is
        // initialized with its size as the API requires.
        unsafe {
            let snap = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0))?;
            let mut te: THREADENTRY32 = std::mem::zeroed();
            te.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
            let mut out = Vec::new();
            let mut ok = Thread32First(snap.0, &mut te);
            while ok != 0 {
                if te.th32OwnerProcessID == me {
                    let mut start: usize = 0;
                    if let Some(h) =
                        Owned::new(OpenThread(THREAD_QUERY_INFORMATION, 0, te.th32ThreadID))
                    {
                        NtQueryInformationThread(
                            h.0,
                            ThreadQuerySetWin32StartAddress,
                            (&mut start as *mut usize).cast(),
                            std::mem::size_of::<usize>() as u32,
                            std::ptr::null_mut(),
                        );
                    }
                    out.push(ThreadInfo {
                        tid: te.th32ThreadID,
                        start: start as u64,
                    });
                }
                ok = Thread32Next(snap.0, &mut te);
            }
            Some(out)
        }
    }

    fn loader_routines(&mut self) -> Vec<u64> {
        let mut v = Vec::new();
        for m in ["kernel32.dll", "kernelbase.dll"] {
            for f in [
                "LoadLibraryA",
                "LoadLibraryW",
                "LoadLibraryExA",
                "LoadLibraryExW",
            ] {
                v.extend(proc_address(m, f));
            }
        }
        v.extend(proc_address("ntdll.dll", "LdrLoadDll"));
        v
    }

    fn handle_entries(&mut self) -> Option<Vec<HandleEntry>> {
        let me = std::process::id();
        // SAFETY: opening our own process for limited query; owned handle.
        let own = Owned::new(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, me) })?;
        let mut size: usize = 4 << 20;
        let buf = loop {
            let mut buf = vec![0u8; size];
            let mut ret = 0u32;
            // SAFETY: the buffer is `size` bytes and its length is passed.
            let st = unsafe {
                NtQuerySystemInformation(
                    SYSTEM_EXTENDED_HANDLE_INFORMATION,
                    buf.as_mut_ptr().cast(),
                    size as u32,
                    &mut ret,
                )
            };
            if st == STATUS_INFO_LENGTH_MISMATCH && size < 256 << 20 {
                size = (ret as usize).max(size * 2).min(256 << 20) + (1 << 20);
                continue;
            }
            if st < 0 {
                return None;
            }
            break buf;
        };
        let header = 2 * std::mem::size_of::<usize>();
        let count = usize::from_ne_bytes(buf[..std::mem::size_of::<usize>()].try_into().ok()?);
        let esz = std::mem::size_of::<HandleEntryEx>();
        let count = count.min((buf.len() - header) / esz);
        let entry = |i: usize| -> HandleEntryEx {
            // SAFETY: `i < count` and count is bounded by the buffer size;
            // the struct is plain old data, read unaligned.
            unsafe {
                std::ptr::read_unaligned(buf.as_ptr().add(header + i * esz).cast::<HandleEntryEx>())
            }
        };
        let mut object = 0usize;
        for i in 0..count {
            let e = entry(i);
            if e.pid == me as usize && e.handle == own.0 as usize {
                object = e.object;
                break;
            }
        }
        // Since Windows 11 24H2 kernel addresses are hidden from callers
        // without the debug privilege: nothing can be matched then.
        if object == 0 {
            return None;
        }
        let mut out = Vec::new();
        for i in 0..count {
            let e = entry(i);
            if e.object == object && e.pid != me as usize {
                out.push(HandleEntry {
                    owner_pid: e.pid as u32,
                    access: e.access,
                });
            }
        }
        Some(out)
    }

    fn process_names(&mut self) -> Option<Vec<(u32, String)>> {
        // SAFETY: snapshot handle owned by `Owned`; entry sized as required.
        unsafe {
            let snap = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0))?;
            let mut pe: PROCESSENTRY32W = std::mem::zeroed();
            pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut out = Vec::new();
            let mut ok = Process32FirstW(snap.0, &mut pe);
            while ok != 0 {
                out.push((
                    pe.th32ProcessID,
                    from_wide(&pe.szExeFile).to_ascii_lowercase(),
                ));
                ok = Process32NextW(snap.0, &mut pe);
            }
            Some(out)
        }
    }

    fn windows(&mut self) -> Option<Vec<WindowInfo>> {
        let game = self.game_window.and_then(|g| {
            // SAFETY: GetWindowRect fails cleanly on an invalid handle.
            let mut r: RECT = unsafe { std::mem::zeroed() };
            (unsafe { GetWindowRect(g as HWND, &mut r) } != 0).then_some((g, r))
        });
        let mut st = EnumState {
            me: std::process::id(),
            game,
            above_game: true,
            out: Vec::new(),
        };
        // SAFETY: `st` outlives the synchronous EnumWindows call.
        unsafe { EnumWindows(Some(enum_window), &mut st as *mut EnumState as LPARAM) };
        Some(st.out)
    }

    fn drivers(&mut self) -> Option<Vec<String>> {
        let mut out = Vec::new();
        let mut bases: Vec<*mut c_void> = vec![std::ptr::null_mut(); 2048];
        let mut needed = 0u32;
        // SAFETY: buffer of 2048 pointers with its byte size.
        let ok = unsafe {
            K32EnumDeviceDrivers(
                bases.as_mut_ptr(),
                (bases.len() * std::mem::size_of::<usize>()) as u32,
                &mut needed,
            )
        };
        if ok != 0 {
            let n = (needed as usize / std::mem::size_of::<usize>()).min(bases.len());
            for b in &bases[..n] {
                let mut name = [0u16; 260];
                // SAFETY: name buffer passed with its length; a hidden
                // (zero) base simply fails.
                let len = unsafe {
                    K32GetDeviceDriverBaseNameW(*b, name.as_mut_ptr(), name.len() as u32)
                };
                if len > 0 {
                    out.push(from_wide(&name[..len as usize]).to_ascii_lowercase());
                }
            }
        }
        // Running driver services (names are visible without privileges).
        // SAFETY: SCM handle closed below; the enumeration buffer is sized
        // by a first call and passed with its length.
        unsafe {
            let scm = OpenSCManagerW(
                std::ptr::null(),
                std::ptr::null(),
                SC_MANAGER_ENUMERATE_SERVICE,
            );
            if !scm.is_null() {
                let mut needed = 0u32;
                let mut count = 0u32;
                let mut resume = 0u32;
                EnumServicesStatusExW(
                    scm,
                    SC_ENUM_PROCESS_INFO,
                    SERVICE_DRIVER,
                    SERVICE_ACTIVE,
                    std::ptr::null_mut(),
                    0,
                    &mut needed,
                    &mut count,
                    &mut resume,
                    std::ptr::null(),
                );
                if needed > 0 && needed < 8 << 20 {
                    let mut buf = vec![0u64; (needed as usize).div_ceil(8) + 1];
                    resume = 0;
                    let ok = EnumServicesStatusExW(
                        scm,
                        SC_ENUM_PROCESS_INFO,
                        SERVICE_DRIVER,
                        SERVICE_ACTIVE,
                        buf.as_mut_ptr().cast(),
                        (buf.len() * 8) as u32,
                        &mut needed,
                        &mut count,
                        &mut resume,
                        std::ptr::null(),
                    );
                    if ok != 0 {
                        let items = std::slice::from_raw_parts(
                            buf.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(),
                            count as usize,
                        );
                        for it in items {
                            if !it.lpServiceName.is_null() {
                                let mut len = 0;
                                while len < 256 && *it.lpServiceName.add(len) != 0 {
                                    len += 1;
                                }
                                let s = std::slice::from_raw_parts(it.lpServiceName, len);
                                out.push(String::from_utf16_lossy(s).to_ascii_lowercase());
                            }
                        }
                    }
                }
                CloseServiceHandle(scm);
            }
        }
        (!out.is_empty()).then_some(out)
    }

    fn debug_registers(&mut self) -> Option<Vec<DebugRegs>> {
        #[cfg(target_arch = "x86_64")]
        {
            use windows_sys::Win32::System::Diagnostics::Debug::{
                GetThreadContext, CONTEXT, CONTEXT_DEBUG_REGISTERS_AMD64,
            };
            let me = std::process::id();
            let mut out = Vec::new();
            // SAFETY: snapshot and thread handles are owned; CONTEXT is a
            // 16 byte aligned struct as GetThreadContext requires, zeroed
            // and with ContextFlags set to the debug registers only.
            unsafe {
                let snap = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0))?;
                let mut te: THREADENTRY32 = std::mem::zeroed();
                te.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
                let mut ok = Thread32First(snap.0, &mut te);
                while ok != 0 {
                    if te.th32OwnerProcessID == me {
                        if let Some(h) = Owned::new(OpenThread(
                            THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION,
                            0,
                            te.th32ThreadID,
                        )) {
                            let mut ctx: CONTEXT = std::mem::zeroed();
                            ctx.ContextFlags = CONTEXT_DEBUG_REGISTERS_AMD64;
                            if GetThreadContext(h.0, &mut ctx) != 0 {
                                out.push(DebugRegs {
                                    tid: te.th32ThreadID,
                                    dr: [ctx.Dr0, ctx.Dr1, ctx.Dr2, ctx.Dr3],
                                    dr7: ctx.Dr7,
                                });
                            }
                        }
                    }
                    ok = Thread32Next(snap.0, &mut te);
                }
            }
            Some(out)
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            None
        }
    }

    fn exceptions(&mut self) -> Option<ExceptionCounts> {
        Some(ExceptionCounts {
            single_step: SINGLE_STEP.load(Ordering::Relaxed),
            guard_page: GUARD_PAGE.load(Ordering::Relaxed),
            breakpoint: BREAKPOINT.load(Ordering::Relaxed),
        })
    }

    fn debugger(&mut self) -> Option<bool> {
        let mut port: usize = 0;
        // SAFETY: output buffer is one pointer sized value, size passed.
        let st = unsafe {
            NtQueryInformationProcess(
                GetCurrentProcess(),
                ProcessDebugPort,
                (&mut port as *mut usize).cast(),
                std::mem::size_of::<usize>() as u32,
                std::ptr::null_mut(),
            )
        };
        let port_set = st >= 0 && port != 0;
        Some(port_set || valkyr_sys::debugger_present().is_detected())
    }

    fn module_trust(&mut self, m: &ModuleInfo) -> Trust {
        if let Some(t) = self.trust_cache.get(&m.path) {
            return t.clone();
        }
        let lower = m.path.to_ascii_lowercase();
        let t = if lower.starts_with(&self.windows_dir) {
            // Catalog signed system files are not covered by a file
            // signature check; the system folder needs administrator
            // rights to write, and the kernel sensor reports driver loads.
            Trust::System
        } else if verify_signature(&m.path) {
            Trust::Signed
        } else {
            Trust::Unsigned {
                sha256: file_sha256(&m.path),
            }
        };
        self.trust_cache.insert(m.path.clone(), t.clone());
        t
    }

    fn vm_hint(&mut self) -> Option<bool> {
        super::vm_hint()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probes_see_our_own_process() {
        let mut p = SystemProbes::new();
        let mods = p.modules().expect("modules");
        assert!(mods.iter().any(|m| m.name == "ntdll.dll"));
        let ntdll = mods.iter().find(|m| m.name == "ntdll.dll").unwrap();
        let secs = p.sections(ntdll).expect("sections");
        assert!(secs.iter().any(|s| s.exec && s.name == ".text"));
        let ex = p.exports(ntdll).expect("exports");
        assert!(ex.iter().any(|e| e.name == "LdrLoadDll"));
        let exe = mods.iter().find(|m| m.name.ends_with(".exe")).unwrap();
        let im = p.imports(exe).expect("imports");
        assert!(!im.is_empty());
        let threads = p.threads().expect("threads");
        assert!(!threads.is_empty());
        let map = crate::model::ModuleMap::new(mods.clone());
        // The test harness threads all start inside modules.
        assert!(threads
            .iter()
            .filter(|t| t.start != 0)
            .all(|t| map.contains(t.start)));
        assert!(p.loader_routines().len() >= 5);
        assert!(p
            .regions()
            .unwrap()
            .iter()
            .any(|r| r.exec && r.backing == Backing::Image));
        assert!(p
            .process_names()
            .unwrap()
            .iter()
            .any(|(pid, _)| *pid == std::process::id()));
        assert_eq!(p.debug_registers().map(|v| v.is_empty()), Some(false));
        assert!(p.exceptions().is_some());
        let _ = p.windows();
        let _ = p.drivers();
        let _ = p.handle_entries();
        assert_eq!(p.module_trust(ntdll), Trust::System);
    }

    #[test]
    fn clean_test_process_has_no_strong_findings() {
        use crate::finding::Signal;
        use crate::scanner::{ScanPolicy, Scanner};
        let mut p = SystemProbes::new();
        let policy = ScanPolicy {
            module_trust: false,
            handle_scan: false,
            ..ScanPolicy::default()
        };
        let mut s = Scanner::new(policy, None, [4; 32]);
        let mut all = s.baseline(&mut p);
        all.extend(s.pass(&mut p, 1000, true));
        let strong: Vec<_> = all
            .iter()
            .filter(|f| {
                matches!(
                    f.signal,
                    Signal::CodeModified
                        | Signal::ReadOnlyDataModified
                        | Signal::ScannerTampered
                        | Signal::InlineHook
                        | Signal::ImportPatched
                        | Signal::ExportPatched
                        | Signal::ForeignThread
                        | Signal::LoadLibraryThread
                        | Signal::ManualMappedImage
                )
            })
            .collect();
        assert!(strong.is_empty(), "{strong:?}");
    }
}
