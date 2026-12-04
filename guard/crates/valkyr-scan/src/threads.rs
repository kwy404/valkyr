//! Thread start address checks.
//!
//! Every thread of a healthy process starts inside a loaded image (the
//! executable, a DLL, or the system thread pool in `ntdll`). Two patterns
//! betray injection:
//!
//! * a start address outside every image: code was written somewhere and
//!   a thread pointed at it (`CreateRemoteThread` on shellcode, or a
//!   manually mapped DLL);
//! * a start address equal to a library loading routine such as
//!   `LoadLibraryW`: the classic remote thread DLL injection, where the
//!   thread's argument is the path of the DLL to load.

use crate::finding::{Finding, Signal};
use crate::model::ModuleMap;

/// One thread of the game process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThreadInfo {
    /// Thread id.
    pub tid: u32,
    /// Start address (the Win32 start address on Windows).
    pub start: u64,
}

/// Classifies one thread. `loaders` holds the addresses of the library
/// loading routines (`LoadLibraryA/W`, `LoadLibraryExA/W`, `LdrLoadDll`).
pub fn classify(t: &ThreadInfo, modules: &ModuleMap, loaders: &[u64]) -> Option<Finding> {
    if t.start == 0 {
        return None;
    }
    if loaders.contains(&t.start) {
        return Some(Finding::new(Signal::LoadLibraryThread).with("thread_id", t.tid as f64, "id"));
    }
    if !modules.contains(t.start) {
        return Some(Finding::new(Signal::ForeignThread).with("thread_id", t.tid as f64, "id"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ModuleInfo;

    #[test]
    fn classifies_threads() {
        let map = ModuleMap::new(vec![ModuleInfo {
            base: 0x1000,
            size: 0x1000,
            name: "game.exe".into(),
            path: String::new(),
        }]);
        let loaders = [0x1800];
        assert!(classify(
            &ThreadInfo {
                tid: 1,
                start: 0x1100
            },
            &map,
            &loaders
        )
        .is_none());
        assert!(classify(&ThreadInfo { tid: 1, start: 0 }, &map, &loaders).is_none());
        let f = classify(
            &ThreadInfo {
                tid: 2,
                start: 0x1800,
            },
            &map,
            &loaders,
        )
        .unwrap();
        assert_eq!(f.signal, Signal::LoadLibraryThread);
        let f = classify(
            &ThreadInfo {
                tid: 3,
                start: 0x9000,
            },
            &map,
            &loaders,
        )
        .unwrap();
        assert_eq!(f.signal, Signal::ForeignThread);
        assert_eq!(f.evidence[0].value, 3.0);
    }
}
