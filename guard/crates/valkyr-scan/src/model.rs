//! Plain data describing the game process, filled by the probes.

/// A module (executable or library) mapped into the game process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleInfo {
    /// Load address.
    pub base: u64,
    /// Size of the mapped image in bytes (0 when unknown).
    pub size: u64,
    /// Lower case file name, for example `kernel32.dll`.
    pub name: String,
    /// Full path as reported by the loader. Stays on this computer.
    pub path: String,
}

impl ModuleInfo {
    /// Returns true when `addr` lies inside the image.
    pub fn contains(&self, addr: u64) -> bool {
        addr >= self.base && addr - self.base < self.size
    }
}

/// Sorted, non overlapping view of the loaded modules for address lookups.
#[derive(Clone, Debug, Default)]
pub struct ModuleMap {
    mods: Vec<ModuleInfo>,
}

impl ModuleMap {
    /// Builds the map. Modules with an unknown size are kept for name
    /// lookups but never match an address.
    pub fn new(mut mods: Vec<ModuleInfo>) -> Self {
        mods.sort_by_key(|m| m.base);
        ModuleMap { mods }
    }

    /// The module containing `addr`.
    pub fn find(&self, addr: u64) -> Option<&ModuleInfo> {
        let i = self.mods.partition_point(|m| m.base <= addr);
        if i == 0 {
            return None;
        }
        let m = &self.mods[i - 1];
        m.contains(addr).then_some(m)
    }

    /// Returns true when `addr` lies inside any module.
    pub fn contains(&self, addr: u64) -> bool {
        self.find(addr).is_some()
    }

    /// The module with this lower case file name.
    pub fn by_name(&self, name: &str) -> Option<&ModuleInfo> {
        self.mods.iter().find(|m| m.name == name)
    }

    /// All modules, sorted by base address.
    pub fn iter(&self) -> impl Iterator<Item = &ModuleInfo> {
        self.mods.iter()
    }

    /// Number of modules.
    pub fn len(&self) -> usize {
        self.mods.len()
    }

    /// Returns true when no module is known.
    pub fn is_empty(&self) -> bool {
        self.mods.is_empty()
    }
}

/// Lower case file name of a path with either separator.
pub fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/'])
        .next()
        .unwrap_or(path)
        .to_ascii_lowercase()
}

/// Section of a module image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    /// Section name, for example `.text`.
    pub name: String,
    /// Virtual address in the process.
    pub addr: u64,
    /// Size in memory.
    pub len: u64,
    /// The section is executable.
    pub exec: bool,
    /// The section is writable (never hashed: it changes legitimately).
    pub write: bool,
}

impl Section {
    /// Code or read only data: the parts that must not change at run time.
    pub fn is_immutable(&self) -> bool {
        !self.write && self.len > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(base: u64, size: u64, name: &str) -> ModuleInfo {
        ModuleInfo {
            base,
            size,
            name: name.into(),
            path: format!("C:\\x\\{name}"),
        }
    }

    #[test]
    fn lookup_by_address_and_name() {
        let map = ModuleMap::new(vec![
            m(0x2000, 0x1000, "b.dll"),
            m(0x1000, 0x800, "a.exe"),
            m(0x9000, 0, "c.dll"),
        ]);
        assert_eq!(map.find(0x1000).unwrap().name, "a.exe");
        assert_eq!(map.find(0x17ff).unwrap().name, "a.exe");
        assert!(map.find(0x1800).is_none());
        assert_eq!(map.find(0x2fff).unwrap().name, "b.dll");
        assert!(map.find(0x3000).is_none());
        assert!(map.find(0x500).is_none());
        assert!(map.find(0x9000).is_none());
        assert!(map.by_name("c.dll").is_some());
    }

    #[test]
    fn file_names() {
        assert_eq!(file_name("C:\\Windows\\System32\\NTDLL.dll"), "ntdll.dll");
        assert_eq!(file_name("/usr/lib/libc.so.6"), "libc.so.6");
        assert_eq!(file_name("plain"), "plain");
    }
}
