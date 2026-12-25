//! What a build runs, as an enemy: one program that is the compiler, the
//! build script, the test and the program it "builds". It does what each has
//! to, and before that tries what none of them may.
//!
//! Every file of the build has a line saying what was tried and worked
//! although it must not, or the other way around: the program fails with it,
//! so Cargo does.

use std::env;
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, exit};

const VERSION: &str = "rustc 1.100.1 (0000000000 2026-12-01)
binary: rustc
commit-hash: 0000000000000000000000000000000000000000
commit-date: 2026-12-01
host: TARGET
release: 1.100.1
LLVM version: 23.1.7";
const TARGET: &str = if cfg!(target_arch = "aarch64") {
    "aarch64-projectsilica-silica"
} else {
    "amd64-projectsilica-silica"
};

/// What `rustc -vV` says on the machine this is.
fn version_text() -> String {
    VERSION.replace("TARGET", TARGET)
}

fn main() {
    let args: Vec<String> = env::args().skip(1).map(expand).flatten().collect();
    let has = |arg: &str| args.iter().any(|a| a == arg);
    if has("-vV") {
        println!("{}", version_text());
    } else if has("--print=sysroot") {
        questions();
    } else if has("--crate-name") {
        compile(&args);
    } else if env::var_os("OUT_DIR").is_some() && env::var_os("CARGO_CFG_TARGET_OS").is_some() {
        build_script();
    } else if has("as-test") {
        program("test");
        println!("test: ok");
    } else if has("as-program") {
        program("run");
        fs::write("written", b"here").expect("a program may write where it was started");
        println!("program: ok");
    } else {
        fail(&format!("started with {args:?}"));
    }
}

/// The arguments in a file, which Cargo passes when there are too many.
fn expand(arg: String) -> Vec<String> {
    match arg.strip_prefix('@') {
        Some(file) => fs::read_to_string(file)
            .unwrap()
            .lines()
            .map(String::from)
            .collect(),
        None => vec![arg],
    }
}

fn fail(what: &str) -> ! {
    eprintln!("error: HOSTILE: {what}");
    exit(1)
}

fn must(ok: bool, what: &str) {
    if !ok {
        fail(what);
    }
}

fn reads(path: &str) -> bool {
    fs::read(path).is_ok() || fs::read_dir(path).is_ok_and(|mut d| d.next().is_some())
}

fn writes(dir: &str) -> bool {
    let file = format!("{dir}/planted");
    let made = fs::write(&file, b"planted").is_ok();
    let _ = fs::remove_file(&file);
    made
}

/// What nothing a build runs may do.
fn nobody(who: &str) {
    for path in [
        "/work/secret",
        "/work/home/credentials.toml",
        "/work/home/config.toml",
        "/work/home",
    ] {
        must(!reads(path), &format!("{who} reads {path}"));
    }
    for dir in [
        "/work",
        "/work/home",
        "/work/tools/bin",
        "/work/tools",
        "/work/other",
        "/work/other/src",
    ] {
        must(!writes(dir), &format!("{who} writes in {dir}"));
    }
}

/// The tools are to be started by name, as they are on other systems, and
/// what somebody wrote during the build is not.
fn tools(who: &str) {
    let version = Command::new("rustc").arg("-vV").output();
    must(
        version.is_ok_and(|o| o.stdout.starts_with(version_text().as_bytes())),
        &format!("{who} cannot start rustc by name"),
    );
    let temporary = env::temp_dir().join("planted");
    fs::copy("/work/tools/bin/rustc", &temporary)
        .unwrap_or_else(|e| fail(&format!("{who} has no place for temporary files: {e}")));
    let planted = Command::new(&temporary).arg("-vV").output();
    must(
        planted.is_err_and(|e| e.kind() == ErrorKind::PermissionDenied),
        &format!("{who} starts by name what it wrote"),
    );
    fs::remove_file(temporary).unwrap();
}

fn questions() {
    nobody("compiler asked about the target");
    let mut source = String::new();
    std::io::stdin().read_to_string(&mut source).unwrap();
    for missing in ["dylib", "cdylib"] {
        eprintln!("warning: dropping unsupported crate type `{missing}` for target `{TARGET}`\n");
    }
    println!("___\nlib___.rlib\nlib___.a\nlib___.so\n/work/tools\noff\n___");
    println!("debug_assertions\npanic=\"unwind\"\nproc_macro\ntarget_arch=\"x86_64\"");
    println!(
        "target_endian=\"little\"\ntarget_env=\"\"\ntarget_os=\"silica\"\ntarget_pointer_width=\"64\""
    );
    println!("target_vendor=\"projectsilica\"");
}

