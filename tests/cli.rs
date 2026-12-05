#![cfg(unix)]
use serde_json::Value;
use std::{
    ffi::{OsStr, OsString},
    fs,
    io::Write,
    os::unix::{ffi::OsStringExt, fs::PermissionsExt, fs::symlink},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "fluidise-clint-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn git(&self) {
        let out = Command::new("git")
            .args([
                "-c",
                "init.defaultBranch=main",
                "init",
                "--quiet",
                "--template=",
            ])
            .arg(&self.0)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_COUNT", "0")
            .output()
            .unwrap();
        assert!(out.status.success());
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn command(cwd: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fluidise-clint"));
    cmd.current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd
}
fn invoke(cwd: &Path, args: &[&str], input: Option<&[u8]>) -> Output {
    let mut cmd = command(cwd);
    cmd.args(args);
    if let Some(bytes) = input {
        let mut child = cmd.stdin(Stdio::piped()).spawn().unwrap();
        if let Some(mut stdin) = child.stdin.take() {
            match stdin.write_all(bytes) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
                Err(e) => panic!("failed to write to child stdin: {e}"),
            }
        }
        child.wait_with_output().unwrap()
    } else {
        cmd.output().unwrap()
    }
}
fn json(out: &Output, code: i32) -> Value {
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    assert!(out.stderr.is_empty(), "{:?}", out.stderr);
    assert!(out.stdout.ends_with(b"\n"));
    serde_json::from_slice(&out.stdout).unwrap()
}
#[test]
fn default_json_and_codes() {
    let t = Temp::new();
    for (message, status, code) in [
        ("feat: a", "valid", 0),
        ("wrong", "invalid", 1),
        ("Merge branch 'topic'", "ignored", 0),
    ] {
        let out = invoke(&t.0, &["--stdin", "--defaults"], Some(message.as_bytes()));
        let v = json(&out, code);
        assert_eq!(v["status"], status);
        assert_eq!(v["schema_version"], 2);
    }
    let out = invoke(&t.0, &["--stdin", "--defaults"], Some(&[0xff]));
    assert_eq!(
        json(&out, 2)["diagnostics"][0]["code"],
        "input.encoding.invalid"
    );
}
#[test]
fn arguments_never_read_or_wait_and_errors_always_json() {
    let t = Temp::new();
    let cases: Vec<Vec<&str>> = vec![
        vec![],
        vec!["--human"],
        vec!["--stdin"],
        vec!["--stdin", "--human"],
        vec!["--file", "missing"],
        vec!["--stdin", "--defaults", "--defaults"],
        vec!["--stdin", "--defaults=true"],
        vec!["--stdin", "--defaults="],
        vec!["--stdin", "--defaults", "value"],
        vec!["--stdin", "--config", "missing", "--defaults", "--human"],
        vec!["--stdin", "--defaults", "--config", "missing"],
        vec!["--human", "--unknown"],
        vec!["--unknown", "--human"],
        vec!["--stdin", "--stdin"],
        vec!["--stdin", "--file", "missing"],
        vec!["--file", "--human"],
        vec!["--config", "--stdin"],
        vec!["--file="],
        vec!["--config="],
        vec!["--stdin=true"],
        vec!["--stdin", "--human=true"],
        vec!["--strip-comments"],
        vec!["--stdin", "--strip-comments"],
        vec!["--stdin", "--defaults", "--strip-comments=true"],
        vec!["--stdin", "--defaults", "--strip-comments="],
        vec![
            "--stdin",
            "--defaults",
            "--strip-comments",
            "--strip-comments",
        ],
        vec!["--help", "--strip-comments"],
        vec!["--version", "--strip-comments"],
        vec!["--stdin", "--json"],
        vec!["--help", "--version"],
        vec!["--help", "--human"],
        vec!["--help", "--file", "missing"],
        vec!["--stdin", "--"],
        vec!["-h"],
        vec!["--stdin", "positional"],
        vec!["--file", "a", "--file", "b"],
    ];
    for args in cases {
        let mut child = command(&t.0)
            .args(&args)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        // Keep stdin OPEN: a rejected invocation must not attempt to read it.
        let start = std::time::Instant::now();
        loop {
            if child.try_wait().unwrap().is_some() {
                break;
            }
            if start.elapsed() > std::time::Duration::from_secs(5) {
                child.kill().unwrap();
                panic!("argument error blocked on stdin: {args:?}");
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let out = child.wait_with_output().unwrap();
        let v = json(&out, 2);
        assert_eq!(v["status"], "error", "{args:?}");
        assert_eq!(v["diagnostics"][0]["source"], "arguments");
    }
}
#[test]
fn help_version_and_human_mode() {
    let t = Temp::new();
    for flag in ["--help", "--version"] {
        let out = invoke(&t.0, &[flag], None);
        assert!(out.status.success());
        assert_eq!(out.stderr, b"");
        assert!(out.stdout.starts_with(b"fluidise-clint"));
    }
    let out = invoke(&t.0, &["--stdin", "--defaults", "--human"], Some(b"bad"));
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, b"invalid\n");
    assert!(out.stderr.starts_with(b"error commit.header.invalid"));
    assert!(!out.stderr.contains(&0x1b));
    let out = invoke(&t.0, &["--human", "--file", "missing", "--defaults"], None);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(out.stdout, b"error\n");
    assert!(out.stderr.starts_with(b"error input.read_failed"));
    assert!(!String::from_utf8_lossy(&out.stderr).contains("missing"));
}
#[test]
fn warnings_keep_exit_zero_and_are_labelled() {
    let t = Temp::new();
    fs::write(
        t.0.join("policy.toml"),
        "[commit]\nversion=1\nmax-title-length=8\n[commit.severity]\n\"commit.title.too_long\"=\"warning\"\n",
    )
    .unwrap();
    let args = ["--stdin", "--config", "policy.toml"];
    let v = json(&invoke(&t.0, &args, Some(b"feat: too long")), 0);
    assert_eq!(v["status"], "valid");
    assert_eq!(v["diagnostics"][0]["code"], "commit.title.too_long");
    assert_eq!(v["diagnostics"][0]["severity"], "warning");
    let v = json(&invoke(&t.0, &args, Some(b"bad title")), 1);
    assert_eq!(v["status"], "invalid");
    assert_eq!(v["diagnostics"][0]["severity"], "error");
    assert_eq!(v["diagnostics"][1]["severity"], "warning");
    let mut human = args.to_vec();
    human.push("--human");
    let out = invoke(&t.0, &human, Some(b"feat: too long"));
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(out.stdout, b"valid\n");
    assert!(
        out.stderr
            .starts_with(b"warning commit.title.too_long [0..14): ")
    );
}
#[test]
fn paths_equal_dash_symlink_and_non_utf8() {
    let t = Temp::new();
    for name in ["-", "--human", "message"] {
        fs::write(t.0.join(name), "fix: a").unwrap();
    }
    symlink("message", t.0.join("link")).unwrap();
    for args in [
        vec!["--file", "-", "--defaults"],
        vec!["--file=--human", "--defaults"],
        vec!["--file", "./--human", "--defaults"],
        vec!["--file", "link", "--defaults"],
    ] {
        json(&invoke(&t.0, &args, None), 0);
    }
    let name = OsString::from_vec(b"msg-\xff".to_vec());
    if let Err(error) = fs::write(t.0.join(&name), "fix: a") {
        if cfg!(target_os = "macos") && error.raw_os_error() == Some(92) {
            // This filesystem refuses non-UTF-8 filenames; argument parsing must
            // still preserve the bytes and report a filesystem, not CLI, error.
            let out = command(&t.0)
                .arg("--defaults")
                .arg("--file")
                .arg(&name)
                .output()
                .unwrap();
            assert_eq!(json(&out, 2)["diagnostics"][0]["code"], "input.read_failed");
            eprintln!(
                "Filesystem rejected non-UTF-8 names; end-to-end filesystem proof requires Linux."
            );
            return;
        }
        panic!("cannot prepare native filename: {error}");
    }
    let out = command(&t.0)
        .arg("--defaults")
        .arg("--file")
        .arg(&name)
        .output()
        .unwrap();
    json(&out, 0);
    let mut joined = OsString::from("--file=");
    joined.push(&name);
    json(
        &command(&t.0)
            .arg("--defaults")
            .arg(joined)
            .output()
            .unwrap(),
        0,
    );
    let config = OsString::from_vec(b"config-\xfe".to_vec());
    fs::write(t.0.join(&config), "[commit]\nversion=1").unwrap();
    json(
        &command(&t.0)
            .args([
                OsStr::new("--file"),
                OsStr::new("message"),
                OsStr::new("--config"),
                &config,
            ])
            .output()
            .unwrap(),
        0,
    );
}
#[test]
fn regular_files_only_and_no_fifo_open_hang() {
    let t = Temp::new();
    fs::create_dir(t.0.join("dir")).unwrap();
    let fifo = t.0.join("pipe");
    assert!(
        Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    let _socket = std::os::unix::net::UnixListener::bind(t.0.join("socket")).unwrap();
    for path in ["dir", "pipe", "socket", "/dev/null"] {
        let mut child = command(&t.0)
            .args(["--file", path, "--defaults"])
            .spawn()
            .unwrap();
        let start = std::time::Instant::now();
        loop {
            if child.try_wait().unwrap().is_some() {
                break;
            }
            if start.elapsed() > std::time::Duration::from_secs(5) {
                child.kill().unwrap();
                panic!("special file blocks: {path}");
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(
            json(&child.wait_with_output().unwrap(), 2)["diagnostics"][0]["code"],
            "input.read_failed"
        );
    }
    fs::write(t.0.join("message"), "fix: a").unwrap();
    json(
        &invoke(&t.0, &["--file", "message", "--config", "pipe"], None),
        2,
    );
}
#[test]
fn explicit_configuration_relative_paths_no_mutation_and_foreign_sections() {
    let t = Temp::new();
    t.git();
    fs::create_dir(t.0.join("sub")).unwrap();
    fs::create_dir(t.0.join("sub/deep")).unwrap();
    let config = "[commit]\nversion=1\nallowed-types=['deps']\n[hooks]\nversion='future'\n";
    fs::write(t.0.join("fluidise.toml"), config).unwrap();
    let message = "deps: a";
    fs::write(t.0.join("sub/deep/msg"), message).unwrap();
    let out = invoke(
        &t.0.join("sub/deep"),
        &["--file", "msg", "--config", "../../fluidise.toml"],
        None,
    );
    let v = json(&out, 0);
    assert_eq!(
        v["configuration"]["used_sections"],
        serde_json::json!(["commit"])
    );
    assert_eq!(
        v["configuration"]["unrecognized_sections"],
        serde_json::json!(["hooks"])
    );
    fs::write(t.0.join("sub/deep/local.toml"), "[commit]\nversion=1").unwrap();
    json(
        &invoke(
            &t.0.join("sub/deep"),
            &["--file", "msg", "--config=local.toml"],
            None,
        ),
        1,
    );
    json(
        &invoke(
            &t.0.join("sub/deep"),
            &["--file", "msg", "--config", "absent"],
            None,
        ),
        2,
    );
    assert_eq!(
        fs::read_to_string(t.0.join("fluidise.toml")).unwrap(),
        config
    );
    assert_eq!(
        fs::read_to_string(t.0.join("sub/deep/msg")).unwrap(),
        message
    );
    assert!(!t.0.join(".git/index").exists());
}
#[test]
fn defaults_do_not_search_parent_configuration() {
    let t = Temp::new();
    fs::write(t.0.join("fluidise.toml"), "not toml").unwrap();
    fs::create_dir(t.0.join("sub")).unwrap();
    let v = json(
        &invoke(
            &t.0.join("sub"),
            &["--stdin", "--defaults"],
            Some(b"fix: a"),
        ),
        0,
    );
    assert_eq!(v["configuration"]["source"], "defaults");
}
#[test]
fn invalid_config_prevents_ignore_and_message_reads() {
    let t = Temp::new();
    fs::write(
        t.0.join("bad.toml"),
        "[commit]\nversion=1\nallowed-types=[]",
    )
    .unwrap();
    let out = invoke(
        &t.0,
        &["--stdin", "--config", "bad.toml"],
        Some(b"Merge branch 'topic'"),
    );
    let v = json(&out, 2);
    assert!(v.get("reason").is_none());
    assert_eq!(v["diagnostics"][0]["source"], "configuration");
}
#[test]
fn input_and_config_read_caps() {
    let t = Temp::new();
    let mut b = b"fix: ".to_vec();
    b.resize(fluidise_clint::INPUT_LIMIT, b'a');
    json(&invoke(&t.0, &["--stdin", "--defaults"], Some(&b)), 0);
    b.push(b'a');
    assert_eq!(
        json(&invoke(&t.0, &["--stdin", "--defaults"], Some(&b)), 2)["diagnostics"][0]["code"],
        "input.limit_exceeded"
    );
    fs::write(
        t.0.join("big.toml"),
        " ".repeat(fluidise_clint::INPUT_LIMIT + 1),
    )
    .unwrap();
    let out = invoke(&t.0, &["--stdin", "--config", "big.toml"], None);
    assert_eq!(
        json(&out, 2)["diagnostics"][0]["code"],
        "config.limit_exceeded"
    );
}
#[test]
fn metadata_expansion_uses_small_json_fallback() {
    let t = Temp::new();
    let key = "x".repeat(300_000);
    fs::write(t.0.join("large.toml"), format!("['{key}']\nx=1")).unwrap();
    let v = json(
        &invoke(
            &t.0,
            &["--stdin", "--config", "large.toml"],
            Some(b"fix: a"),
        ),
        2,
    );
    assert_eq!(v["diagnostics"][0]["code"], "tool.output.limit_exceeded");
    assert!(v.get("configuration").is_none());
}
#[test]
fn broken_stdout_is_failure_without_fallback_rewrite() {
    let t = Temp::new();
    // /dev/full provides a deterministic write failure on Linux, if available.
    if Path::new("/dev/full").exists() {
        let out = command(&t.0)
            .arg("--version")
            .stdout(
                fs::OpenOptions::new()
                    .write(true)
                    .open("/dev/full")
                    .unwrap(),
            )
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert_eq!(out.stderr, b"");
    } else {
        let mut child = command(&t.0).arg("--version").spawn().unwrap();
        drop(child.stdout.take());
        let out = child.wait_with_output().unwrap();
        assert!(!out.status.success());
        assert_eq!(out.stderr, b"");
    }
}
#[test]
fn repository_paths_preserve_native_bytes_and_newlines() {
    let t = Temp::new();
    let name = OsString::from("root-é\nend\n");
    let path = t.0.join(name);
    fs::create_dir(&path).unwrap();
    let repo = Temp(path.clone());
    repo.git();
    std::mem::forget(repo);
    fs::write(
        path.join("fluidise.toml"),
        "[commit]\nversion=1\nallowed-types=['deps']",
    )
    .unwrap();
    let v = json(
        &invoke(
            &path,
            &["--stdin", "--config", "fluidise.toml"],
            Some(b"deps: a"),
        ),
        0,
    );
    assert_eq!(v["configuration"]["source"], "file");
}

#[test]
fn native_termination_does_not_claim_a_final_json() {
    use std::os::unix::process::ExitStatusExt;
    let t = Temp::new();
    let child = command(&t.0)
        .args(["--stdin", "--defaults"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    assert!(
        Command::new("kill")
            .args(["-TERM", &child.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.signal(), Some(15));
    assert_eq!(output.stdout, b"");
}

#[test]
fn policy_choice_is_required_exclusive_and_never_invokes_git() {
    let t = Temp::new();
    fs::write(t.0.join("fluidise.toml"), "not valid toml").unwrap();
    fs::write(t.0.join(".git"), "broken git metadata").unwrap();
    fs::write(
        t.0.join("selected.toml"),
        "[commit]\nversion=1\nallowed-types=['deps']",
    )
    .unwrap();
    let defaults = command(&t.0)
        .args(["--stdin", "--defaults"])
        .env("PATH", "")
        .env("GIT_DIR", "hostile")
        .output()
        .unwrap();
    assert_eq!(json(&defaults, 1)["configuration"]["source"], "defaults");
    let mut explicit = command(&t.0);
    explicit
        .args(["--file", "message", "--config", "selected.toml"])
        .env("PATH", "")
        .env("GIT_DIR", "hostile");
    fs::write(t.0.join("message"), "deps: a").unwrap();
    assert_eq!(
        json(&explicit.output().unwrap(), 0)["configuration"]["source"],
        "file"
    );
    for (args, code) in [
        (vec!["--stdin"], "cli.configuration.required"),
        (
            vec!["--stdin", "--defaults", "--config", "missing"],
            "cli.configuration.conflict",
        ),
        (
            vec!["--stdin", "--config", "missing", "--defaults"],
            "cli.configuration.conflict",
        ),
    ] {
        let out = command(&t.0).args(args).output().unwrap();
        assert_eq!(json(&out, 2)["diagnostics"][0]["code"], code);
    }
}

fn generated_hook(cwd: &Path, message: &OsStr) -> Command {
    // Exercise the actual generated body without executing the installer.
    let (_, body) = include_str!("../scripts/install-hooks.sh")
        .split_once("<< 'EOF'\n")
        .unwrap();
    let (body, _) = body.split_once("\nEOF\n").unwrap();
    let mut command = Command::new("bash");
    command
        .args([
            OsStr::new("-c"),
            OsStr::new(body),
            OsStr::new("commit-msg"),
            message,
        ])
        .current_dir(cwd)
        .stdin(Stdio::null());
    for (key, _) in std::env::vars_os() {
        if key.as_encoded_bytes().starts_with(b"GIT_") {
            command.env_remove(key);
        }
    }
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null");
    command
}

fn hook_linter(root: &Path, profile: &str) {
    let directory = root.join("target").join(profile);
    fs::create_dir_all(&directory).unwrap();
    symlink(
        env!("CARGO_BIN_EXE_fluidise-clint"),
        directory.join("fluidise-clint"),
    )
    .unwrap();
}

fn hook_script(path: &Path, source: &str) {
    fs::write(path, source).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn generated_hook_preserves_defaults_and_ignores_root_configuration() {
    let t = Temp::new();
    t.git();
    hook_linter(&t.0, "release");
    let message = OsStr::new("./message 'é\n.txt");
    let config = t.0.join("fluidise.toml");
    for configuration in [
        None,
        Some("[commit]\nversion=1\nallowed-types=['deps']\n"),
        Some("[commit\n"),
    ] {
        if let Some(text) = configuration {
            fs::write(&config, text).unwrap();
        }
        for text in ["feat: fixture\n", "deps: fixture\n", "not conventional\n"] {
            fs::write(t.0.join(message), text).unwrap();
            let direct = command(&t.0)
                .args([
                    OsStr::new("--file"),
                    message,
                    OsStr::new("--defaults"),
                    OsStr::new("--strip-comments"),
                    OsStr::new("--human"),
                ])
                .output()
                .unwrap();
            let out = generated_hook(&t.0, message).output().unwrap();
            assert_eq!(out.status.code(), Some(i32::from(!direct.status.success())));
            assert_eq!(out.stdout, direct.stdout);
            let mut stderr = direct.stderr;
            if !direct.status.success() {
                stderr.extend_from_slice("\n❌ Commit rejected by fluidise-clint.\nPlease update your commit message to adhere to Conventional Commits.\n".as_bytes());
            }
            assert_eq!(out.stderr, stderr);
            assert_eq!(fs::read_to_string(t.0.join(message)).unwrap(), text);
            if let Some(text) = configuration {
                assert_eq!(fs::read_to_string(&config).unwrap(), text);
            }
        }
    }
    fs::remove_file(&config).unwrap();
    let missing = generated_hook(&t.0, OsStr::new("absent")).output().unwrap();
    assert_eq!(missing.status.code(), Some(1));
    assert!(
        String::from_utf8(missing.stderr)
            .unwrap()
            .contains("input.read_failed")
    );
    assert!(!t.0.join(".git/index").exists());
    assert!(!t.0.join(".git/hooks/commit-msg").exists());
}

#[test]
fn generated_hook_preserves_trailing_newline_root() {
    let t = Temp::new();
    let root = Temp(t.0.join("root 'é\nend\n"));
    fs::create_dir(&root.0).unwrap();
    root.git();
    hook_linter(&root.0, "release");
    fs::write(root.0.join("message"), "feat: fixture\n").unwrap();
    fs::write(
        root.0.join("fluidise.toml"),
        "[commit]\nversion=1\nallowed-types=['deps']\n",
    )
    .unwrap();
    let out = generated_hook(&root.0, OsStr::new("message"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(out.stdout, b"valid\n");
    assert_eq!(out.stderr, b"");
    assert!(!root.0.join(".git/hooks/commit-msg").exists());
}

#[test]
fn generated_hook_selects_binary_without_git_and_preserves_build_fallback() {
    let t = Temp::new();
    t.git();
    let release = t.0.join("target/release");
    let debug = t.0.join("target/debug");
    let bin = t.0.join("bin");
    for path in [&release, &debug, &bin] {
        fs::create_dir_all(path).unwrap();
    }
    hook_script(
        &bin.join("git"),
        "#!/bin/sh\necho unexpected-git >&2\nexit 99\n",
    );
    hook_script(
        &release.join("fluidise-clint"),
        "#!/bin/sh\nprintf 'release\\n'\n",
    );
    hook_script(
        &debug.join("fluidise-clint"),
        "#!/bin/sh\nprintf 'debug\\n'\n",
    );
    // Make debug explicitly older than release first, then newer to verify stale-release handling.
    let old_time = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
    let new_time = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(2_000_000);
    fs::File::options()
        .write(true)
        .open(release.join("fluidise-clint"))
        .unwrap()
        .set_modified(new_time)
        .unwrap();
    fs::File::options()
        .write(true)
        .open(debug.join("fluidise-clint"))
        .unwrap()
        .set_modified(old_time)
        .unwrap();
    hook_script(
        &bin.join("cargo"),
        "#!/bin/sh\nprintf '%s\\n' \"$PWD\" \"$@\" > \"$HOOK_TEST_LOG\"\ncp \"$HOOK_TEST_LINTER\" target/debug/fluidise-clint\n",
    );
    let built = t.0.join("built-linter");
    hook_script(&built, "#!/bin/sh\nprintf 'built\\n'\n");
    let log = t.0.join("cargo.log");
    let path = std::env::join_paths(
        std::iter::once(bin).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let invoke = || {
        generated_hook(&t.0, OsStr::new("message"))
            .env("PATH", &path)
            .env("HOOK_TEST_LOG", &log)
            .env("HOOK_TEST_LINTER", &built)
            .output()
            .unwrap()
    };
    // Newer release beats older debug.
    let out = invoke();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(out.stdout, b"release\n");
    assert_eq!(out.stderr, b"");
    assert!(!log.exists());
    // Newer debug beats a stale release binary.
    fs::File::options()
        .write(true)
        .open(release.join("fluidise-clint"))
        .unwrap()
        .set_modified(old_time)
        .unwrap();
    fs::File::options()
        .write(true)
        .open(debug.join("fluidise-clint"))
        .unwrap()
        .set_modified(new_time)
        .unwrap();
    let out = invoke();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(out.stdout, b"debug\n");
    assert_eq!(out.stderr, b"");
    assert!(!log.exists());
    // Incompatible newer debug (exit 2, e.g. missing --strip-comments) falls back to working release.
    hook_script(&debug.join("fluidise-clint"), "#!/bin/sh\nexit 2\n");
    fs::File::options()
        .write(true)
        .open(debug.join("fluidise-clint"))
        .unwrap()
        .set_modified(new_time)
        .unwrap();
    let out = invoke();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(out.stdout, b"release\n");
    assert_eq!(out.stderr, b"");
    assert!(!log.exists());
    // Incompatible newer release (exit 2) falls back to working debug.
    hook_script(&release.join("fluidise-clint"), "#!/bin/sh\nexit 2\n");
    hook_script(
        &debug.join("fluidise-clint"),
        "#!/bin/sh\nprintf 'debug\\n'\n",
    );
    fs::File::options()
        .write(true)
        .open(release.join("fluidise-clint"))
        .unwrap()
        .set_modified(new_time)
        .unwrap();
    fs::File::options()
        .write(true)
        .open(debug.join("fluidise-clint"))
        .unwrap()
        .set_modified(old_time)
        .unwrap();
    let out = invoke();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(out.stdout, b"debug\n");
    assert_eq!(out.stderr, b"");
    assert!(!log.exists());
    fs::remove_file(release.join("fluidise-clint")).unwrap();
    let out = invoke();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(out.stdout, b"debug\n");
    assert_eq!(out.stderr, b"");
    assert!(!log.exists());
    fs::remove_file(debug.join("fluidise-clint")).unwrap();
    let out = invoke();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(out.stdout, b"built\n");
    assert_eq!(out.stderr, b"");
    assert_eq!(
        fs::read_to_string(&log).unwrap(),
        format!(
            "{}\nbuild\n--quiet\n--bin\nfluidise-clint\n",
            fs::canonicalize(&t.0).unwrap().display()
        )
    );
    fs::remove_file(debug.join("fluidise-clint")).unwrap();
    hook_script(&t.0.join("bin/cargo"), "#!/bin/sh\nexit 91\n");
    let out = invoke();
    assert_eq!(out.status.code(), Some(91));
    assert_eq!(out.stdout, b"");
    assert_eq!(out.stderr, b"");
    assert!(!t.0.join(".git/hooks/commit-msg").exists());
}

#[test]
fn strip_comments_cli_flag_config_or_and_raw_limits() {
    let t = Temp::new();
    let verbose = b"# leading comment\n\nfeat: add search\n\n# Please enter the commit message.\n# ------------------------ >8 ------------------------\ndiff --git a/a b/a\n+hello\n";
    let v = json(
        &invoke(
            &t.0,
            &["--stdin", "--defaults", "--strip-comments"],
            Some(verbose),
        ),
        0,
    );
    assert_eq!(v["status"], "valid");
    assert_eq!(v["diagnostics"], serde_json::json!([]));

    // Logical OR between CLI --strip-comments and [commit] strip-comments.
    fs::write(
        t.0.join("strip-false.toml"),
        "[commit]\nversion=1\nstrip-comments=false\n",
    )
    .unwrap();
    fs::write(
        t.0.join("strip-true.toml"),
        "[commit]\nversion=1\nstrip-comments=true\n",
    )
    .unwrap();
    assert_eq!(
        json(
            &invoke(
                &t.0,
                &["--stdin", "--config", "strip-false.toml"],
                Some(verbose)
            ),
            1,
        )["status"],
        "invalid"
    );
    assert_eq!(
        json(
            &invoke(
                &t.0,
                &[
                    "--stdin",
                    "--config",
                    "strip-false.toml",
                    "--strip-comments"
                ],
                Some(verbose),
            ),
            0,
        )["status"],
        "valid"
    );
    assert_eq!(
        json(
            &invoke(
                &t.0,
                &["--stdin", "--config", "strip-true.toml"],
                Some(verbose)
            ),
            0,
        )["status"],
        "valid"
    );
    assert_eq!(
        json(
            &invoke(
                &t.0,
                &["--stdin", "--config", "strip-true.toml", "--strip-comments"],
                Some(verbose),
            ),
            0,
        )["status"],
        "valid"
    );

    // Invalid message after leading comment preserves exact original byte span in JSON & --human.
    let invalid_msg =
        "# comment\n\nbad header\n# ------------------------ >8 ------------------------\ndiff\n";
    fs::write(t.0.join("COMMIT_EDITMSG"), invalid_msg).unwrap();
    let v = json(
        &invoke(
            &t.0,
            &["--file", "COMMIT_EDITMSG", "--defaults", "--strip-comments"],
            None,
        ),
        1,
    );
    assert_eq!(v["diagnostics"][0]["code"], "commit.header.invalid");
    assert_eq!(
        v["diagnostics"][0]["span"],
        serde_json::json!({"start": 11, "end": 21})
    );
    assert_eq!(
        fs::read_to_string(t.0.join("COMMIT_EDITMSG")).unwrap(),
        invalid_msg
    );
    let human = invoke(
        &t.0,
        &[
            "--file",
            "COMMIT_EDITMSG",
            "--defaults",
            "--strip-comments",
            "--human",
        ],
        None,
    );
    assert_eq!(human.status.code(), Some(1));
    assert_eq!(human.stdout, b"invalid\n");
    assert!(
        human
            .stderr
            .starts_with(b"error commit.header.invalid [11..21): ")
    );

    // Raw UTF-8 and 1 MiB checks run before stripping, even after a scissors line.
    let bad_utf8 = b"feat: ok\n# ------------------------ >8 ------------------------\n\xff";
    assert_eq!(
        json(
            &invoke(
                &t.0,
                &["--stdin", "--defaults", "--strip-comments"],
                Some(bad_utf8)
            ),
            2,
        )["diagnostics"][0]["code"],
        "input.encoding.invalid"
    );
    let mut oversize =
        b"feat: ok\n# ------------------------ >8 ------------------------\n".to_vec();
    oversize.resize(fluidise_clint::INPUT_LIMIT + 1, b'x');
    assert_eq!(
        json(
            &invoke(
                &t.0,
                &["--stdin", "--defaults", "--strip-comments"],
                Some(&oversize)
            ),
            2,
        )["diagnostics"][0]["code"],
        "input.limit_exceeded"
    );
}

#[test]
fn install_hooks_script_handles_verbose_git_commit_messages() {
    let t = Temp::new();
    t.git();
    fs::create_dir(t.0.join(".git/hooks")).unwrap();
    hook_linter(&t.0, "release");
    let installer = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/install-hooks.sh");
    let install = Command::new("bash")
        .arg(&installer)
        .current_dir(&t.0)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    assert!(install.status.success(), "{install:?}");

    let hook = t.0.join(".git/hooks/commit-msg");
    assert!(hook.exists());

    let valid_msg = t.0.join("COMMIT_EDITMSG_VALID");
    fs::write(
        &valid_msg,
        "feat(cli): support verbose commits\n\n# Please enter the commit message for your changes.\n# ------------------------ >8 ------------------------\ndiff --git a/src/main.rs b/src/main.rs\n+fn main() {}\n",
    )
    .unwrap();
    let ok = Command::new(&hook)
        .arg(&valid_msg)
        .current_dir(&t.0)
        .output()
        .unwrap();
    assert_eq!(ok.status.code(), Some(0), "{ok:?}");
    assert_eq!(ok.stdout, b"valid\n");
    assert_eq!(ok.stderr, b"");

    let invalid_msg = t.0.join("COMMIT_EDITMSG_INVALID");
    fs::write(
        &invalid_msg,
        "# leading comment\n\nnot conventional\n# ------------------------ >8 ------------------------\ndiff --git a/a b/a\n",
    )
    .unwrap();
    let fail = Command::new(&hook)
        .arg(&invalid_msg)
        .current_dir(&t.0)
        .output()
        .unwrap();
    assert_eq!(fail.status.code(), Some(1), "{fail:?}");
    assert_eq!(fail.stdout, b"invalid\n");
    assert!(
        fail.stderr
            .starts_with(b"error commit.header.invalid [19..35): ")
    );
}

#[test]
fn install_hooks_script_works_in_linked_git_worktree() {
    let t = Temp::new();
    let main_repo = t.0.join("main");
    let linked_wt = t.0.join("linked-wt");
    fs::create_dir(&main_repo).unwrap();

    let git_cmd = |cwd: &Path| {
        let mut cmd = Command::new("git");
        cmd.current_dir(cwd);
        for (key, _) in std::env::vars_os() {
            if key.as_encoded_bytes().starts_with(b"GIT_") {
                cmd.env_remove(key);
            }
        }
        cmd.env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_COUNT", "0");
        cmd
    };

    let init = git_cmd(&main_repo)
        .args([
            "-c",
            "init.defaultBranch=main",
            "init",
            "--quiet",
            "--template=",
        ])
        .output()
        .unwrap();
    assert!(init.status.success(), "{init:?}");
    fs::create_dir(main_repo.join(".git/hooks")).unwrap();

    let init_commit = git_cmd(&main_repo)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--allow-empty",
            "-m",
            "chore: initial commit",
        ])
        .output()
        .unwrap();
    assert!(init_commit.status.success(), "{init_commit:?}");

    let wt_add = git_cmd(&main_repo)
        .args(["worktree", "add", "--quiet", "-b", "wt"])
        .arg(&linked_wt)
        .output()
        .unwrap();
    assert!(wt_add.status.success(), "{wt_add:?}");
    assert!(linked_wt.join(".git").is_file());

    hook_linter(&linked_wt, "release");
    let installer = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/install-hooks.sh");
    let mut install_cmd = Command::new("bash");
    install_cmd.arg(&installer).current_dir(&linked_wt);
    for (key, _) in std::env::vars_os() {
        if key.as_encoded_bytes().starts_with(b"GIT_") {
            install_cmd.env_remove(key);
        }
    }
    let install = install_cmd
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_COUNT", "0")
        .output()
        .unwrap();
    assert!(install.status.success(), "{install:?}");

    let hook = main_repo.join(".git/hooks/commit-msg");
    assert!(hook.is_file());

    let valid_commit = git_cmd(&linked_wt)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--allow-empty",
            "-m",
            "feat(hooks): verify worktree commit-msg hook",
        ])
        .output()
        .unwrap();
    assert!(valid_commit.status.success(), "{valid_commit:?}");

    let invalid_commit = git_cmd(&linked_wt)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--allow-empty",
            "-m",
            "not conventional",
        ])
        .output()
        .unwrap();
    assert_eq!(invalid_commit.status.code(), Some(1), "{invalid_commit:?}");
    assert!(
        String::from_utf8_lossy(&invalid_commit.stderr).contains("error commit.header.invalid")
    );

    // An external core.hooksPath must never be overwritten by the local installer.
    let shared_hooks = t.0.join("shared-hooks");
    fs::create_dir(&shared_hooks).unwrap();
    let shared_hook = shared_hooks.join("commit-msg");
    let sentinel = "#!/usr/bin/env bash\n# external shared hook\n";
    fs::write(&shared_hook, sentinel).unwrap();

    let mut install_with_hooks_path = Command::new("bash");
    install_with_hooks_path
        .arg(&installer)
        .current_dir(&linked_wt);
    for (key, _) in std::env::vars_os() {
        if key.as_encoded_bytes().starts_with(b"GIT_") {
            install_with_hooks_path.env_remove(key);
        }
    }
    let install_ext = install_with_hooks_path
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "core.hooksPath")
        .env("GIT_CONFIG_VALUE_0", &shared_hooks)
        .output()
        .unwrap();
    assert_eq!(install_ext.status.code(), Some(1), "{install_ext:?}");
    assert!(
        String::from_utf8_lossy(&install_ext.stderr).contains("core.hooksPath"),
        "{install_ext:?}"
    );
    assert_eq!(fs::read_to_string(&shared_hook).unwrap(), sentinel);
    assert!(hook.is_file());
}

#[test]
fn ignore_prefixes_cli_json_human_and_config_errors() {
    let t = Temp::new();
    fs::write(
        t.0.join("prefixes.toml"),
        "[commit]\nversion=1\nignore-prefixes=['Bump ', 'Release ']\n",
    )
    .unwrap();

    // JSON mode: ignored with reason "prefix" and exit 0.
    let v = json(
        &invoke(
            &t.0,
            &["--stdin", "--config", "prefixes.toml"],
            Some(b"Bump serde from 1.0 to 1.1\n"),
        ),
        0,
    );
    assert_eq!(v["status"], "ignored");
    assert_eq!(v["reason"], "prefix");
    assert_eq!(v["diagnostics"], serde_json::json!([]));
    assert_eq!(v["diagnostics_complete"], true);
    assert_eq!(v["schema_version"], 2);

    // Human mode: "ignored\n" on stdout, empty stderr, exit 0.
    let human = invoke(
        &t.0,
        &["--stdin", "--config", "prefixes.toml", "--human"],
        Some(b"Release v2.0.0\n"),
    );
    assert_eq!(human.status.code(), Some(0));
    assert_eq!(human.stdout, b"ignored\n");
    assert_eq!(human.stderr, b"");

    // Config limit/validation failure exits 2 with config.value.invalid.
    let over_limit = format!(
        "[commit]\nversion=1\nignore-prefixes=[{}]\n",
        (0..65)
            .map(|i| format!("'p{i}'"))
            .collect::<Vec<_>>()
            .join(",")
    );
    fs::write(t.0.join("too-many.toml"), over_limit).unwrap();
    let err = json(
        &invoke(
            &t.0,
            &["--stdin", "--config", "too-many.toml"],
            Some(b"p0: test\n"),
        ),
        2,
    );
    assert_eq!(err["status"], "error");
    assert_eq!(err["diagnostics"][0]["code"], "config.value.invalid");
    assert_eq!(err["diagnostics"][0]["source"], "configuration");
    assert_eq!(
        err["diagnostics"][0]["field"],
        serde_json::json!(["commit", "ignore-prefixes"])
    );
}

#[test]
fn textual_policy_rules_cli_json_human_and_config_errors() {
    let t = Temp::new();
    // Style rules default to warning -> exit 0 in JSON and --human.
    fs::write(
        t.0.join("style.toml"),
        "[commit]\nversion=1\nsubject-case='lowercase'\nforbid-trailing-period=true\nmin-title-length=20\nmax-body-line-length=10\nmin-body-length=20\n",
    )
    .unwrap();
    let style_msg = b"feat: Bad.\n\nlong body line here\n";
    let v = json(
        &invoke(
            &t.0,
            &["--stdin", "--config", "style.toml"],
            Some(style_msg),
        ),
        0,
    );
    assert_eq!(v["status"], "valid");
    assert_eq!(v["schema_version"], 2);
    let diags = v["diagnostics"].as_array().unwrap();
    assert_eq!(diags.len(), 5);
    assert!(diags.iter().all(|d| d["severity"] == "warning"));

    let human = invoke(
        &t.0,
        &["--stdin", "--config", "style.toml", "--human"],
        Some(style_msg),
    );
    assert_eq!(human.status.code(), Some(0));
    assert_eq!(human.stdout, b"valid\n");
    let stderr = String::from_utf8(human.stderr).unwrap();
    assert!(stderr.contains("warning commit.description.case"));
    assert!(stderr.contains("warning commit.description.trailing_period"));
    assert!(stderr.contains("warning commit.title.too_short"));
    assert!(stderr.contains("warning commit.body.line_too_long"));
    assert!(stderr.contains("warning commit.body.too_short"));

    // Governance rules default to error -> exit 1 in JSON and --human.
    fs::write(
        t.0.join("gov.toml"),
        "[commit]\nversion=1\nrequire-signed-off-by=true\nrequire-ticket-prefixes=['JIRA-']\nforbidden-title-words=['WIP']\nrequire-scope=true\n",
    )
    .unwrap();
    let gov_msg = b"feat: WIP feature\n";
    let v = json(
        &invoke(&t.0, &["--stdin", "--config", "gov.toml"], Some(gov_msg)),
        1,
    );
    assert_eq!(v["status"], "invalid");
    let diags = v["diagnostics"].as_array().unwrap();
    assert_eq!(diags.len(), 4);
    assert!(diags.iter().all(|d| d["severity"] == "error"));

    let human = invoke(
        &t.0,
        &["--stdin", "--config", "gov.toml", "--human"],
        Some(gov_msg),
    );
    assert_eq!(human.status.code(), Some(1));
    assert_eq!(human.stdout, b"invalid\n");
    let stderr = String::from_utf8(human.stderr).unwrap();
    assert!(stderr.contains("error commit.scope.missing"));
    assert!(stderr.contains("error commit.title.forbidden_word"));
    assert!(stderr.contains("error commit.footer.signed_off_by_missing"));
    assert!(stderr.contains("error commit.ticket.missing"));

    // Config validation errors exit 2 with config.value.invalid.
    for (file, contents) in [
        (
            "min-gt-max.toml",
            "[commit]\nversion=1\nmin-title-length=30\nmax-title-length=20\n".to_string(),
        ),
        (
            "bad-case.toml",
            "[commit]\nversion=1\nsubject-case='TitleCase'\n".to_string(),
        ),
        (
            "too-many-words.toml",
            format!(
                "[commit]\nversion=1\nforbidden-title-words=[{}]\n",
                (0..65)
                    .map(|i| format!("'w{i}'"))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
        ),
    ] {
        fs::write(t.0.join(file), contents).unwrap();
        let err = json(
            &invoke(&t.0, &["--stdin", "--config", file], Some(b"feat: ok\n")),
            2,
        );
        assert_eq!(err["status"], "error", "{file}");
        assert_eq!(
            err["diagnostics"][0]["code"], "config.value.invalid",
            "{file}"
        );
    }
}
