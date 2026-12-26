// SPDX-License-Identifier: GPL-3.0-or-later
import { fireEvent } from '@testing-library/react';
import { afterEach, beforeEach, expect, it } from 'vitest';
import { trackInputMode } from './inputMode';

let root: HTMLElement;
let stop: () => void;

beforeEach(() => {
  root = document.createElement('div');
  stop = trackInputMode(root);
});
afterEach(() => stop());

const move = (clientX: number) => fireEvent.pointerMove(window, { clientX, clientY: 0 });
const key = (name: string) => fireEvent.keyDown(window, { key: name });

it('starts with the pointer and turns to the keyboard on a key', () => {
  expect(root.dataset.input).toBe('pointer');

  key('Tab');

  expect(root.dataset.input).toBe('keyboard');
});

it('ignores a modifier pressed alone', () => {
  key('Shift');
  key('Control');

  expect(root.dataset.input).toBe('pointer');
});

it('turns back to the pointer only when it moves more than 4 px', () => {
  move(100);
  key('ArrowDown');
  move(104);

  expect(root.dataset.input).toBe('keyboard');

  move(105);

  expect(root.dataset.input).toBe('pointer');
});

it('turns back to the pointer on a press, even one an element stops', () => {
  const button = document.body.appendChild(document.createElement('button'));
  button.addEventListener('pointerdown', (event) => event.stopPropagation());
  key('Enter');

  fireEvent.pointerDown(button);

  expect(root.dataset.input).toBe('pointer');
  button.remove();
});

it('stops following when told to', () => {
  stop();

  key('Tab');

  expect(root.dataset.input).toBe('pointer');
});
