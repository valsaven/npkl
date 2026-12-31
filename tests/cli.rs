use std::process::Command;

fn npkl() -> &'static str {
    env!("CARGO_BIN_EXE_npkl")
}

#[cfg(windows)]
#[test]
fn non_utf8_arg_does_not_panic() {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    // A lone high surrogate is not valid UTF-8. std::env::args() would panic;
    // the CLI must tolerate it and treat the argument as a path.
    let arg = OsString::from_wide(&[0x2D, 0xD800]);
    let out = Command::new(npkl()).arg(arg).output().unwrap();
    assert_ne!(
        out.status.code(),
        Some(101),
        "npkl panicked on a non-UTF-8 argument"
    );
}

#[test]
fn invalid_sort_value_exits_with_code_2() {
    let out = Command::new(npkl()).arg("--sort=bogus").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--sort expects"));
}

#[test]
fn sort_error_shows_the_offending_value() {
    let out = Command::new(npkl())
        .args(["--sort", "bogus"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("got 'bogus'"), "stderr: {stderr}");
}

#[test]
fn double_dash_allows_paths_starting_with_dash() {
    // Without `--` a "-..." argument is rejected as an unknown flag.
    let dir = "-npkl-dash-dir";
    std::fs::create_dir_all(dir).unwrap();
    let out = Command::new(npkl()).args(["--", dir]).output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stdout).contains("No node_modules found"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn two_positional_args_exit_with_code_2() {
    let out = Command::new(npkl()).args(["a", "b"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("Usage:"));
}

#[cfg(windows)]
#[test]
fn junction_node_modules_is_detected() {
    let root = std::env::temp_dir().join("npkl_cli_junction");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let target = root.join("target");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(target.join("f.txt"), b"x").unwrap();
    let junction = root.join("node_modules");
    let out = std::process::Command::new("cmd")
        .args([
            "/C",
            "mklink",
            "/J",
            junction.to_str().unwrap(),
            target.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "mklink failed");

    // Non-interactive run: detection is proven by the "Total elements" line,
    // which only appears when at least one node_modules was found.
    let out = Command::new(npkl()).arg(&root).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("Total elements:"),
        "junction node_modules not detected; stdout: {stdout}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn non_terminal_run_explains_itself() {
    let dir = std::env::temp_dir().join("npkl_cli_nontty");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("node_modules")).unwrap();

    // Command::output pipes the streams, so npkl sees a non-terminal.
    let out = Command::new(npkl()).arg(&dir).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("interactive terminal"), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn directory_without_node_modules_reports_none() {
    let dir = std::env::temp_dir().join("npkl_cli_test_empty");
    std::fs::create_dir_all(&dir).unwrap();
    let out = Command::new(npkl()).arg(&dir).output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stdout).contains("No node_modules found"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn help_and_version_flags_exit_zero() {
    let out = Command::new(npkl()).arg("--help").output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("--sort"), "stdout: {stdout}");
    assert!(stdout.contains("--yes"), "stdout: {stdout}");

    let out = Command::new(npkl()).arg("--version").output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains(env!("CARGO_PKG_VERSION")),
        "stdout: {stdout}"
    );
}

#[test]
fn yes_flag_deletes_everything_without_a_terminal() {
    let root = std::env::temp_dir().join("npkl_cli_yes");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("a").join("node_modules")).unwrap();
    let nested = root.join("b").join("node_modules").join("pkg");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(nested.join("f.txt"), b"x").unwrap();

    // Piped streams: no terminal, so this only passes if --yes skips the TUI.
    let out = Command::new(npkl())
        .args(["--yes", root.to_str().unwrap()])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "stderr: {stderr}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Deleted 2 of 2"), "stdout: {stdout}");
    assert!(!root.join("a").join("node_modules").exists());
    assert!(!root.join("b").join("node_modules").exists());
    let _ = std::fs::remove_dir_all(&root);
}