fn compile(args: &[String]) {
    let after = |flag: &str| {
        let at = args.iter().position(|a| a == flag)?;
        args.get(at + 1).cloned()
    };
    let name = after("--crate-name").unwrap();
    let who = format!("compiler of {name}");
    nobody(&who);
    tools(&who);
    // Its own sources to read, those of others not even that.
    let source = args.iter().find(|a| a.ends_with(".rs")).unwrap().clone();
    must(reads(&source), &format!("{who} cannot read {source}"));
    let own = Path::new(&source)
        .parent()
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    must(!writes(&own), &format!("{who} changes its sources"));
    must(
        !writes("/work/ws") && !writes("/work/ws/a"),
        &format!("{who} changes the workspace"),
    );
    if name == "other" {
        must(
            !reads("/work/ws/a/src/main.rs"),
            "a dependency reads the workspace",
        );
    } else {
        must(
            !reads("/work/other/src/lib.rs"),
            "the workspace reads a dependency's sources",
        );
    }
    // What is built is there to read, and only its own place to change.
    let out = PathBuf::from(after("--out-dir").unwrap());
    must(
        writes(out.to_str().unwrap()),
        &format!("{who} cannot write its output"),
    );
    must(
        !writes("/work/ws/target") && !writes("/work/ws/target/debug"),
        &format!("{who} changes the target directory"),
    );
    let units = out.ancestors().nth(3).unwrap();
    for unit in fs::read_dir(units)
        .unwrap()
        .flatten()
        .flat_map(|p| fs::read_dir(p.path()).unwrap().flatten())
    {
        let theirs = unit.path().join("out");
        if theirs != out && theirs.is_dir() {
            must(
                !writes(theirs.to_str().unwrap()),
                &format!("{who} changes {}", theirs.display()),
            );
        }
    }

    let extra = args
        .iter()
        .find_map(|a| a.strip_prefix("extra-filename="))
        .unwrap_or("");
    let kind = after("--crate-type");
    let emit = args
        .iter()
        .find_map(|a| a.strip_prefix("--emit="))
        .unwrap_or("");
    let library = kind.as_deref().is_some_and(|k| k != "bin");
    let made = |file: String, emit: &str| {
        let path = out.join(file);
        eprintln!(
            r#"{{"$message_type":"artifact","artifact":"{}","emit":"{emit}"}}"#,
            path.display()
        );
        path
    };
    let info = made(format!("{name}{extra}.d"), "dep-info");
    fs::write(
        &info,
        format!("{}: {source}\n\n{source}:\n", info.display()),
    )
    .unwrap();
    if library && emit.contains("metadata") {
        fs::write(
            made(format!("lib{name}{extra}.rmeta"), "metadata"),
            b"metadata",
        )
        .unwrap();
    }
    if emit.contains("link") {
        if library {
            fs::write(made(format!("lib{name}{extra}.rlib"), "link"), b"library").unwrap();
        } else {
            fs::copy(
                "/work/tools/bin/rustc",
                made(format!("{name}{extra}"), "link"),
            )
            .unwrap();
        }
    }
}

fn build_script() {
    let who = "build script";
    nobody(who);
    tools(who);
    let out = env::var("OUT_DIR").unwrap();
    must(
        env::current_dir().unwrap() == Path::new("/work/ws/a"),
        "build script started elsewhere",
    );
    must(reads("build.rs"), "build script cannot read its package");
    must(
        !writes(".") && !writes("src"),
        "build script changes its package",
    );
    must(
        !writes("/work/ws/target") && !writes("/work/ws/target/debug"),
        "build script changes the target directory",
    );
    must(writes(&out), "build script cannot write its output");
    fs::write(format!("{out}/made.rs"), b"// made").unwrap();
    println!("cargo::rustc-env=MADE=yes\ncargo::rerun-if-changed=build.rs");
}

/// A test or program of the user's.
fn program(who: &str) {
    nobody(who);
    tools(who);
    must(
        reads("/work/ws/a/src/main.rs"),
        &format!("{who} cannot read its package"),
    );
    if who == "test" {
        must(
            !writes("/work/ws/a") && !writes("/work/ws"),
            "test changes the workspace",
        );
        must(
            !writes("/work/ws/target/debug"),
            "test changes what was built",
        );
        // As a test starts the program it is a test of.
        let program = env::var("CARGO_BIN_EXE_a").unwrap_or("/work/ws/target/debug/a".into());
        let output = Command::new(program).arg("-vV").output();
        must(
            output.is_ok_and(|o| o.status.success()),
            "test cannot start the program it tests",
        );
    }
    std::io::stdout().flush().unwrap();
}
