//! The scanner: baseline at start, then fast and deep passes on a
//! jittered schedule.
//!
//! * Fast pass (every few seconds): new modules and their trust, new
//!   threads, watched export prologues, debug registers, exception
//!   counters, debugger.
//! * Deep pass (about every 30 seconds, jittered so a cheat cannot time
//!   its patches around it): chunked hashes of code and read only data,
//!   import and export tables, unbacked executable memory and pack byte
//!   patterns in it, handle holders, known tool processes, windows and
//!   drivers, synthetic input share, platform specific checks.
//!
//! All operating system access goes through the [`Probes`] trait, so the
//! whole schedule is unit tested with a fake process.

use crate::debugreg::{self, DebugRegs, ExceptionCounts};
use crate::finding::{local_subject, Finding, Signal};
use crate::handles::{self, HandleEntry};
use crate::hooks::{PrologueWatch, PROLOGUE_LEN};
use crate::imports::TableWatch;
use crate::input::InputMonitor;
use crate::memory::{self, Region};
use crate::model::{ModuleInfo, ModuleMap, Section};
use crate::pack::Pack;
use crate::pe::{Export, Import};
use crate::threads::{self, ThreadInfo};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

/// Trust of a module file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trust {
    /// Part of the operating system (system folder).
    System,
    /// Carries a valid signature.
    Signed,
    /// No valid signature. `sha256` (hex) is the file hash when it was
    /// computed, for the studio allowlist.
    Unsigned {
        /// File hash.
        sha256: Option<String>,
    },
    /// Not checked.
    Unknown,
}

/// A top level window, without its title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowInfo {
    /// Owning process.
    pub pid: u32,
    /// Window class name (compared locally against the pack).
    pub class: String,
    /// Overlaps the game window and sits above it.
    pub covers_game: bool,
    /// `WS_EX_LAYERED`.
    pub layered: bool,
    /// `WS_EX_TRANSPARENT` (click through).
    pub transparent: bool,
    /// `WS_EX_TOPMOST`.
    pub topmost: bool,
}

