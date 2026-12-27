// SPDX-License-Identifier: GPL-3.0-or-later
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createPortal } from 'react-dom';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { ContextMenu } from './ContextMenu';
import { Menu, MenuItem } from './Menu';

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

it('leaves alone what happens in the menu of something within', async () => {
  const user = userEvent.setup();
  render(
    <ContextMenu menu={<MenuItem>Remove</MenuItem>}>
      <Menu trigger={<button type="button">More</button>}>
        <MenuItem>Play</MenuItem>
      </Menu>
    </ContextMenu>,
  );

  await user.click(screen.getByRole('button', { name: 'More' }));
  const play = await screen.findByRole('menuitem', { name: 'Play' });
  await waitFor(() => expect(screen.getByRole('menu').contains(document.activeElement)).toBe(true));
  fireEvent.contextMenu(play);
  fireEvent.contextMenu(document.querySelector('[role="presentation"]')!);
  await user.keyboard('{Shift>}{F10}{/Shift}');

  expect(screen.queryByRole('menuitem', { name: 'Remove' })).toBeNull();
  expect(screen.getAllByRole('menu')).toHaveLength(1);
});

it('does not take a long press in the menu of something within for its own', async () => {
  vi.useFakeTimers();
  render(
    <ContextMenu menu={<MenuItem>Remove</MenuItem>}>
      <button type="button">A show</button>
      {createPortal(<p>Elsewhere</p>, document.body)}
    </ContextMenu>,
  );
  const press = (on: HTMLElement) => {
    fireEvent.touchStart(on, { touches: [{ clientX: 1, clientY: 1 }] });
    act(() => {
      vi.advanceTimersByTime(1000);
    });
  };

  press(screen.getByText('Elsewhere'));
  expect(screen.queryByRole('menu')).toBeNull();
  press(screen.getByRole('button', { name: 'A show' }));
  expect(screen.getByRole('menu')).toBeTruthy();
  vi.useRealTimers();
});
