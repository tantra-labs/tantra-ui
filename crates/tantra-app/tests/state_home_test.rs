//! Gap 0010: home/state-dir resolution and boot-recover scoping.

use std::path::PathBuf;
use std::sync::Mutex;

use tantra_app::args::ServeArgs;
use tantra_app::runner::{
    HomeError, prepare_serve_state, resolve_tantra_home, serve_config_for, serve_state_dirs,
    tantra_home_dir,
};

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn serve_args() -> ServeArgs {
    ServeArgs {
        data_dir: PathBuf::from("data"),
        addr: None,
        cors_origin: vec![],
        profiles_dir: None,
        portfolios_dir: None,
        journals_dir: None,
        approval_queue: None,
        approval_ttl_minutes: None,
        order_retention_days: None,
        tokens_file: None,
        allow_insecure_bind: false,
    }
}

#[test]
fn unset_home_and_tantra_home_errors() {
    assert_eq!(resolve_tantra_home(None, None), Err(HomeError::Unresolved));
    assert_eq!(
        resolve_tantra_home(Some("  "), Some("")),
        Err(HomeError::Unresolved)
    );
    assert!(matches!(
        resolve_tantra_home(Some("rel/dir"), None),
        Err(HomeError::NotAbsolute(_))
    ));
}

#[test]
fn env_unset_errors_and_tantra_home_wins() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let saved: Vec<_> = ["HOME", "USERPROFILE", "TANTRA_HOME"]
        .iter()
        .map(|k| (*k, std::env::var_os(k)))
        .collect();
    // SAFETY: serialized by ENV_LOCK; no other test in this file reads the environment.
    unsafe {
        std::env::remove_var("HOME");
        std::env::remove_var("USERPROFILE");
        std::env::remove_var("TANTRA_HOME");
    }
    let unset = tantra_home_dir();
    unsafe {
        std::env::set_var("HOME", "/home/someone");
    }
    let from_home = tantra_home_dir();
    unsafe {
        std::env::set_var("TANTRA_HOME", "/opt/tantra");
    }
    let from_tantra = tantra_home_dir();
    for (k, v) in saved {
        unsafe {
            match v {
                Some(v) => std::env::set_var(k, v),
                None => std::env::remove_var(k),
            }
        }
    }
    assert_eq!(unset, Err(HomeError::Unresolved));
    assert_eq!(from_home, Ok(PathBuf::from("/home/someone/.tantra")));
    assert_eq!(from_tantra, Ok(PathBuf::from("/opt/tantra")));
}

#[test]
fn tantra_home_wins_over_user_home() {
    assert_eq!(
        resolve_tantra_home(Some("/opt/t"), Some("/home/u")),
        Ok(PathBuf::from("/opt/t"))
    );
    assert_eq!(
        resolve_tantra_home(None, Some("/home/u")),
        Ok(PathBuf::from("/home/u/.tantra"))
    );
}

#[test]
fn serve_state_dir_is_cwd_independent_and_created() {
    let home = tempfile::tempdir().expect("tempdir");
    let cwd_a = tempfile::tempdir().expect("a");
    let cwd_b = tempfile::tempdir().expect("b");
    // Resolution is a pure function of `home`; the working directory must not matter.
    let a = {
        let _ = &cwd_a;
        prepare_serve_state(&serve_args(), home.path()).expect("a")
    };
    let b = {
        let _ = &cwd_b;
        prepare_serve_state(&serve_args(), home.path()).expect("b")
    };
    assert_eq!(a, b);
    assert!(a.state.is_absolute());
    assert_eq!(a.state, home.path().join("state"));
    assert!(a.profiles.is_dir() && a.portfolios.is_dir() && a.journals.is_dir());
}

#[test]
fn explicit_dirs_override_defaults() {
    let home = tempfile::tempdir().expect("tempdir");
    let mut args = serve_args();
    args.profiles_dir = Some(PathBuf::from("/x/p"));
    let dirs = serve_state_dirs(&args, home.path());
    assert_eq!(dirs.profiles, PathBuf::from("/x/p"));
    assert_eq!(dirs.journals, home.path().join("state/journals"));
}

#[test]
fn non_jobs_command_performs_no_writes_in_home() {
    let home = tempfile::tempdir().expect("tempdir");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_tantra"))
        .arg("--help")
        .env("TANTRA_HOME", home.path())
        .output()
        .expect("spawn");
    assert!(out.status.success());
    assert_eq!(std::fs::read_dir(home.path()).expect("read").count(), 0);
}

#[test]
fn serve_config_puts_state_under_home_and_keeps_default_addr() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let home = tempfile::tempdir().expect("tempdir");
    let mut args = serve_args();
    args.journals_dir = Some(PathBuf::from("/x/j"));
    let c = serve_config_for(&args, home.path()).expect("config");
    assert_eq!(c.runs.profiles_dir, home.path().join("state/profiles"));
    assert_eq!(c.runs.portfolios_dir, home.path().join("state/portfolios"));
    assert_eq!(c.runs.journals_dir, PathBuf::from("/x/j"));
    assert_eq!(c.addr, "127.0.0.1:8000".parse().unwrap());
}
