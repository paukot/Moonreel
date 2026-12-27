// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use moonreel_engine::env::{Capture, EngineEnv, ca_bundle};

fn joined(folders: &[&str]) -> OsString {
    std::env::join_paths(folders).unwrap()
}

fn engine_env(inherited: &[(&str, OsString)]) -> EngineEnv {
    EngineEnv {
        inherited: inherited
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
        home: "/home/someone".into(),
        scratch: "/scratch".into(),
        ..EngineEnv::default()
    }
}

fn build(env: &EngineEnv, capture: Option<Capture<'_>>) -> BTreeMap<String, String> {
    let text = |value: OsString| value.into_string().unwrap();
    env.build(capture)
        .unwrap()
        .into_iter()
        .map(|(name, value)| (text(name), text(value)))
        .collect()
}

fn table(rows: &[(&str, &str)]) -> BTreeMap<String, String> {
    rows.iter()
        .map(|(name, value)| ((*name).into(), (*value).into()))
        .collect()
}

#[test]
fn a_bridge_run_gets_exactly_the_documented_variables() {
    let env = engine_env(&[
        ("PATH", joined(&["/usr/bin", "/bin"])),
        ("LANG", "de_DE.UTF-8".into()),
        // Of these none may get through.
        ("ANI_CLI_MODE", "dub".into()),
        ("ANI_CLI_QUALITY", "worst".into()),
        ("ANI_CLI_EXACT", "1".into()),
        ("ANI_CLI_PLAYER", "download".into()),
        ("ENV", "/home/someone/.shrc".into()),
    ]);

    assert_eq!(
        build(&env, None),
        table(&[
            ("PATH", joined(&["/usr/bin", "/bin"]).to_str().unwrap()),
            ("HOME", "/home/someone"),
            ("TMPDIR", "/scratch"),
            ("TEMP", "/scratch"),
            ("LANG", "de_DE.UTF-8"),
            ("TERM", "dumb"),
            ("ANI_CLI_HIST_DIR", "/scratch"),
        ])
    );
}

#[test]
fn a_fallback_run_adds_the_stand_ins_the_capture_file_and_the_debug_player() {
    let env = EngineEnv {
        curl_impersonate: Some(PathBuf::from("/tools/curl-impersonate")),
        runtime: Some(PathBuf::from("/git/usr/bin")),
        ..engine_env(&[("PATH", joined(&["/usr/bin"]))])
    };
    let capture = Capture {
        shims: Path::new("/shims"),
        file: Path::new("/scratch/capture"),
    };

    let built = build(&env, Some(capture));

    let path = joined(&[
        "/shims",
        "/tools/curl-impersonate",
        "/git/usr/bin",
        "/usr/bin",
    ]);
    assert_eq!(built["PATH"], path.to_str().unwrap());
    assert_eq!(built["ANI_CLI_PLAYER"], "debug");
    assert_eq!(built["MOONREEL_CAPTURE"], "/scratch/capture");
    assert_eq!(built["LANG"], "C.UTF-8");
}

#[tokio::test]
async fn a_curl_from_elsewhere_is_told_where_the_certificates_are() {
    let bundles = [
        "etc/pki/tls/certs/ca-bundle.crt",
        "etc/ssl/ca-bundle.pem",
        "etc/ssl/certs/ca-certificates.crt",
    ];
    let root = tempfile::tempdir().unwrap();
    let mut found = vec![ca_bundle(root.path()).await];
    for bundle in bundles {
        let path = root.path().join(bundle);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
        found.push(ca_bundle(root.path()).await);
    }
    let named = |bundle: &str| Some(root.path().join(bundle));
    // It finds the last one by itself.
    assert_eq!(found, [None, named(bundles[0]), named(bundles[1]), None]);

    let mut env = engine_env(&[]);
    assert!(!build(&env, None).contains_key("CURL_CA_BUNDLE"));
    env.ca_bundle = Some("/etc/ssl/ca-bundle.pem".into());
    let built = build(&env, None);
    assert_eq!(built["CURL_CA_BUNDLE"], "/etc/ssl/ca-bundle.pem");
}

#[test]
fn an_empty_path_entry_does_not_become_the_working_directory() {
    let env = engine_env(&[("PATH", joined(&["", "/usr/bin", ""]))]);
    assert_eq!(build(&env, None)["PATH"], "/usr/bin");
    assert_eq!(build(&engine_env(&[]), None)["PATH"], "");
}

#[test]
fn the_windows_spelling_of_path_is_understood() {
    let env = engine_env(&[("Path", joined(&["/usr/bin"]))]);
    assert_eq!(build(&env, None)["PATH"], "/usr/bin");
}

#[test]
fn the_proxy_setting_replaces_the_inherited_proxies() {
    let mut env = engine_env(&[
        ("https_proxy", "http://env:1".into()),
        ("NO_PROXY", "localhost".into()),
    ]);
    let built = build(&env, None);
    assert_eq!(built["https_proxy"], "http://env:1");
    assert_eq!(built["NO_PROXY"], "localhost");

    env.proxy = "socks5://setting:2".into();
    let built = build(&env, None);
    let proxies: Vec<_> = built
        .iter()
        .filter(|(name, _)| name.to_lowercase().ends_with("_proxy"))
        .collect();
    assert_eq!(
        proxies,
        [(&"all_proxy".to_owned(), &"socks5://setting:2".to_owned())]
    );
}

/// `/tmp` of every Git for Windows shell of the user is the `TEMP` of the first one, so a
/// folder that is removed after the run must not be named there.
#[test]
fn the_users_temp_is_passed_on_and_never_replaced_by_the_scratch_folder() {
    let users = r"C:\Users\someone\AppData\Local\Temp";
    let built = build(&engine_env(&[("TEMP", users.into())]), None);
    assert_eq!(built["TEMP"], users);
    assert_eq!(built["TMPDIR"], "/scratch");

    let built = build(&engine_env(&[("TEMP", "".into())]), None);
    assert_eq!(built["TEMP"], "/scratch");
}
