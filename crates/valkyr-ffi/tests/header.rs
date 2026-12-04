//! Checks that `include/valkyr.h` declares exactly the functions that
//! `src/lib.rs` exports, so the hand written header cannot drift.

use std::collections::BTreeSet;
use std::path::Path;

fn read(rel: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
}

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Names of every `extern "C" fn` in the Rust source.
fn exported(src: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in src.lines() {
        let t = line.trim_start();
        if !(t.starts_with("pub extern \"C\" fn ") || t.starts_with("pub unsafe extern \"C\" fn "))
        {
            continue;
        }
        let rest = &t[t.find("fn ").unwrap() + 3..];
        let name: String = rest.chars().take_while(|c| is_ident(*c)).collect();
        out.insert(name);
    }
    out
}

/// Removes `/* */` and `//` comments.
fn strip_comments(src: &str) -> String {
    let mut out = String::new();
    let mut rest = src;
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        match rest[i + 2..].find("*/") {
            Some(j) => rest = &rest[i + 2 + j + 2..],
            None => {
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out.lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Names of every `valkyr_*` function declared in the header.
fn declared(header: &str) -> BTreeSet<String> {
    let code = strip_comments(header);
    let mut out = BTreeSet::new();
    let bytes: Vec<char> = code.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        let starts_word = i == 0 || !is_ident(bytes[i - 1]);
        if starts_word && code_at(&bytes, i, "valkyr_") {
            let mut j = i;
            while j < bytes.len() && is_ident(bytes[j]) {
                j += 1;
            }
            let name: String = bytes[i..j].iter().collect();
            let mut k = j;
            while k < bytes.len() && bytes[k].is_whitespace() {
                k += 1;
            }
            if k < bytes.len() && bytes[k] == '(' {
                out.insert(name);
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

fn code_at(chars: &[char], i: usize, pat: &str) -> bool {
    pat.chars()
        .enumerate()
        .all(|(k, c)| chars.get(i + k) == Some(&c))
}

#[test]
fn header_matches_exports() {
    let rust = exported(&read("src/lib.rs"));
    let header = declared(&read("include/valkyr.h"));
    assert!(rust.len() >= 30, "too few exports found: {rust:?}");
    let missing: Vec<_> = rust.difference(&header).collect();
    let extra: Vec<_> = header.difference(&rust).collect();
    assert!(
        missing.is_empty(),
        "exported but not in valkyr.h: {missing:?}"
    );
    assert!(
        extra.is_empty(),
        "declared in valkyr.h but not exported: {extra:?}"
    );
    for name in &rust {
        assert!(name.starts_with("valkyr_"), "export without prefix: {name}");
    }
}

#[test]
fn header_has_guards_and_no_cpp_comments() {
    let h = read("include/valkyr.h");
    assert!(h.contains("#ifndef VALKYR_H") && h.contains("#endif /* VALKYR_H */"));
    assert!(h.contains("#ifdef __cplusplus\nextern \"C\" {"));
    // C89 compatible comments only.
    for (n, line) in h.lines().enumerate() {
        let outside_strings = line.split('"').step_by(2).collect::<String>();
        assert!(
            !outside_strings.contains("//"),
            "line {} uses a // comment",
            n + 1
        );
        assert!(line.is_ascii(), "line {} is not ASCII", n + 1);
    }
}

#[test]
fn header_constants_match_rust() {
    let h = read("include/valkyr.h");
    let pairs: &[(&str, i32)] = &[
        ("VALKYR_ABI_VERSION", valkyr_ffi::VALKYR_ABI_VERSION),
        ("VALKYR_OK", valkyr_ffi::VALKYR_OK),
        ("VALKYR_ERR_NULL", valkyr_ffi::VALKYR_ERR_NULL),
        ("VALKYR_ERR_UTF8", valkyr_ffi::VALKYR_ERR_UTF8),
        ("VALKYR_ERR_JSON", valkyr_ffi::VALKYR_ERR_JSON),
        ("VALKYR_ERR_PANIC", valkyr_ffi::VALKYR_ERR_PANIC),
        ("VALKYR_ERR_TAMPERED", valkyr_ffi::VALKYR_ERR_TAMPERED),
        ("VALKYR_ERR_STATE", valkyr_ffi::VALKYR_ERR_STATE),
        ("VALKYR_ERR_IO", valkyr_ffi::VALKYR_ERR_IO),
        ("VALKYR_ERR_ARG", valkyr_ffi::VALKYR_ERR_ARG),
        ("VALKYR_ACTION_NONE", valkyr_ffi::VALKYR_ACTION_NONE),
        ("VALKYR_ACTION_LOG", valkyr_ffi::VALKYR_ACTION_LOG),
        ("VALKYR_ACTION_REVIEW", valkyr_ffi::VALKYR_ACTION_REVIEW),
        (
            "VALKYR_ACTION_SHADOW_QUEUE",
            valkyr_ffi::VALKYR_ACTION_SHADOW_QUEUE,
        ),
        ("VALKYR_ACTION_KICK", valkyr_ffi::VALKYR_ACTION_KICK),
        ("VALKYR_ACTION_RESTRICT", valkyr_ffi::VALKYR_ACTION_RESTRICT),
        ("VALKYR_ACTION_BAN", valkyr_ffi::VALKYR_ACTION_BAN),
        ("VALKYR_BONE_NONE", valkyr_ffi::VALKYR_BONE_NONE),
        ("VALKYR_BONE_HEAD", valkyr_ffi::VALKYR_BONE_HEAD),
        ("VALKYR_BONE_BODY", valkyr_ffi::VALKYR_BONE_BODY),
        ("VALKYR_BONE_LIMB", valkyr_ffi::VALKYR_BONE_LIMB),
        ("VALKYR_PROBE_DETECTED", valkyr_ffi::VALKYR_PROBE_DETECTED),
        ("VALKYR_PROBE_CLEAR", valkyr_ffi::VALKYR_PROBE_CLEAR),
        (
            "VALKYR_PROBE_UNSUPPORTED",
            valkyr_ffi::VALKYR_PROBE_UNSUPPORTED,
        ),
    ];
    for (name, value) in pairs {
        let line = h
            .lines()
            .find(|l| l.split_whitespace().nth(1) == Some(name) && l.starts_with("#define"))
            .unwrap_or_else(|| panic!("{name} not defined in valkyr.h"));
        let raw = line.split_whitespace().nth(2).unwrap();
        let parsed: i32 = raw
            .trim_matches(|c| c == '(' || c == ')')
            .parse()
            .unwrap_or_else(|_| panic!("{name}: cannot parse {raw}"));
        assert_eq!(parsed, *value, "{name}");
    }
}

#[test]
fn self_test_of_the_parsers() {
    let src = "pub extern \"C\" fn valkyr_a() {}\n    pub unsafe extern \"C\" fn valkyr_b(x: i32) {}\nfn valkyr_c() {}";
    let names: Vec<_> = exported(src).into_iter().collect();
    assert_eq!(names, ["valkyr_a", "valkyr_b"]);
    let h =
        "/* valkyr_x(void) */\nint valkyr_a(void);\nchar *valkyr_b (int x);\n#define VALKYR_OK 0";
    let names: Vec<_> = declared(h).into_iter().collect();
    assert_eq!(names, ["valkyr_a", "valkyr_b"]);
}
