// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { commandNames, eventNames, renderCommands, renderEvents } from './gen-commands.mjs';

describe('commandNames', () => {
  it('reads the handler list, without module paths and comments, sorted', () => {
    const libRs = `
      .invoke_handler(tauri::generate_handler![
          commands::settings::settings_set,
          // commands::app::app_reset,
          commands::app::app_log, // the page's errors
      ])`;

    expect(commandNames(libRs)).toEqual(['app_log', 'settings_set']);
  });

  it('fails when there is no handler list, so that an empty file is never written', () => {
    expect(() => commandNames('fn main() {}')).toThrow('generate_handler!');
  });
});

describe('eventNames', () => {
  it('reads every *_EVENT constant once, sorted', () => {
    const sources = [
      'pub const TOAST_EVENT: &str = "moonreel://notify/toast";',
      'const STATE_EVENT: &\'static str = "moonreel://player/state";\nconst NOT_ONE: &str = "moonreel://x/y";',
      'use crate::events::TOAST_EVENT;\npub const TOAST_EVENT: &str = "moonreel://notify/toast";',
    ];

    expect(eventNames(sources)).toEqual(['moonreel://notify/toast', 'moonreel://player/state']);
  });
});

describe('the written files', () => {
  it('hold the names as a list and a type', () => {
    expect(renderCommands(['app_log'])).toContain("export const COMMAND_NAMES = [\n  'app_log',\n] as const;");
    expect(renderCommands(['app_log'])).toContain('export type CommandName');
    expect(renderEvents(['moonreel://notify/toast'])).toContain("  'moonreel://notify/toast',\n");
    expect(renderEvents(['moonreel://notify/toast'])).toContain('export type EventName');
  });
});
