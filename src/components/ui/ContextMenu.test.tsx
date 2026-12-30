// SPDX-License-Identifier: GPL-3.0-or-later
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createPortal } from 'react-dom';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { ContextMenu, ListContextMenu } from './ContextMenu';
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

/** A key pressed earlier goes to the item instead. */
const menuHasFocus = () => waitFor(() => expect(screen.getByRole('menu').contains(document.activeElement)).toBe(true));

const shows = (...names: string[]) => (
  <ListContextMenu items={names} keyOf={(name) => name} menu={(name) => <MenuItem>Remove {name}</MenuItem>}>
    <p>Continue watching</p>
    <ul>
      {names.map((name, at) => (
        <li key={name} aria-posinset={at + 1} aria-setsize={names.length}>
          <button type="button">{name}</button>
        </li>
      ))}
    </ul>
  </ListContextMenu>
);

it('is one menu for a list, which opens for the item it is asked on and for nothing beside them', async () => {
  const user = userEvent.setup();
  render(shows('Frieren', 'Mushishi'));

  fireEvent.contextMenu(screen.getByText('Continue watching'));
  expect(screen.queryByRole('menu')).toBeNull();

  for (const name of ['Mushishi', 'Frieren']) {
    act(() => screen.getByRole('button', { name }).focus());
    await user.keyboard('{Shift>}{F10}{/Shift}');
    expect(await screen.findByRole('menuitem', { name: `Remove ${name}` })).toBeTruthy();
    await menuHasFocus();
    await expectAccessible();
    await user.keyboard('{Escape}');
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name })));
  }
});

it('gives the focus to the item its menu was last asked on', async () => {
  const user = userEvent.setup();
  render(shows('Frieren', 'Mushishi'));
  act(() => screen.getByRole('button', { name: 'Frieren' }).focus());

  fireEvent.contextMenu(screen.getByRole('button', { name: 'Mushishi' }));
  await menuHasFocus();
  await user.keyboard('{Escape}');

  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Mushishi' })));
});

it('closes the menu of an item that goes, and gives the focus to what stands in its place', async () => {
  const user = userEvent.setup();
  const { rerender } = render(shows('Frieren', 'Mushishi', 'Pluto'));
  act(() => screen.getByRole('button', { name: 'Mushishi' }).focus());
  await user.keyboard('{Shift>}{F10}{/Shift}');
  await menuHasFocus();

  rerender(shows('Frieren', 'Pluto'));

  await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Pluto' })));
});