/// Operating system access used by the scanner. Every method has a
/// default that reports "not available", so a platform implements what it
/// supports and tests implement what they exercise.
pub trait Probes {
    /// Modules mapped in the game process.
    fn modules(&mut self) -> Option<Vec<ModuleInfo>> {
        None
    }
    /// Reads the game's own memory. Must fail cleanly on unmapped pages.
    fn read(&mut self, _addr: u64, _len: usize) -> Option<Vec<u8>> {
        None
    }
    /// Sections of a module.
    fn sections(&mut self, _m: &ModuleInfo) -> Option<Vec<Section>> {
        None
    }
    /// Export table of a module.
    fn exports(&mut self, _m: &ModuleInfo) -> Option<Vec<Export>> {
        None
    }
    /// Import table of a module.
    fn imports(&mut self, _m: &ModuleInfo) -> Option<Vec<Import>> {
        None
    }
    /// An address inside the scanner's own code (for self integrity).
    fn self_address(&self) -> u64 {
        marker as fn() -> u64 as usize as u64
    }
    /// Committed memory regions of the game process.
    fn regions(&mut self) -> Option<Vec<Region>> {
        None
    }
    /// Threads of the game process.
    fn threads(&mut self) -> Option<Vec<ThreadInfo>> {
        None
    }
    /// Addresses of the library loading routines.
    fn loader_routines(&mut self) -> Vec<u64> {
        Vec::new()
    }
    /// System handle table entries that point at the game process.
    fn handle_entries(&mut self) -> Option<Vec<HandleEntry>> {
        None
    }
    /// Running processes as (pid, lower case file name).
    fn process_names(&mut self) -> Option<Vec<(u32, String)>> {
        None
    }
    /// Visible top level windows of other processes.
    fn windows(&mut self) -> Option<Vec<WindowInfo>> {
        None
    }
    /// Loaded driver file names and running driver service names.
    fn drivers(&mut self) -> Option<Vec<String>> {
        None
    }
    /// Debug registers of the game's threads.
    fn debug_registers(&mut self) -> Option<Vec<DebugRegs>> {
        None
    }
    /// Exception counters of the observer handler.
    fn exceptions(&mut self) -> Option<ExceptionCounts> {
        None
    }
    /// A debugger is attached.
    fn debugger(&mut self) -> Option<bool> {
        None
    }
    /// Trust of a module file.
    fn module_trust(&mut self, _m: &ModuleInfo) -> Trust {
        Trust::Unknown
    }
    /// The machine looks virtual.
    fn vm_hint(&mut self) -> Option<bool> {
        None
    }
    /// Unix milliseconds (for pack expiry).
    fn wall_ms(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
    /// Platform specific findings (Linux and macOS checks).
    fn platform(&mut self, _salt: &[u8; 32]) -> Vec<Finding> {
        Vec::new()
    }
}

#[inline(never)]
fn marker() -> u64 {
    0x5641_4c4b
}

/// Game specific scanner settings, from the operator's game policy.
#[derive(Clone, Debug)]
pub struct ScanPolicy {
    /// The game runs a JIT (lowers the unbacked memory weight).
    pub jit: bool,
    /// Minimum unexpected exceptions per pass to report; `None` disables
    /// the check (games with an exception based anti tamper layer).
    pub exception_min: Option<u64>,
    /// Base time between fast passes.
    pub fast_interval_ms: u64,
    /// Base time between deep passes.
    pub deep_interval_ms: u64,
    /// Jitter applied to the deep interval, in percent.
    pub jitter_percent: u8,
    /// Bytes of code and read only data hashed per deep pass.
    pub hash_budget: usize,
    /// Bytes of unbacked memory searched for patterns per deep pass.
    pub pattern_budget: usize,
    /// Read the system handle table.
    pub handle_scan: bool,
    /// Check module signatures.
    pub module_trust: bool,
    /// Extra modules (lower case file names) whose sections are hashed,
    /// besides the executable and the module holding the scanner.
    pub extra_modules: Vec<String>,
}

impl Default for ScanPolicy {
    fn default() -> Self {
        ScanPolicy {
            jit: false,
            exception_min: Some(3),
            fast_interval_ms: 5_000,
            deep_interval_ms: 30_000,
            jitter_percent: 40,
            hash_budget: 32 << 20,
            pattern_budget: 16 << 20,
            handle_scan: true,
            module_trust: true,
            extra_modules: Vec::new(),
        }
    }
}

/// Bytes per hashed chunk.
pub const CHUNK: usize = 256 * 1024;

struct SectionWatch {
    subject: String,
    addr: u64,
    len: u64,
    exec: bool,
    own: bool,
    chunks: Vec<[u8; 32]>,
}

/// Returns true for module paths in temporary or download folders.
pub fn suspicious_path(path: &str) -> bool {
    let p = path.to_ascii_lowercase().replace('\\', "/");
    [
        "/temp/",
        "/tmp/",
        "/downloads/",
        "/dev/shm/",
        "/var/tmp/",
        "/appdata/local/temp/",
        "/private/var/folders/",
    ]
    .iter()
    .any(|s| p.contains(s))
}

/// The scanner. Create it once per game session.
pub struct Scanner {
    policy: ScanPolicy,
    pack: Option<Pack>,
    salt: [u8; 32],
    rng: u64,
    modules: ModuleMap,
    seen_modules: HashSet<(u64, String)>,
    sections: Vec<SectionWatch>,
    prologues: PrologueWatch,
    tables: TableWatch,
    table_modules: Vec<ModuleInfo>,
    seen_threads: HashSet<u32>,
    exceptions: ExceptionCounts,
    reported: HashSet<(Signal, Option<String>)>,
    input: InputMonitor,
    passes: u64,
    started_ms: Option<u64>,
    next_fast_ms: u64,
    next_deep_ms: u64,
    baselined: bool,
}

impl Scanner {
    /// A scanner. `salt` is a random per session value used to hash local
    /// names; it never leaves the client.
    pub fn new(policy: ScanPolicy, pack: Option<Pack>, salt: [u8; 32]) -> Self {
        let rng = u64::from_le_bytes(salt[..8].try_into().unwrap_or([7; 8])) | 1;
        Scanner {
            policy,
            pack,
            salt,
            rng,
            modules: ModuleMap::default(),
            seen_modules: HashSet::new(),
            sections: Vec::new(),
            prologues: PrologueWatch::default(),
            tables: TableWatch::default(),
            table_modules: Vec::new(),
            seen_threads: HashSet::new(),
            exceptions: ExceptionCounts::default(),
            reported: HashSet::new(),
            input: InputMonitor::default(),
            passes: 0,
            started_ms: None,
            next_fast_ms: 0,
            next_deep_ms: 0,
            baselined: false,
        }
    }

    /// Replaces the signature pack (after a verified update).
    pub fn set_pack(&mut self, pack: Pack) {
        self.pack = Some(pack);
        self.reported.retain(|(s, _)| *s != Signal::PackStale);
    }

    /// The pack in use.
    pub fn pack(&self) -> Option<&Pack> {
        self.pack.as_ref()
    }

    /// Completed passes.
    pub fn passes(&self) -> u64 {
        self.passes
    }

    /// Input counters the game feeds from its own window's input.
    pub fn input(&mut self) -> &mut InputMonitor {
        &mut self.input
    }

