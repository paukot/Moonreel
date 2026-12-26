// SPDX-License-Identifier: GPL-3.0-or-later
import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { Toaster } from './Toast';
import { showToast } from './toasts';

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

const after = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
const shown = (message: string) => screen.queryAllByText(message).length > 0;

it('shows a notice for five seconds, one with an action for ten, an error until dismissed', async () => {
  const onClick = vi.fn();
  render(<Toaster />);
  await act(async () => {
    showToast({ level: 'info', message: 'Saved' });
    showToast({ level: 'warning', message: 'Playing 720p', action: { label: 'Change', onClick } });
    showToast({ level: 'danger', title: 'Not saved', message: 'The disk is full.' });
  });
  expect(screen.getByRole('region', { name: 'Notifications' })).toBeDefined();
  fireEvent.click(screen.getByRole('button', { name: 'Change' }));
  expect(onClick).toHaveBeenCalledOnce();

  await after(5_000);
  expect([shown('Saved'), shown('Playing 720p'), shown('The disk is full.')]).toEqual([false, true, true]);

  await after(5_000);
  expect([shown('Playing 720p'), shown('The disk is full.')]).toEqual([false, true]);

  await after(60_000);
  expect(shown('The disk is full.')).toBe(true);
  // Base UI keeps it from screen readers until the toasts have focus, so it has no role yet.
  fireEvent.click(screen.getByLabelText('Dismiss'));
  await after(0);
  expect(shown('The disk is full.')).toBe(false);
});

it('announces an error at once', async () => {
  render(<Toaster />);

  await act(async () => showToast({ level: 'danger', message: 'The disk is full.' }));

  expect(screen.getByRole('alert').textContent).toContain('The disk is full.');
});

it('stacks at most three', async () => {
  render(<Toaster />);

  await act(async () => {
    for (const message of ['one', 'two', 'three', 'four']) showToast({ level: 'success', message });
  });

  const limited = [...document.querySelectorAll('[data-limited]')];
  expect(limited.map((toast) => toast.textContent)).toEqual(['one']);
});

it.each(['info', 'success', 'warning', 'danger'] as const)('is accessible: %s', async (level) => {
  render(<Toaster />);
  await act(async () => showToast({ level, message: 'A message' }));
  vi.useRealTimers();

  await expectAccessible();
});
