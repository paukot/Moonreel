// SPDX-License-Identifier: GPL-3.0-or-later
import { fireEvent, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { layOut } from '../test/layout';
import { useInputModeStore } from './inputMode';
import { press, useArrowKeys } from './keys';

beforeEach(() => {
  document.body.innerHTML = `
    <button id="above" data-box="0 0 200 48"></button>
    <input id="field" data-box="0 60 200 48">
    <input id="date" type="date" data-box="0 120 200 48">
    <button id="below" data-box="0 180 200 48"></button>
    <button id="beside" data-box="220 60 200 48"></button>`;
  layOut();
  renderHook(() => useArrowKeys());
});

afterEach(() => {
  vi.restoreAllMocks();
  document.body.innerHTML = '';
  useInputModeStore.setState(useInputModeStore.getInitialState(), true);
});

/** Presses a key on an element, and says what has the focus after it. */
function key(on: string, name: string, more: object = {}) {
  const element = document.getElementById(on)!;
  element.focus();
  fireEvent.keyDown(element, { key: name, ...more });
  return document.activeElement?.id;
}

it('moves the focus with the arrow keys', () => {
  expect(key('above', 'ArrowDown')).toBe('field');
  expect(key('beside', 'ArrowLeft')).toBe('field');
});

it('leaves a field of text with Up and Down only', () => {
  expect(key('field', 'ArrowDown')).toBe('date');
  expect(key('field', 'ArrowRight')).toBe('field');
});

it('leaves the arrows to a field that steps by them', () => {
  expect(key('date', 'ArrowDown')).toBe('date');
});

it('does nothing with a modifier, or when the control has used the key', () => {
  expect(key('above', 'ArrowDown', { altKey: true })).toBe('above');

  document.getElementById('above')!.addEventListener('keydown', (event) => event.preventDefault());
  expect(key('above', 'ArrowDown')).toBe('above');
});

it('leaves them to the player on the watch screen', () => {
  useInputModeStore.setState({ player: 'steers' });

  expect(key('above', 'ArrowDown')).toBe('above');
});

it('gives a direction of the controller to a menu, whose own keys know the way', () => {
  document.body.innerHTML = '<div role="menu" data-open><div role="menuitem" id="item" tabindex="-1"></div></div>';
  const menu = document.querySelector('[role="menu"]')!;
  const heard = vi.fn((event: Event) => event.preventDefault());
  menu.addEventListener('keydown', heard);
  document.getElementById('item')!.focus();

  press('down', false);

  expect(heard).toHaveBeenCalledWith(expect.objectContaining({ key: 'ArrowDown' }));
});
