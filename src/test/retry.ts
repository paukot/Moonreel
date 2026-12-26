// SPDX-License-Identifier: GPL-3.0-or-later
// Retry on what could not be read, pressed while the answer is still to come (docs/10).
import { act, screen, waitFor } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { expect } from 'vitest';

/** A command that cannot be read: it fails at once, until a test says otherwise. */
export function unreadable() {
  const fail = () => Promise.reject({ code: 'storage.io', retryable: true });
  let next: () => unknown = fail;
  let end = () => {};
  return {
    answer: () => next(),
    /** The next read waits, and fails when `end` is called. */
    hang() {
      next = () =>
        new Promise((_, reject) => {
          end = () => void fail().catch(reject);
        });
    },
    end: () => act(async () => end()),
    recover(read: () => unknown) {
      next = read;
    },
  };
}

/** Presses Retry and sees that the button stays, with the focus, while asked and after a failure. */
export async function pressAndFail(user: UserEvent, read: ReturnType<typeof unreadable>) {
  const button = await screen.findByRole('button', { name: 'Retry' });
  const busy = () => button.getAttribute('aria-busy');
  read.hang();
  await user.click(button);
  await waitFor(() => expect(busy()).toBe('true'));
  expect([button.isConnected, document.activeElement === button]).toEqual([true, true]);
  await read.end();
  await waitFor(() => expect(busy()).toBeNull());
  expect([button.isConnected, document.activeElement === button]).toEqual([true, true]);
}
