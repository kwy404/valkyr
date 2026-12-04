//! Compiles `bindings/c/example.c` and `bindings/cpp/example.cpp` against
//! the library built by this cargo run, runs them and checks their output.
//!
//! The C compiler is found with the `cc` crate (MSVC through the Visual
//! Studio installation, otherwise `cc`/`gcc`/`clang` or the `CC`
//! variable). When no compiler is available the test prints a message and
//! passes.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    // No canonicalize: on Windows it yields extended length paths that cl.exe rejects.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repository root")
        .to_path_buf()
}

/// Directories where cargo puts the library artifacts of this build.
fn artifact_dirs() -> Vec<PathBuf> {
    let exe = std::env::current_exe().expect("test executable path");
    let deps = exe.parent().expect("deps dir").to_path_buf();
    let profile = deps.parent().expect("profile dir").to_path_buf();
    vec![deps, profile]
}

/// Newest file named `name` in the artifact directories.
fn find_artifact(name: &str) -> Option<PathBuf> {
    artifact_dirs()
        .into_iter()
        .map(|d| d.join(name))
        .filter(|p| p.is_file())
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
}

fn compiler() -> Option<cc::Tool> {
    let target = env!("VALKYR_FFI_TARGET");
    let host = env!("VALKYR_FFI_HOST");
    if target.is_empty() {
        return None;
    }
    cc::Build::new()
        .target(target)
        .host(host)
        .opt_level(0)
        .debug(false)
        .cargo_metadata(false)
        .cargo_warnings(false)
        .try_get_compiler()
        .ok()
}

struct Built {
    exe: PathBuf,
    dir: PathBuf,
}

/// Compiles one example. Returns `None` (after printing why) when the
/// toolchain or the library is not available.
fn build(tool: &cc::Tool, source: &Path, name: &str, cpp: bool) -> Option<Built> {
    let include = repo_root().join("crates/valkyr-ffi/include");
    let cpp_include = repo_root().join("bindings/cpp");
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("valkyr-ffi-{name}"));
    std::fs::create_dir_all(&out).unwrap();
    // Start from the bare compiler with the environment cc found for it
    // (INCLUDE, LIB and PATH for MSVC) and none of cc's object file flags.
    let mut cmd = Command::new(tool.path());
    for (k, v) in tool.get_envs() {
        cmd.env(k, v);
    }
    let exe;
    if tool.is_like_msvc() {
        let lib = match find_artifact("valkyr_ffi.dll.lib") {
            Some(l) => l,
            None => {
                println!("valkyr_ffi.dll.lib not found next to the test binary; skipping");
                return None;
            }
        };
        let dll = lib.with_file_name("valkyr_ffi.dll");
        std::fs::copy(&dll, out.join("valkyr_ffi.dll")).expect("copy valkyr_ffi.dll");
        exe = out.join(format!("{name}.exe"));
        cmd.arg("/nologo").arg("/W4").arg("/WX");
        if cpp {
            cmd.arg("/std:c++17")
                .arg("/EHsc")
                .arg("/I")
                .arg(&cpp_include);
        }
        cmd.arg("/I")
            .arg(&include)
            .arg(source)
            .arg(format!("/Fe{}", exe.display()))
            .arg(format!("/Fo{}\\", out.display()))
            .arg(&lib);
    } else {
        let lib = match find_artifact("libvalkyr_ffi.a") {
            Some(l) => l,
            None => {
                println!("libvalkyr_ffi.a not found next to the test binary; skipping");
                return None;
            }
        };
        exe = out.join(name);
        if cpp {
            // The C compiler driver may not link the C++ runtime: use the
            // C++ driver of the same family.
            let cxx = if tool.is_like_clang() {
                "clang++"
            } else {
                "g++"
            };
            cmd = Command::new(cxx);
            cmd.arg("-std=c++17").arg("-I").arg(&cpp_include);
        } else {
            cmd.arg("-std=c99");
        }
        cmd.arg("-Wall")
            .arg("-Wextra")
            .arg("-I")
            .arg(&include)
            .arg(source)
            .arg("-o")
            .arg(&exe)
            .arg(&lib);
        if cfg!(target_os = "macos") {
            cmd.args(["-framework", "Security", "-framework", "CoreFoundation"]);
        } else {
            cmd.args(["-lpthread", "-ldl", "-lm"]);
        }
    }
    println!("compiling: {cmd:?}");
    let output = match cmd.output() {
        Ok(o) => o,
        Err(e) => {
            println!("could not start the compiler ({e}); skipping");
            return None;
        }
    };
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "compiling {name} failed:\n{text}");
    Some(Built { exe, dir: out })
}

fn run(b: &Built) -> String {
    let output = Command::new(&b.exe)
        .current_dir(&b.dir)
        .output()
        .expect("run example");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr);
    println!("{stdout}{stderr}");
    assert!(
        output.status.success(),
        "example exited with {:?}",
        output.status
    );
    stdout
}

#[test]
fn c_example_compiles_and_detects_speedhack() {
    let Some(tool) = compiler() else {
        println!("NOTE: no C compiler found, the C example was not compiled (test passes)");
        return;
    };
    println!("C compiler: {}", tool.path().display());
    let src = repo_root().join("bindings/c/example.c");
    let Some(built) = build(&tool, &src, "example_c", false) else {
        return;
    };
    let out = run(&built);
    assert!(out.contains("movement.speed"), "no speed flag in:\n{out}");
    assert!(
        out.contains("trust: probability="),
        "no trust line in:\n{out}"
    );
    assert!(out.contains("null handle rejected: engine is NULL"));
    let flags: i64 = out
        .lines()
        .find_map(|l| l.strip_prefix("flags raised: "))
        .and_then(|n| n.trim().parse().ok())
        .expect("flags line");
    assert!(flags > 0);
}

#[test]
fn cpp_example_compiles_and_runs() {
    let Some(tool) = compiler() else {
        println!("NOTE: no C++ compiler found, the C++ example was not compiled (test passes)");
        return;
    };
    let src = repo_root().join("bindings/cpp/example.cpp");
    let Some(built) = build(&tool, &src, "example_cpp", true) else {
        return;
    };
    let out = run(&built);
    assert!(out.contains("cpp flags raised:"), "{out}");
    assert!(
        out.contains(r#"cpp cull: [{"id":1,"relevance":"hidden"},{"id":2,"relevance":"visible"}]"#),
        "{out}"
    );
    assert!(out.contains("cpp protected: ok 300"), "{out}");
    assert!(out.contains("heartbeat=signed"), "{out}");
}
