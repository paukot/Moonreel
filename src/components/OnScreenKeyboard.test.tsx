// SPDX-License-Identifier: GPL-3.0-or-later
import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { useInputModeStore } from '../nav/inputMode';
import { OnScreenKeyboard } from './OnScreenKeyboard';

describe('OnScreenKeyboard', () => {
  afterEach(() => {
    useInputModeStore.getState().closeOsk();
  });

  it('types characters, applies Shift and Backspace, and closes on Done', () => {
    const input = document.createElement('input');
    input.value = 'hi';
    document.body.appendChild(input);
    useInputModeStore.getState().openOsk(input);

    render(<OnScreenKeyboard />);

    expect(screen.getByRole('dialog')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Space' }));
    fireEvent.click(screen.getByRole('button', { name: 'Shift' }));
    fireEvent.click(screen.getByRole('button', { name: 'F' }));
    fireEvent.click(screen.getByRole('button', { name: 'Backspace' }));
    fireEvent.click(screen.getByRole('button', { name: 'a' }));

    expect(input.value).toBe('hi a');

    fireEvent.click(screen.getByRole('button', { name: 'Done' }));
    expect(useInputModeStore.getState().oskTarget).toBeNull();
    input.remove();
  });
});
