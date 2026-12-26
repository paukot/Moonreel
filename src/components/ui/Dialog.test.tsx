// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { Button } from './Button';
import { Dialog, DialogClose } from './Dialog';

function open(props: { busy?: boolean; onOpenChange?: (open: boolean) => void } = {}) {
  render(
    <Dialog
      {...props}
      title="Clear history?"
      trigger={<Button>Clear…</Button>}
      actions={
        <>
          <DialogClose render={<Button variant="ghost">Keep</Button>} />
          <Button variant="danger">Clear</Button>
        </>
      }
    >
      Watched marks are kept.
    </Dialog>,
  );
}

const opener = () => screen.getByRole('button', { name: 'Clear…' });

it('takes the focus, holds it, and gives it back on Escape', async () => {
  const user = userEvent.setup();
  open();

  await user.tab();
  await user.keyboard('{Enter}');

  const dialog = await screen.findByRole('dialog', { name: 'Clear history?' });
  await waitFor(() => expect(dialog.contains(document.activeElement)).toBe(true));
  for (let press = 0; press < 4; press += 1) {
    await user.tab();
    await waitFor(() => expect(dialog.contains(document.activeElement)).toBe(true));
  }
  await expectAccessible();

  await user.keyboard('{Escape}');
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(opener()));
});

it('closes by the button that closes it', async () => {
  const user = userEvent.setup();
  open();
  await user.click(opener());

  await user.click(await screen.findByRole('button', { name: 'Keep' }));

  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
});

it('stays open on Escape while its work is in flight', async () => {
  const onOpenChange = vi.fn();
  const user = userEvent.setup();
  open({ busy: true, onOpenChange });
  await user.click(opener());
  await screen.findByRole('dialog');

  await user.keyboard('{Escape}');

  expect(screen.getByRole('dialog')).toBeDefined();
  expect(onOpenChange).not.toHaveBeenCalledWith(false);
});
