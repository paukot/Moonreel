// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { Button } from './Button';
import { Drawer } from './Drawer';

function show(onOpenChange?: (open: boolean) => void) {
  render(
    <Drawer
      title="More filters"
      trigger={<Button>Filters</Button>}
      onOpenChange={onOpenChange}
      actions={<Button>Clear all</Button>}
    >
      <Button disabled>Not now</Button>
      <Button>On disk only</Button>
    </Drawer>,
  );
}

const opener = () => screen.getByRole('button', { name: 'Filters' });

it('starts at its first control that works, holds the focus, and gives it back on Escape', async () => {
  const user = userEvent.setup();
  show();

  await user.tab();
  await user.keyboard('{Enter}');

  const drawer = await screen.findByRole('dialog', { name: 'More filters' });
  await waitFor(() => expect(document.activeElement?.textContent).toBe('On disk only'));
  for (let press = 0; press < 4; press += 1) {
    await user.tab();
    await waitFor(() => expect(drawer.contains(document.activeElement)).toBe(true));
  }
  await expectAccessible();

  await user.keyboard('{Escape}');
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(opener()));
});

it('closes by its button, and says so', async () => {
  const user = userEvent.setup();
  const onOpenChange = vi.fn();
  show(onOpenChange);
  await user.click(opener());
  expect(onOpenChange).toHaveBeenLastCalledWith(true);

  await user.click(await screen.findByRole('button', { name: 'Close' }));

  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(onOpenChange).toHaveBeenLastCalledWith(false);
});
