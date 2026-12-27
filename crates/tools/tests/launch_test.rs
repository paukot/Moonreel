// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(unix)]

use std::ffi::OsString;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use moonreel_tools::launch::launch;
use moonreel_tools::users_env::users_env;
use tempfile::TempDir;

/// Far longer than a shell that has one thing to do, so that the outcome is its exit status.
const GRACE: Duration = Duration::from_secs(60);

fn sh(script: &str, out: &Path) -> Command {
    let mut command = Command::new("sh");
    command.args(["-c", script]).arg(out);
    command
}

fn env(more: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
    let path = ("PATH".into(), "/usr/bin:/bin".into());
    let own = |(name, value): &(&str, &str)| (name.into(), value.into());
    std::iter::once(path).chain(more.iter().map(own)).collect()
}

#[tokio::test]
async fn a_launcher_gets_the_users_environment_and_no_other() {
    let folder = TempDir::new().unwrap();
    let out = folder.path().join("env");
    let users = users_env(env(&[
        ("APPDIR", "/tmp/.mount_moon"),
        ("GIO_MODULE_DIR", "/tmp/.mount_moon/usr/lib/gio"),
        ("DISPLAY", ":7"),
    ]));

    launch(vec![sh("env > \"$0\"", &out)], &users, GRACE)
        .await
        .unwrap();

    let seen = std::fs::read_to_string(out).unwrap();
    assert!(seen.contains("DISPLAY=:7\n"), "{seen}");
    // Neither what the image added nor what this test was started with.
    assert!(!seen.contains("mount_moon"), "{seen}");
    assert!(!seen.contains("CARGO_"), "{seen}");
}

/// An AppImage changes into its own folder, and a browser left there would hold it mounted.
#[tokio::test]
async fn a_launcher_starts_in_the_users_home_folder() {
    let folder = TempDir::new().unwrap();
    let home = folder.path().canonicalize().unwrap();
    let out = home.join("folder");
    let users = env(&[("HOME", home.to_str().unwrap())]);

    launch(vec![sh("pwd -P > \"$0\"", &out)], &users, GRACE)
        .await
        .unwrap();

    let seen = std::fs::read_to_string(out).unwrap();
    assert_eq!(Path::new(seen.trim_end()), home);
}

#[tokio::test]
async fn the_next_launcher_is_tried_when_one_does_not_take_it() {
    let folder = TempDir::new().unwrap();
    let out = folder.path().join("taken");
    let launchers = vec![
        Command::new("moonreel-has-no-such-program"),
        sh("exit 3", &out),
        sh("echo taken > \"$0\"", &out),
    ];

    launch(launchers, &env(&[]), GRACE).await.unwrap();

    assert_eq!(std::fs::read_to_string(out).unwrap(), "taken\n");
}

#[tokio::test]
async fn it_fails_when_no_launcher_takes_it() {
    let folder = TempDir::new().unwrap();

    let none = launch(vec![sh("exit 4", folder.path())], &env(&[]), GRACE).await;

    assert!(none.is_err());
}
