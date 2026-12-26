// SPDX-License-Identifier: GPL-3.0-or-later
// The one door to the host's commands (docs/19-stack.md, Typed IPC). The wrappers in
// commands/ go through it; nothing else calls `invoke`.
import { invoke as tauriInvoke, type InvokeArgs } from '@tauri-apps/api/core';
import type { CommandError } from './bindings/CommandError';
import type { CommandName } from './commands.generated';

/** A `CommandError` of the host, as a JavaScript error. Commands reject with nothing else. */
export class IpcError extends Error implements CommandError {
  readonly code: string;
  readonly params?: CommandError['params'];
  readonly retryable: boolean;
  readonly detail?: string;

  constructor({ code, params, retryable, detail }: CommandError) {
    super(detail ? `${code}: ${detail}` : code);
    this.name = 'IpcError';
    this.code = code;
    this.params = params;
    this.retryable = retryable;
    this.detail = detail;
  }
}

function isCommandError(raw: unknown): raw is CommandError {
  return (
    typeof raw === 'object' &&
    raw !== null &&
    'code' in raw &&
    typeof raw.code === 'string' &&
    'retryable' in raw &&
    typeof raw.retryable === 'boolean'
  );
}

export function toIpcError(raw: unknown): IpcError {
  // Tauri itself rejects with text: a command the window is not granted, or bad arguments.
  return new IpcError(isCommandError(raw) ? raw : { code: 'app.internal', retryable: false, detail: String(raw) });
}

export async function invoke<T>(command: CommandName, args?: InvokeArgs): Promise<T> {
  try {
    return await tauriInvoke<T>(command, args);
  } catch (raw) {
    throw toIpcError(raw);
  }
}
