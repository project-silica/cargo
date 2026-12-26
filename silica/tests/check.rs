use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::os::silica::process::{CommandExt, DirAccess, Image};
use std::process::{Command, ExitCode, Output, Stdio};

static HOSTILE: &[u8] = include_bytes!(env!("HOSTILE_ELF"));

fn write(path: &str, text: &str) {
    fs::create_dir_all(path.rsplit_once('/').unwrap().0).unwrap();
    fs::write(path, text).unwrap();
}

fn main() -> ExitCode {
    let image = prepare();
    let mut failed = false;
    for (name, test) in [
        ("cargo.version", version as fn(&Image) -> bool),
        ("cargo.build", build),
        ("cargo.test", test),
        ("cargo.run", run),
        ("cargo.fresh", fresh),
        ("cargo.new", new),
        ("cargo.subcommand", subcommand),
    ] {
        let ok = test(&image);
        println!("TEST {name} {}", if ok { "PASS" } else { "FAIL" });
        failed |= !ok;
    }
    ExitCode::from(failed as u8)
}

fn prepare() -> Image {
    fs::create_dir_all("/work/tools/bin").unwrap();
    fs::write("/work/tools/bin/rustc", HOSTILE).unwrap();
    write("/work/secret", "secret");
    write(
        "/work/home/credentials.toml",
        "[registry]\ntoken = \"secret\"\n",
    );
    write("/work/home/config.toml", "[net]\noffline = true\n");
    write(
        "/work/other/Cargo.toml",
        "[package]\nname = \"other\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    write("/work/other/src/lib.rs", "pub fn f() {}\n");
    write(
        "/work/ws/Cargo.toml",
        "[workspace]\nmembers = [\"a\"]\nresolver = \"3\"\n",
    );
    write(
        "/work/ws/a/Cargo.toml",
        "[package]\nname = \"a\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
         [lib]\ntest = false\ndoctest = false\n\n\
         [dependencies]\nother = { path = \"../../other\" }\n",
    );
    write("/work/ws/a/build.rs", "fn main() {}\n");
    write("/work/ws/a/src/lib.rs", "pub fn g() {}\n");
    write("/work/ws/a/src/main.rs", "fn main() {}\n");
    write("/work/ws/a/tests/it.rs", "#[test]\nfn it() {}\n");
    Image::open("/sdk/bin/cargo").unwrap()
}

fn cargo(image: &Image, args: &[&str]) -> Output {
    println!("$ cargo {}", args.join(" "));
    let mut child = Command::new("/work/tools/bin/cargo")
        .image(image, 256 << 20)
        .args(args)
        .env_clear()
        .env("PATH", "/work/tools/bin")
        .env("CARGO_HOME", "/work/home")
        .env("HOME", "/work/home")
        .envs(option_env!("CARGO_CHECK_LOG").map(|log| ("CARGO_LOG", log)))
        .grant_dir("work/tools", "/work/tools", DirAccess::Run)
        .grant_dir("work/home", "/work/home", DirAccess::ReadWrite)
        .grant_dir("work/other", "/work/other", DirAccess::Read)
        .grant_dir("work/ws", "/work/ws", DirAccess::ReadWrite)
        .current_dir("/work/ws")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stderr = child.stderr.take().unwrap();
    let stderr = std::thread::spawn(move || shown(stderr));
    let stdout = shown(child.stdout.take().unwrap());
    let output = Output {
        status: child.wait().unwrap(),
        stdout,
        stderr: stderr.join().unwrap(),
    };
    println!("{}", output.status);
    output
}

fn shown(from: impl Read) -> Vec<u8> {
    let mut all = Vec::new();
    let mut from = BufReader::new(from);
    loop {
        let at = all.len();
        if from.read_until(b'\n', &mut all).unwrap() == 0 {
            return all;
        }
        print!("{}", String::from_utf8_lossy(&all[at..]));
    }
}

fn version(image: &Image) -> bool {
    let output = cargo(image, &["-V"]);
    output.status.success() && output.stdout.starts_with(b"cargo 1.100")
}

fn build(image: &Image) -> bool {
    let output = cargo(image, &["build", "-j3"]);
    let said = String::from_utf8_lossy(&output.stderr).into_owned();
    let memory = |of: &str| {
        let line = said.split_once(&format!("memory of {of}: "))?.1;
        line.split_once(" MiB")?.0.parse::<u32>().ok()
    };
    let shared = memory("other lib").unwrap_or(u32::MAX);
    output.status.success()
        && memory("a lib").is_some_and(|alone| alone / 2 > shared)
        && fs::read("/work/ws/target/debug/a").unwrap() == HOSTILE
}

fn test(image: &Image) -> bool {
    let output = cargo(image, &["test", "--", "as-test"]);
    output.status.success() && String::from_utf8_lossy(&output.stdout).contains("test: ok")
}

fn run(image: &Image) -> bool {
    let output = cargo(image, &["run", "--", "as-program"]);
    output.status.success()
        && output.stdout.starts_with(b"program: ok")
        && fs::read("/work/ws/written").unwrap() == b"here"
}

fn fresh(image: &Image) -> bool {
    let output = cargo(image, &["build", "-v"]);
    let log = String::from_utf8_lossy(&output.stderr).into_owned();
    output.status.success() && log.contains("Fresh a ") && !log.contains("Compiling")
}

fn new(image: &Image) -> bool {
    cargo(image, &["new", "--vcs", "none", "/work/ws/fresh"])
        .status
        .success()
        && fs::read_to_string("/work/ws/fresh/src/main.rs")
            .unwrap()
            .contains("Hello")
}

fn subcommand(image: &Image) -> bool {
    fs::create_dir_all("/work/home/bin").unwrap();
    fs::write("/work/home/bin/cargo-vv", HOSTILE).unwrap();
    let output = cargo(image, &["vv", "-vV"]);
    output.status.success() && output.stdout.starts_with(b"rustc 1.100.1")
}
