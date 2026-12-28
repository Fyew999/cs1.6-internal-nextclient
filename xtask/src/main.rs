use std::{
    env,
    fs,
    io,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

const LIB_NAME: &str = "simona_cs16";
const LINUX_TARGET: &str = "i686-unknown-linux-gnu";
const WINDOWS_TARGET: &str = "i686-pc-windows-msvc";

fn main() -> ExitCode {
    if let Err(err) = run() {
        eprintln!("xtask: {err}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("build") => {
            let mode = args.get(1).map(String::as_str).unwrap_or("all");
            let release = !args.iter().any(|a| a == "--debug");
            let root = workspace_root()?;
            let dist = root.join("dist");
            fs::create_dir_all(&dist).map_err(|e| format!("create dist/: {e}"))?;

            match mode {
                "all" => {
                    build_linux(&root, &dist, release)?;
                    build_windows(&root, &dist, release)?;
                }
                "linux" | "so" => build_linux(&root, &dist, release)?,
                "windows" | "dll" => build_windows(&root, &dist, release)?,
                other => return Err(format!("unknown target '{other}' (expected: all|so|dll)")),
            }
            Ok(())
        }
        _ => Err(
            "usage: cargo xtask build [all|so|dll] [--debug]".to_owned(),
        ),
    }
}

fn workspace_root() -> Result<PathBuf, String> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "cannot resolve workspace root".to_owned())
}

fn profile_dir(release: bool) -> &'static str {
    if release { "release" } else { "debug" }
}

fn run_cmd(cmd: &mut Command) -> Result<(), String> {
    let status = cmd
        .status()
        .map_err(|e| format!("failed to spawn command: {e}"))?;
    if !status.success() {
        return Err(format!("command exited with status {status}"));
    }
    Ok(())
}

fn copy_artifact(src: &Path, dst: &Path) -> io::Result<()> {
    // Write to a sibling temp file and rename atomically so overwriting `dist/lib*.so`
    // while a process has the old inode mmap'd does not trigger SIGSEGV (SEGV_ACCERR).
    let tmp = dst.with_extension("tmp");
    fs::copy(src, &tmp)?;
    fs::rename(&tmp, dst)?;
    Ok(())
}

fn build_linux(root: &Path, dist: &Path, release: bool) -> Result<(), String> {
    let mut cmd = Command::new("cargo");
    cmd.current_dir(root)
        .arg("build")
        .arg("-p")
        .arg("simona-cs16")
        .arg("--target")
        .arg(LINUX_TARGET);
    if release {
        cmd.arg("--release");
    }
    run_cmd(&mut cmd)?;

    let src = root
        .join("target")
        .join(LINUX_TARGET)
        .join(profile_dir(release))
        .join(format!("lib{LIB_NAME}.so"));
    let dst = dist.join(format!("lib{LIB_NAME}.so"));
    copy_artifact(&src, &dst).map_err(|e| format!("copy {}: {e}", dst.display()))?;
    println!("Built {}", dst.display());
    Ok(())
}

fn build_windows(root: &Path, dist: &Path, release: bool) -> Result<(), String> {
    let mut cmd = Command::new("cargo");
    cmd.current_dir(root)
        .arg("xwin")
        .arg("build")
        .arg("--xwin-arch")
        .arg("x86")
        .arg("--xwin-arch")
        .arg("x86_64")
        .arg("-p")
        .arg("simona-cs16")
        .arg("--target")
        .arg(WINDOWS_TARGET);
    if release {
        cmd.arg("--release");
    }
    run_cmd(&mut cmd)?;

    let src = root
        .join("target")
        .join(WINDOWS_TARGET)
        .join(profile_dir(release))
        .join(format!("{LIB_NAME}.dll"));
    let dst = dist.join(format!("{LIB_NAME}.dll"));
    copy_artifact(&src, &dst).map_err(|e| format!("copy {}: {e}", dst.display()))?;
    println!("Built {}", dst.display());
    Ok(())
}
