// SPDX-License-Identifier: GPL-3.0-or-later
import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { useInputModeStore } from '../nav/inputMode';
import { OnScreenKeyboard } from './OnScreenKeyboard';

describe('OnScreenKeyboard', () => {
  // jsdom hides a popover for good.
  beforeEach(() => {
    HTMLElement.prototype.showPopover = function () {
      this.removeAttribute('popover');
    };
  });
  afterEach(() => {
    Reflect.deleteProperty(HTMLElement.prototype, 'showPopover');
    useInputModeStore.getState().closeOsk();
  });

  it('types characters, applies Shift and Backspace, and closes on Done', () => {
    const input = document.createElement('input');
    input.value = 'hi';
    document.body.appendChild(input);
    useInputModeStore.getState().openOsk(input);

    render(<OnScreenKeyboard />);

    expect(screen.getByRole('dialog', { name: 'On-screen keyboard' })).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Space' }));
    fireEvent.click(screen.getByRole('button', { name: 'Shift' }));
    fireEvent.click(screen.getByRole('button', { name: 'F' }));
    fireEvent.click(screen.getByRole('button', { name: 'Backspace' }));
    fireEvent.click(screen.getByRole('button', { name: 'a' }));

    expect(input.value).toBe('hi a');

    fireEvent.click(screen.getByRole('button', { name: 'Done' }));
    expect(useInputModeStore.getState().oskTarget).toBeNull();
    expect(document.activeElement).toBe(input);
    input.remove();
  });

  it('stands in the dialog of its field, which holds the focus', () => {
    const dialog = document.body.appendChild(document.createElement('div'));
    dialog.setAttribute('role', 'dialog');
    const input = dialog.appendChild(document.createElement('input'));
    useInputModeStore.getState().openOsk(input);

    render(<OnScreenKeyboard />);

    expect(dialog.contains(screen.getByRole('dialog', { name: 'On-screen keyboard' }))).toBe(true);
    act(() => useInputModeStore.getState().closeOsk());
    expect(document.activeElement).toBe(input);
    dialog.remove();
  });
});