    fn next_rand(&mut self) -> u64 {
        // xorshift64*: only used to spread checks, not for secrets.
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn jittered(&mut self, base: u64) -> u64 {
        let j = base * self.policy.jitter_percent.min(90) as u64 / 100;
        if j == 0 {
            return base;
        }
        base - j + self.next_rand() % (2 * j + 1)
    }

    fn subject(&self, kind: &str, name: &str) -> String {
        local_subject(&self.salt, kind, name)
    }

    /// Takes the baseline: hashes, prologues, tables, current threads.
    /// Call once, as early as possible after the game starts.
    pub fn baseline<P: Probes>(&mut self, p: &mut P) -> Vec<Finding> {
        let mut out = Vec::new();
        let mods = p.modules().unwrap_or_default();
        self.modules = ModuleMap::new(mods);
        let self_addr = p.self_address();
        let own = self.modules.find(self_addr).map(|m| m.name.clone());
        let exe = self
            .modules
            .iter()
            .find(|m| m.name.ends_with(".exe"))
            .map(|m| m.name.clone());
        let mut hashed: Vec<String> = own.iter().chain(exe.iter()).cloned().collect();
        hashed.extend(
            self.policy
                .extra_modules
                .iter()
                .map(|s| s.to_ascii_lowercase()),
        );
        hashed.dedup();
        let module_list: Vec<ModuleInfo> = self.modules.iter().cloned().collect();
        for m in &module_list {
            self.seen_modules.insert((m.base, m.name.clone()));
            if !hashed.contains(&m.name) {
                continue;
            }
            let is_own = own.as_deref() == Some(m.name.as_str());
            for s in p
                .sections(m)
                .unwrap_or_default()
                .into_iter()
                .filter(Section::is_immutable)
            {
                let chunks = hash_chunks(p, s.addr, s.len);
                if chunks.is_empty() {
                    continue;
                }
                self.sections.push(SectionWatch {
                    subject: format!("{}!{}", m.name, s.name),
                    addr: s.addr,
                    len: s.len,
                    exec: s.exec,
                    own: is_own,
                    chunks,
                });
            }
            if let Some(list) = p.imports(m) {
                self.tables.remember_imports(&list);
                self.table_modules.push(m.clone());
            }
        }
        // Watched exports from the pack.
        let watched: Vec<(String, String)> = self
            .pack
            .as_ref()
            .map(|pk| {
                pk.watched_exports()
                    .map(|(a, b)| (a.to_string(), b.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let mut export_cache: HashMap<String, Vec<Export>> = HashMap::new();
        for (module, func) in watched {
            let Some(m) = self.modules.by_name(&module).cloned() else {
                continue;
            };
            let list = export_cache
                .entry(module.clone())
                .or_insert_with(|| p.exports(&m).unwrap_or_default());
            let Some(e) = list.iter().find(|e| e.name == func && !e.forwarder) else {
                continue;
            };
            let addr = m.base + e.rva as u64;
            if let Some(bytes) = p.read(addr, PROLOGUE_LEN) {
                self.prologues
                    .remember(&format!("{module}!{func}"), addr, &bytes);
            }
        }
        for (module, list) in &export_cache {
            self.tables.remember_exports(list);
            if let Some(m) = self.modules.by_name(module) {
                if !self.table_modules.iter().any(|t| t.base == m.base) {
                    self.table_modules.push(m.clone());
                }
            }
        }
        for t in p.threads().unwrap_or_default() {
            self.seen_threads.insert(t.tid);
            if let Some(f) = threads::classify(&t, &self.modules, &p.loader_routines()) {
                out.push(f);
            }
        }
        self.exceptions = p.exceptions().unwrap_or_default();
        if p.vm_hint() == Some(true) {
            out.push(Finding::new(Signal::VirtualMachine));
        }
        for m in &module_list {
            out.extend(self.module_findings(p, m, false));
        }
        self.baselined = true;
        self.finish(out, None)
    }

    fn module_findings<P: Probes>(&self, p: &mut P, m: &ModuleInfo, late: bool) -> Vec<Finding> {
        let mut out = Vec::new();
        let late_v = late as u8 as f64;
        if suspicious_path(&m.path) {
            out.push(
                Finding::new(Signal::SuspiciousModulePath)
                    .subject(self.subject("module", &m.name))
                    .with("loaded_after_start", late_v, "bool"),
            );
        }
        if self.policy.module_trust {
            if let Trust::Unsigned { sha256 } = p.module_trust(m) {
                let allowed = self
                    .pack
                    .as_ref()
                    .is_some_and(|pk| pk.module_allowed(&m.name, sha256.as_deref()));
                if !allowed {
                    out.push(
                        Finding::new(Signal::UnsignedModule)
                            .subject(self.subject("module", &m.name))
                            .with("loaded_after_start", late_v, "bool"),
                    );
                }
            }
        }
        out
    }

    /// Runs whatever is due at `now_ms` (monotonic milliseconds). Returns
    /// the new findings, or `None` when nothing was due. Call it from a
    /// timer about once a second.
    pub fn poll<P: Probes>(&mut self, p: &mut P, now_ms: u64) -> Option<Vec<Finding>> {
        if !self.baselined {
            let mut f = self.baseline(p);
            self.started_ms = Some(now_ms);
            for x in &mut f {
                x.at_ms = 0;
            }
            self.next_fast_ms = now_ms + self.policy.fast_interval_ms;
            self.next_deep_ms = now_ms + self.jittered(self.policy.deep_interval_ms) / 3;
            return Some(f);
        }
        if now_ms < self.next_fast_ms {
            return None;
        }
        let deep = now_ms >= self.next_deep_ms;
        let f = self.pass(p, now_ms, deep);
        self.next_fast_ms = now_ms + self.policy.fast_interval_ms;
        if deep {
            self.next_deep_ms = now_ms + self.jittered(self.policy.deep_interval_ms);
        }
        Some(f)
    }

    fn finish(&mut self, mut found: Vec<Finding>, now_ms: Option<u64>) -> Vec<Finding> {
        let at = match (now_ms, self.started_ms) {
            (Some(n), Some(s)) => n.saturating_sub(s),
            _ => 0,
        };
        found.retain(|f| self.reported.insert(f.dedupe_key()));
        for f in &mut found {
            f.at_ms = at;
        }
        found
    }

    /// One pass. Normally driven by [`Scanner::poll`].
    pub fn pass<P: Probes>(&mut self, p: &mut P, now_ms: u64, deep: bool) -> Vec<Finding> {
        if self.started_ms.is_none() {
            self.started_ms = Some(now_ms);
        }
        let mut out = Vec::new();
        self.fast(p, &mut out);
        if deep {
            self.deep(p, &mut out);
        }
        self.passes += 1;
        self.finish(out, Some(now_ms))
    }

    fn fast<P: Probes>(&mut self, p: &mut P, out: &mut Vec<Finding>) {
        if let Some(mods) = p.modules() {
            self.modules = ModuleMap::new(mods);
            let list: Vec<ModuleInfo> = self.modules.iter().cloned().collect();
            for m in list {
                if self.seen_modules.insert((m.base, m.name.clone())) {
                    out.extend(self.module_findings(p, &m, true));
                }
            }
        }
        if let Some(list) = p.threads() {
            let loaders = p.loader_routines();
            for t in list {
                if self.seen_threads.insert(t.tid) {
                    if let Some(f) = threads::classify(&t, &self.modules, &loaders) {
                        out.push(f);
                    }
                }
            }
        }
        let keys: Vec<(String, u64)> = self
            .prologues
            .entries()
            .map(|(k, a)| (k.to_string(), a))
            .collect();
        for (key, addr) in keys {
            let Some(now) = p.read(addr, PROLOGUE_LEN) else {
                continue;
            };
            let modules = &self.modules;
            let mut read_ptr = |a: u64| {
                p.read(a, 8)
                    .and_then(|b| b.try_into().ok())
                    .map(u64::from_le_bytes)
            };
            if let Some(f) = self
                .prologues
                .check(&key, &now, modules, &mut read_ptr, &key)
            {
                out.push(f);
            }
        }
        if let Some(regs) = p.debug_registers() {
            out.extend(debugreg::breakpoint_findings(&regs));
        }
        if let Some(c) = p.exceptions() {
            if let Some(min) = self.policy.exception_min {
                let d = c.since(&self.exceptions);
                out.extend(debugreg::exception_finding(&d, min));
            }
            self.exceptions = c;
        }
        if p.debugger() == Some(true) {
            out.push(Finding::new(Signal::DebuggerAttached));
        }
    }

    fn deep<P: Probes>(&mut self, p: &mut P, out: &mut Vec<Finding>) {
        self.hash_pass(p, out);
        self.table_pass(p, out);
        self.memory_pass(p, out);
        self.external_pass(p, out);
        out.extend(self.input.take());
        let stale = match &self.pack {
            None => true,
            Some(pk) => pk.is_expired(p.wall_ms()),
        };
        if stale {
            out.push(Finding::new(Signal::PackStale));
        }
        out.extend(p.platform(&self.salt));
    }

    fn hash_pass<P: Probes>(&mut self, p: &mut P, out: &mut Vec<Finding>) {
        let mut budget = self.policy.hash_budget;
        // The scanner's own module first, then a random sample of the rest.
        let mut order: Vec<(usize, usize)> = Vec::new();
        let mut rest: Vec<(usize, usize)> = Vec::new();
        for (si, s) in self.sections.iter().enumerate() {
            for ci in 0..s.chunks.len() {
                if s.own && s.exec {
                    order.push((si, ci))
                } else {
                    rest.push((si, ci))
                }
            }
        }
        for i in (1..rest.len()).rev() {
            let j = (self.next_rand() % (i as u64 + 1)) as usize;
            rest.swap(i, j);
        }
        order.extend(rest);
        let mut changed: HashMap<usize, u32> = HashMap::new();
        for (si, ci) in order {
            if budget == 0 {
                break;
            }
            let s = &self.sections[si];
            let start = s.addr + (ci * CHUNK) as u64;
            let len = (s.len - (ci * CHUNK) as u64).min(CHUNK as u64) as usize;
            budget = budget.saturating_sub(len);
            let now = p.read(start, len).map(|b| Sha256::digest(&b).into());
            if now.is_some_and(|h: [u8; 32]| h != s.chunks[ci]) {
                *changed.entry(si).or_default() += 1;
            }
        }
        for (si, n) in changed {
            let s = &self.sections[si];
            let signal = match (s.own && s.exec, s.exec) {
                (true, _) => Signal::ScannerTampered,
                (false, true) => Signal::CodeModified,
                _ => Signal::ReadOnlyDataModified,
            };
            out.push(
                Finding::new(signal)
                    .subject(s.subject.clone())
                    .with("chunks_changed", n as f64, "count")
                    .with("chunk_size", CHUNK as f64, "bytes"),
            );
        }
    }

    fn table_pass<P: Probes>(&mut self, p: &mut P, out: &mut Vec<Finding>) {
        let mods = self.table_modules.clone();
        for m in &mods {
            if let Some(list) = p.imports(m) {
                out.extend(self.tables.check_imports(&list, &self.modules, |i| {
                    format!("{}:{}!{}", m.name, i.dll, i.function)
                }));
            }
            if let Some(list) = p.exports(m) {
                out.extend(
                    self.tables
                        .check_exports(&list, m, |e| format!("{}!{}", m.name, e.name)),
                );
            }
        }
    }

    fn memory_pass<P: Probes>(&mut self, p: &mut P, out: &mut Vec<Finding>) {
        let Some(regions) = p.regions() else { return };
        let (summary, _) =
            memory::summarize(&regions, |r| p.read(r.base, 4096.min(r.size as usize)));
        out.extend(memory::findings(&summary, self.policy.jit));
        let Some(pack) = &self.pack else { return };
        if pack.patterns().next().is_none() {
            return;
        }
        let mut budget = self.policy.pattern_budget;
        let mut hits: Vec<(String, f64)> = Vec::new();
        for r in regions.iter().filter(|r| r.is_unbacked_exec()) {
            if budget == 0 {
                break;
            }
            let len = (r.size as usize).min(budget).min(4 << 20);
            budget -= len;
            let Some(bytes) = p.read(r.base, len) else {
                continue;
            };
            for (tool, pat) in pack.patterns() {
                if !hits.iter().any(|(id, _)| *id == tool.id) && pat.find(&bytes).is_some() {
                    hits.push((
                        tool.id.clone(),
                        tool.weight.unwrap_or(Signal::PatternMatch.default_weight()),
                    ));
                }
            }
        }
        for (id, w) in hits {
            out.push(Finding::new(Signal::PatternMatch).weight(w).subject(id));
        }
    }

    fn external_pass<P: Probes>(&mut self, p: &mut P, out: &mut Vec<Finding>) {
        let names: HashMap<u32, String> =
            p.process_names().unwrap_or_default().into_iter().collect();
        if let Some(pack) = &self.pack {
            for name in names.values() {
                if let Some(t) = pack.tool_for_process(name) {
                    out.push(
                        Finding::new(Signal::KnownTool)
                            .weight(t.weight.unwrap_or(Signal::KnownTool.default_weight()))
                            .subject(t.id.clone()),
                    );
                }
            }
        }
        if self.policy.handle_scan {
            if let Some(entries) = p.handle_entries() {
                for h in handles::holders(&entries, std::process::id(), &[]) {
                    let name = names.get(&h.pid).cloned().unwrap_or_default();
                    let tool = self.pack.as_ref().and_then(|pk| pk.tool_for_process(&name));
                    let benign = self
                        .pack
                        .as_ref()
                        .is_some_and(|pk| pk.is_benign_holder(&name));
                    let f = match tool {
                        Some(t) => Finding::new(Signal::KnownTool)
                            .weight(t.weight.unwrap_or(Signal::KnownTool.default_weight()))
                            .subject(t.id.clone()),
                        None if benign => continue,
                        None => Finding::new(Signal::MemoryHandleHolder)
                            .subject(self.subject("process", &name)),
                    };
                    out.push(
                        f.with("can_write", h.can_write() as u8 as f64, "bool")
                            .with("handles", h.handles as f64, "count"),
                    );
                }
            }
        }
        if let Some(wins) = p.windows() {
            let me = std::process::id();
            for w in wins.iter().filter(|w| w.pid != me) {
                if let Some(t) = self
                    .pack
                    .as_ref()
                    .and_then(|pk| pk.tool_for_window(&w.class))
                {
                    out.push(Finding::new(Signal::KnownToolWindow).subject(t.id.clone()));
                } else if w.covers_game && w.layered && w.transparent && w.topmost {
                    out.push(
                        Finding::new(Signal::Overlay).subject(self.subject("window", &w.class)),
                    );
                }
            }
        }
        if let (Some(drivers), Some(pack)) = (p.drivers(), &self.pack) {
            for d in drivers {
                if let Some(sig) = pack.driver(&d) {
                    out.push(
                        Finding::new(Signal::KnownDriver)
                            .weight(sig.weight.unwrap_or(Signal::KnownDriver.default_weight()))
                            .subject(sig.id.clone()),
                    );
                }
            }
        }
    }
}

fn hash_chunks<P: Probes>(p: &mut P, addr: u64, len: u64) -> Vec<[u8; 32]> {
    let mut out = Vec::new();
    let mut off = 0u64;
    while off < len {
        let n = (len - off).min(CHUNK as u64) as usize;
        match p.read(addr + off, n) {
            Some(b) => out.push(Sha256::digest(&b).into()),
            None => return Vec::new(),
        }
        off += n as u64;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::Backing;
    use crate::pack::{tests as packt, Pack};

    /// A fake game process backed by a flat memory buffer.
    struct Fake {
        mem: Vec<u8>,
        modules: Vec<ModuleInfo>,
        sections: Vec<Section>,
        threads: Vec<ThreadInfo>,
        regions: Vec<Region>,
        processes: Vec<(u32, String)>,
        handles: Vec<HandleEntry>,
        windows: Vec<WindowInfo>,
        drivers: Vec<String>,
        regs: Vec<DebugRegs>,
        exc: ExceptionCounts,
        debugger: bool,
        unsigned: Vec<String>,
        exports: Vec<Export>,
        self_addr: u64,
    }

    const GAME: u64 = 0x1000;
    const NTDLL: u64 = 0x8000;

    impl Fake {
        fn new() -> Self {
            let mut mem = vec![0x90u8; 0x20000];
            // Prologue of the watched export at NTDLL + 0x100.
            mem[(NTDLL + 0x100) as usize..(NTDLL + 0x106) as usize]
                .copy_from_slice(&[0x4c, 0x8b, 0xd1, 0xb8, 0x3f, 0]);
            Fake {
                mem,
                modules: vec![
                    ModuleInfo {
                        base: GAME,
                        size: 0x4000,
                        name: "game.exe".into(),
                        path: "C:\\Games\\game.exe".into(),
                    },
                    ModuleInfo {
                        base: NTDLL,
                        size: 0x2000,
                        name: "ntdll.dll".into(),
                        path: "C:\\Windows\\System32\\ntdll.dll".into(),
                    },
                ],
                sections: vec![
                    Section {
                        name: ".text".into(),
                        addr: GAME + 0x1000,
                        len: 0x1000,
                        exec: true,
                        write: false,
                    },
                    Section {
                        name: ".rdata".into(),
                        addr: GAME + 0x2000,
                        len: 0x800,
                        exec: false,
                        write: false,
                    },
                    Section {
                        name: ".data".into(),
                        addr: GAME + 0x3000,
                        len: 0x800,
                        exec: false,
                        write: true,
                    },
                ],
                threads: vec![ThreadInfo {
                    tid: 1,
                    start: GAME + 0x1010,
                }],
                regions: vec![Region {
                    base: GAME,
                    size: 0x4000,
                    backing: Backing::Image,
                    exec: true,
                    write: false,
                }],
                processes: vec![(10, "explorer.exe".into())],
                handles: vec![],
                windows: vec![],
                drivers: vec![],
                regs: vec![DebugRegs {
                    tid: 1,
                    ..Default::default()
                }],
                exc: ExceptionCounts::default(),
                debugger: false,
                unsigned: vec![],
                exports: vec![Export {
                    name: "NtReadVirtualMemory".into(),
                    slot: NTDLL + 0x40,
                    rva: 0x100,
                    forwarder: false,
                }],
                self_addr: 0,
            }
        }
    }

    impl Probes for Fake {
        fn modules(&mut self) -> Option<Vec<ModuleInfo>> {
            Some(self.modules.clone())
        }
        fn read(&mut self, addr: u64, len: usize) -> Option<Vec<u8>> {
            self.mem
                .get(addr as usize..addr as usize + len)
                .map(|s| s.to_vec())
        }
        fn sections(&mut self, m: &ModuleInfo) -> Option<Vec<Section>> {
            (m.name == "game.exe").then(|| self.sections.clone())
        }
        fn exports(&mut self, m: &ModuleInfo) -> Option<Vec<Export>> {
            (m.name == "ntdll.dll").then(|| self.exports.clone())
        }
        fn self_address(&self) -> u64 {
            self.self_addr
        }
        fn regions(&mut self) -> Option<Vec<Region>> {
            Some(self.regions.clone())
        }
        fn threads(&mut self) -> Option<Vec<ThreadInfo>> {
            Some(self.threads.clone())
        }
        fn loader_routines(&mut self) -> Vec<u64> {
            vec![NTDLL + 0x500]
        }
        fn handle_entries(&mut self) -> Option<Vec<HandleEntry>> {
            Some(self.handles.clone())
        }
        fn process_names(&mut self) -> Option<Vec<(u32, String)>> {
            Some(self.processes.clone())
        }
        fn windows(&mut self) -> Option<Vec<WindowInfo>> {
            Some(self.windows.clone())
        }
        fn drivers(&mut self) -> Option<Vec<String>> {
            Some(self.drivers.clone())
        }
        fn debug_registers(&mut self) -> Option<Vec<DebugRegs>> {
            Some(self.regs.clone())
        }
        fn exceptions(&mut self) -> Option<ExceptionCounts> {
            Some(self.exc)
        }
        fn debugger(&mut self) -> Option<bool> {
            Some(self.debugger)
        }
        fn module_trust(&mut self, m: &ModuleInfo) -> Trust {
            if self.unsigned.contains(&m.name) {
                Trust::Unsigned { sha256: None }
            } else {
                Trust::Signed
            }
        }
        fn wall_ms(&self) -> u64 {
            500
        }
    }

    fn pack() -> Pack {
        let k = packt::key(1);
        let mut b = packt::body(1);
        b.watched_exports = vec!["ntdll.dll!NtReadVirtualMemory".into()];
        Pack::open(&Pack::seal(&b, &k), &[k.verifying_key()]).unwrap()
    }

    fn signals(f: &[Finding]) -> Vec<Signal> {
        let mut v: Vec<Signal> = f.iter().map(|x| x.signal).collect();
        v.sort();
        v
    }

    fn scanner() -> Scanner {
        Scanner::new(ScanPolicy::default(), Some(pack()), [3; 32])
    }

    #[test]
    fn clean_process_is_quiet() {
        let mut p = Fake::new();
        let mut s = scanner();
        assert!(s.baseline(&mut p).is_empty());
        assert!(s.pass(&mut p, 1000, true).is_empty());
        assert_eq!(s.passes(), 1);
    }

    #[test]
    fn detects_code_patch_and_scanner_tamper() {
        let mut p = Fake::new();
        let mut s = scanner();
        s.baseline(&mut p);
        p.mem[(GAME + 0x1100) as usize] = 0xcc;
        p.mem[(GAME + 0x2010) as usize] ^= 1;
        let f = s.pass(&mut p, 1000, true);
        assert_eq!(
            signals(&f),
            [Signal::CodeModified, Signal::ReadOnlyDataModified]
        );
        assert_eq!(
            f.iter()
                .find(|x| x.signal == Signal::CodeModified)
                .unwrap()
                .subject
                .as_deref(),
            Some("game.exe!.text")
        );
        // Reported once only.
        assert!(s.pass(&mut p, 2000, true).is_empty());
        // When the scanner lives in game.exe, a code change is self tampering.
        let mut p = Fake::new();
        p.self_addr = GAME + 0x1500;
        let mut s = scanner();
        s.baseline(&mut p);
        p.mem[(GAME + 0x1100) as usize] = 0xcc;
        assert_eq!(
            signals(&s.pass(&mut p, 1000, true)),
            [Signal::ScannerTampered]
        );
    }

    #[test]
    fn detects_hooks_threads_and_memory() {
        let mut p = Fake::new();
        let mut s = scanner();
        s.baseline(&mut p);
        // Inline hook on the watched export, into unbacked memory.
        p.mem[(NTDLL + 0x100) as usize..(NTDLL + 0x105) as usize]
            .copy_from_slice(&[0xe9, 0x00, 0x00, 0x01, 0x00]);
        // Remote thread at LoadLibrary, and a thread in shellcode.
        p.threads.push(ThreadInfo {
            tid: 2,
            start: NTDLL + 0x500,
        });
        p.threads.push(ThreadInfo {
            tid: 3,
            start: 0x1_5000,
        });
        // Manually mapped image with a pack pattern inside.
        let base = 0x1_5000usize;
        p.mem[base..base + 2].copy_from_slice(b"MZ");
        p.mem[base + 0x3c..base + 0x40].copy_from_slice(&0x80u32.to_le_bytes());
        p.mem[base + 0x80..base + 0x84].copy_from_slice(b"PE\0\0");
        p.mem[base + 0x200..base + 0x204].copy_from_slice(&[0xde, 0xad, 0x00, 0xef]);
        p.regions.push(Region {
            base: base as u64,
            size: 0x1000,
            backing: Backing::Private,
            exec: true,
            write: true,
        });
        p.regs.push(DebugRegs {
            tid: 2,
            dr: [GAME + 0x1100, 0, 0, 0],
            dr7: 1,
        });
        p.exc = ExceptionCounts {
            single_step: 10,
            guard_page: 0,
            breakpoint: 0,
        };
        let fast = s.pass(&mut p, 1000, false);
        assert_eq!(
            signals(&fast),
            [
                Signal::InlineHook,
                Signal::HardwareBreakpoint,
                Signal::UnexpectedException,
                Signal::ForeignThread,
                Signal::LoadLibraryThread
            ]
        );
        let deep = s.pass(&mut p, 2000, true);
        assert_eq!(
            signals(&deep),
            [
                Signal::ManualMappedImage,
                Signal::UnbackedExecutable,
                Signal::PatternMatch
            ]
        );
        assert_eq!(
            deep.iter()
                .find(|f| f.signal == Signal::PatternMatch)
                .unwrap()
                .subject
                .as_deref(),
            Some("tool.example")
        );
        assert!(
            deep.iter().all(|f| f.at_ms == 1000),
            "ms since the first pass"
        );
    }

    #[test]
    fn detects_external_tools_and_modules() {
        let mut p = Fake::new();
        let mut s = scanner();
        s.baseline(&mut p);
        p.processes.push((20, "exampletool.exe".into()));
        p.processes.push((30, "csrss.exe".into()));
        p.processes.push((40, "unknown.exe".into()));
        p.handles = vec![
            HandleEntry {
                owner_pid: 30,
                access: 0x1fffff,
            },
            HandleEntry {
                owner_pid: 40,
                access: handles::VM_READ,
            },
        ];
        p.windows = vec![
            WindowInfo {
                pid: 50,
                class: "ExampleToolWindow".into(),
                covers_game: false,
                layered: false,
                transparent: false,
                topmost: false,
            },
            WindowInfo {
                pid: 60,
                class: "OverlayClass".into(),
                covers_game: true,
                layered: true,
                transparent: true,
                topmost: true,
            },
        ];
        p.drivers = vec!["EXAMPLE.SYS".into()];
        p.debugger = true;
        p.modules.push(ModuleInfo {
            base: 0x1_0000,
            size: 0x1000,
            name: "inj.dll".into(),
            path: "C:\\Users\\a\\AppData\\Local\\Temp\\inj.dll".into(),
        });
        p.unsigned.push("inj.dll".into());
        let f = s.pass(&mut p, 1000, true);
        assert_eq!(
            signals(&f),
            [
                Signal::UnsignedModule,
                Signal::SuspiciousModulePath,
                Signal::MemoryHandleHolder,
                Signal::KnownTool,
                Signal::KnownToolWindow,
                Signal::KnownDriver,
                Signal::DebuggerAttached,
                Signal::Overlay,
            ]
        );
        // Local names leave only as salted hashes.
        let holder = f
            .iter()
            .find(|x| x.signal == Signal::MemoryHandleHolder)
            .unwrap();
        assert!(holder.subject.as_deref().unwrap().starts_with("h:"));
        assert!(f
            .iter()
            .all(|x| !x.subject.as_deref().unwrap_or("").contains("inj")));
    }

    #[test]
    fn missing_pack_is_reported_and_schedule_jitters() {
        let mut p = Fake::new();
        let mut s = Scanner::new(ScanPolicy::default(), None, [9; 32]);
        assert!(s.poll(&mut p, 0).is_some(), "baseline on first poll");
        assert!(s.poll(&mut p, 1000).is_none());
        let mut deep_seen = false;
        let mut t = 0;
        for _ in 0..20 {
            t += 5000;
            if let Some(f) = s.poll(&mut p, t) {
                deep_seen |= f.iter().any(|x| x.signal == Signal::PackStale);
            }
        }
        assert!(deep_seen);
        let mut a = Scanner::new(ScanPolicy::default(), None, [1; 32]);
        let v: HashSet<u64> = (0..20).map(|_| a.jittered(30_000)).collect();
        assert!(v.len() > 5);
        assert!(v.iter().all(|x| (18_000..=42_000).contains(x)));
    }

    #[test]
    fn paths() {
        assert!(suspicious_path("C:\\Users\\a\\AppData\\Local\\Temp\\x.dll"));
        assert!(suspicious_path("C:\\Users\\a\\Downloads\\x.dll"));
        assert!(suspicious_path("/tmp/x.so"));
        assert!(!suspicious_path("C:\\Games\\Mods\\x.dll"));
    }
}
