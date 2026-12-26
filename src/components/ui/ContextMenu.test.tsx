// SPDX-License-Identifier: GPL-3.0-or-later
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { ContextMenu } from './ContextMenu';
import { MenuItem } from './Menu';

it.each(['{Shift>}{F10}{/Shift}', '{ContextMenu}'])(
  'opens at what has the focus with %s, and gives the focus back',
  async (keys) => {
    const onPlay = vi.fn();
    const user = userEvent.setup();
    render(
      <ContextMenu menu={<MenuItem onClick={onPlay}>Play</MenuItem>}>
        <button type="button">A show</button>
      </ContextMenu>,
    );

    await user.tab();
    await user.keyboard(keys);
    await screen.findByRole('menu');
    await expectAccessible();
    await user.click(screen.getByRole('menuitem', { name: 'Play' }));

    expect(onPlay).toHaveBeenCalledOnce();
    await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'A show' })));
  },
);

it('opens on a right click, and leaves a plain click to what is inside', async () => {
  const onClick = vi.fn();
  const user = userEvent.setup();
  render(
    <ContextMenu menu={<MenuItem>Play</MenuItem>}>
      <button type="button" onClick={onClick}>
        A show
      </button>
    </ContextMenu>,
  );
  const button = screen.getByRole('button', { name: 'A show' });

  await user.click(button);
  expect(onClick).toHaveBeenCalledOnce();
  expect(screen.queryByRole('menu')).toBeNull();

  fireEvent.contextMenu(button);
  expect(await screen.findByRole('menu')).toBeTruthy();
});
