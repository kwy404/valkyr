//! Import and export address table patch detection.
//!
//! The loader fills a module's import address table once, before the game
//! code runs, and nothing legitimate rewrites it afterwards (delay load
//! slots live in a separate table this check does not read). Export
//! tables are never rewritten at all. So the rules are simple:
//!
//! * an import slot that points outside every loaded image, or that
//!   changed since the baseline, is a patch;
//! * an export entry (that is not a forwarder string) whose RVA lands
//!   outside its own image, or that changed since the baseline, is a patch.

use crate::finding::{Finding, Signal};
use crate::model::{ModuleInfo, ModuleMap};
use crate::pe::{Export, Import};
use std::collections::HashMap;

/// Baseline of import slots and export entries, keyed by slot address.
#[derive(Clone, Debug, Default)]
pub struct TableWatch {
    imports: HashMap<u64, u64>,
    exports: HashMap<u64, u32>,
}

impl TableWatch {
    /// Records the current import slots of one module.
    pub fn remember_imports(&mut self, list: &[Import]) {
        for i in list {
            self.imports.insert(i.slot, i.value);
        }
    }

    /// Records the current export entries of one module.
    pub fn remember_exports(&mut self, list: &[Export]) {
        for e in list {
            self.exports.insert(e.slot, e.rva);
        }
    }

    /// Number of slots watched.
    pub fn len(&self) -> usize {
        self.imports.len() + self.exports.len()
    }

    /// Returns true when nothing is watched.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Checks import slots. `subject` maps an import to its reported name.
    pub fn check_imports<S: Fn(&Import) -> String>(
        &self,
        list: &[Import],
        modules: &ModuleMap,
        subject: S,
    ) -> Vec<Finding> {
        let mut out = Vec::new();
        for i in list {
            let outside = !modules.contains(i.value);
            let changed = self.imports.get(&i.slot).is_some_and(|v| *v != i.value);
            if outside || changed {
                out.push(
                    Finding::new(Signal::ImportPatched)
                        .subject(subject(i))
                        .with("outside_images", outside as u8 as f64, "bool")
                        .with("changed_since_start", changed as u8 as f64, "bool"),
                );
            }
        }
        out
    }

    /// Checks the export entries of `module`.
    pub fn check_exports<S: Fn(&Export) -> String>(
        &self,
        list: &[Export],
        module: &ModuleInfo,
        subject: S,
    ) -> Vec<Finding> {
        let mut out = Vec::new();
        for e in list {
            if e.forwarder {
                continue;
            }
            let outside = e.rva as u64 >= module.size;
            let changed = self.exports.get(&e.slot).is_some_and(|v| *v != e.rva);
            if outside || changed {
                out.push(
                    Finding::new(Signal::ExportPatched)
                        .subject(subject(e))
                        .with("outside_image", outside as u8 as f64, "bool")
                        .with("changed_since_start", changed as u8 as f64, "bool"),
                );
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map() -> ModuleMap {
        ModuleMap::new(vec![ModuleInfo {
            base: 0x1000,
            size: 0x1000,
            name: "k.dll".into(),
            path: String::new(),
        }])
    }

    fn imp(slot: u64, value: u64) -> Import {
        Import {
            dll: "k.dll".into(),
            function: "F".into(),
            slot,
            value,
        }
    }

    #[test]
    fn imports() {
        let mut w = TableWatch::default();
        w.remember_imports(&[imp(1, 0x1100), imp(2, 0x1200)]);
        assert!(w
            .check_imports(&[imp(1, 0x1100), imp(2, 0x1200)], &map(), |i| i
                .function
                .clone())
            .is_empty());
        // Redirected inside an image: reported because it changed.
        let f = w.check_imports(&[imp(1, 0x1300), imp(2, 0x1200)], &map(), |_| "s".into());
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].evidence[1].value, 1.0);
        // Pointing outside every image: reported even without baseline.
        let f = TableWatch::default().check_imports(&[imp(3, 0x9_0000)], &map(), |_| "s".into());
        assert_eq!(f[0].signal, Signal::ImportPatched);
        assert_eq!(f[0].evidence[0].value, 1.0);
    }

    #[test]
    fn exports() {
        let m = map().by_name("k.dll").unwrap().clone();
        let ex = |slot, rva, forwarder| Export {
            name: "E".into(),
            slot,
            rva,
            forwarder,
        };
        let mut w = TableWatch::default();
        w.remember_exports(&[ex(10, 0x100, false), ex(11, 0x900, true)]);
        assert!(w
            .check_exports(&[ex(10, 0x100, false), ex(11, 0x900, true)], &m, |_| "s"
                .into())
            .is_empty());
        let f = w.check_exports(&[ex(10, 0x5000, false)], &m, |_| "s".into());
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].signal, Signal::ExportPatched);
        assert_eq!(f[0].evidence[0].value, 1.0);
        // Forwarders are strings, not code, and are skipped.
        assert!(w
            .check_exports(&[ex(11, 0x5000, true)], &m, |_| "s".into())
            .is_empty());
    }
}
