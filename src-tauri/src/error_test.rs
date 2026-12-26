// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;

use crate::error::guarded;

#[test]
fn a_panic_in_a_command_is_an_answer() {
    let error = tauri::async_runtime::block_on(guarded::<()>(async {
        // Past the first poll, where a plain `catch_unwind` around the call would miss it.
        tauri::async_runtime::spawn(async {}).await.unwrap();
        panic!("for the test");
    }))
    .unwrap_err();
    assert_eq!(error.code, "app.internal");
}

#[test]
fn an_answer_passes_through() {
    let result = tauri::async_runtime::block_on(guarded(async { Ok(1) }));
    assert_eq!(result, Ok(1));
    let error = CommandError::new("storage.io");
    let result = tauri::async_runtime::block_on(guarded::<()>(async { Err(error.clone()) }));
    assert_eq!(result, Err(error));
}
