use super::*;
use std::{env, fs::OpenOptions};

#[test]
fn deny_restricted_session_before_installation() {
    for rid in [0, 0x1000, 0x1fff] {
        assert!(matches!(check_integrity(rid), Err(Problem::Restricted)));
    }
    for rid in [0x2000, 0x2100, 0x3000] {
        assert!(check_integrity(rid).is_ok());
    }
    assert!(integrity().is_ok());
}

// Run from a throwaway low-integrity directory on a Windows CI host.
// No installer resources are embedded in the Rust test binary.
#[test]
#[ignore = "requires a low-integrity executable on Windows"]
fn restricted_launch_stops_before_resources_or_staging() {
    assert!(integrity().unwrap() < 0x2000);
    for (silent, update) in [(false, false), (true, false), (false, true)] {
        assert_eq!(install(silent, update).unwrap_err().code(), 0x2000_0005);
    }
}

#[test]
fn standard_windows_folder_and_quota_are_resolvable() {
    let path = local_data().unwrap();
    assert!(path.is_absolute());
    assert!(available(&path).is_ok());
}

#[test]
fn insufficient_space_stops_before_writing() {
    assert!(matches!(
        require_space(129 * MIB - 1, 25 * MIB, 100 * MIB),
        Err(Problem::Space(129))
    ));
    assert!(require_space(129 * MIB, 25 * MIB, 100 * MIB).is_ok());
}

#[test]
fn corrupt_payload_is_rejected() {
    // Published SHA-256 test vector for "abc".
    let digest = [
        0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22,
        0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00,
        0x15, 0xad,
    ];
    verify(b"abc", &digest).unwrap();
    assert!(verify(b"abd", &digest).is_err());
    assert!(verify(b"abc", &digest[..31]).is_err());
    assert!(matches!(resource(101), Err(Problem::Package)));
}

#[test]
fn workspaces_do_not_collide_or_change_the_parent() {
    let root = Workspace::create(&env::temp_dir()).unwrap();
    let parent = root.path.join("安装 테스트 日本語");
    fs::create_dir(&parent).unwrap();
    let original = (env::var_os("TEMP"), env::var_os("TMP"));
    {
        let a = Workspace::create(&parent).unwrap();
        let b = Workspace::create(&parent).unwrap();
        assert_ne!(a.path, b.path);
        let cmd = a.command(true);
        assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["/S"]);
        assert_eq!(a.command(false).get_args().len(), 0);
        for k in ["TMP", "TEMP"] {
            assert!(
                cmd.get_envs()
                    .any(|(name, v)| name == k && v == Some(a.path.as_os_str()))
            );
        }
    }
    assert_eq!((env::var_os("TEMP"), env::var_os("TMP")), original);
    fs::remove_dir(parent).unwrap();
}

#[test]
fn never_replace_existing_or_unrelated_files() {
    let mut work = Workspace::create(&env::temp_dir()).unwrap();
    let folder = work.path.clone();
    let canary = folder.join(INSTALLER);
    fs::write(&canary, b"untouched").unwrap();
    assert!(work.stage(b"other").is_err());
    drop(work);
    assert_eq!(fs::read(&canary).unwrap(), b"untouched");
    fs::remove_file(canary).unwrap();
    fs::remove_dir(folder).unwrap();
}

#[test]
fn error_path_removes_only_our_staging_file() {
    let mut work = Workspace::create(&env::temp_dir()).unwrap();
    let path = work.path.clone();
    let canary = path.join("unrelated");
    fs::write(&canary, b"keep").unwrap();
    assert!(Workspace::create(&canary).is_err());
    let lock = work.stage(&vec![b'x'; 130_000]).unwrap();
    assert!(
        OpenOptions::new()
            .write(true)
            .open(path.join(INSTALLER))
            .is_err()
    );
    drop(lock);
    drop(work);
    assert!(!path.join(INSTALLER).exists());
    assert_eq!(fs::read(&canary).unwrap(), b"keep");
    fs::remove_file(canary).unwrap();
    fs::remove_dir(path).unwrap();
}

#[test]
fn child_sees_only_its_own_staging_directory() {
    // Exercise the actual Windows CreateProcess + file-sharing rules using
    // this test itself. No installation, registry writes or network requests.
    if env::var_os("SNAPLING_TEST_CHILD").is_some() {
        let cwd = env::current_dir().unwrap();
        assert_eq!(env::temp_dir(), cwd);
        assert_eq!(env::var_os("TEMP").unwrap(), cwd);
        assert_eq!(env::var_os("TMP").unwrap(), cwd);
        fs::write(cwd.join("probe"), b"passed").unwrap();
        return;
    }
    let mut work = Workspace::create(&env::temp_dir()).unwrap();
    let exe = fs::read(env::current_exe().unwrap()).unwrap();
    let lock = work.stage(&exe).unwrap();
    let dir = work.path.clone();
    let output = work
        .command(false)
        .env("SNAPLING_TEST_CHILD", "1")
        .args([
            "--exact",
            "native::tests::child_sees_only_its_own_staging_directory",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(fs::read(dir.join("probe")).unwrap(), b"passed");
    fs::remove_file(dir.join("probe")).unwrap();
    drop(lock);
    drop(work);
    assert!(!dir.exists());
}

#[test]
fn update_relaunch_requires_success_and_silent_install_stays_silent() {
    assert!(restart(0, false, true));
    assert!(!restart(5, false, true));
    assert!(!restart(LAUNCH, false, true));
    assert!(!restart(0, true, false));
    assert!(restart(LAUNCH, false, false));
    assert!(!restart(LAUNCH, true, false));
}
