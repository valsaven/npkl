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
    let out = Command::new(npkl()).args(["--sort", "bogus"]).output().unwrap();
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

#[test]
fn directory_without_node_modules_reports_none() {
    let dir = std::env::temp_dir().join("npkl_cli_test_empty");
    std::fs::create_dir_all(&dir).unwrap();
    let out = Command::new(npkl()).arg(&dir).output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stdout).contains("No node_modules found"));
    let _ = std::fs::remove_dir_all(&dir);
}
