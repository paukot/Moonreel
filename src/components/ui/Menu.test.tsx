// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Plus } from 'lucide-react';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { IconButton } from './IconButton';
import { Menu, MenuItem, MenuRadioGroup, MenuRadioItem } from './Menu';

it('opens by keyboard, marks the current item, skips nothing and runs the chosen one', async () => {
  const onPlay = vi.fn();
  const onRemove = vi.fn();
  const user = userEvent.setup();
  render(
    // An icon button, to prove that a trigger with a tooltip still opens the menu.
    <Menu trigger={<IconButton label="More" icon={<Plus />} />}>
      <MenuItem onClick={onPlay}>Play</MenuItem>
      <MenuItem disabled onClick={onRemove}>
        Remove
      </MenuItem>
      <MenuRadioGroup value="1080p">
        <MenuRadioItem value="1080p">1080p</MenuRadioItem>
        <MenuRadioItem value="720p">720p</MenuRadioItem>
      </MenuRadioGroup>
    </Menu>,
  );

  await user.tab();
  await user.keyboard('{Enter}');

  await screen.findByRole('menu');
  expect(screen.getByRole('menuitem', { name: 'Remove' }).getAttribute('aria-disabled')).toBe('true');
  expect(screen.getByRole('menuitemradio', { name: '1080p' }).getAttribute('aria-checked')).toBe('true');
  expect(screen.getByRole('menuitemradio', { name: '720p' }).getAttribute('aria-checked')).toBe('false');
  await expectAccessible();

  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('menuitem', { name: 'Play' })));
  await user.keyboard('{ArrowDown}{Enter}');
  expect(onRemove).not.toHaveBeenCalled();
  await user.keyboard('{ArrowUp}{Enter}');
  expect(onPlay).toHaveBeenCalledOnce();
  await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'More' })));
});
