// SPDX-License-Identifier: GPL-3.0-or-later
import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { Button } from './Button';
import { Dialog, DialogClose } from './Dialog';

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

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

it('lets the keyboard scroll a text that does not fit, and still starts on a button', async () => {
  // jsdom lays nothing out: say that the text is taller than its box.
  vi.stubGlobal(
    'ResizeObserver',
    class {
      resized: () => void;
      constructor(resized: () => void) {
        this.resized = resized;
      }
      observe() {
        this.resized();
      }
      unobserve() {}
      disconnect() {}
    },
  );
  vi.spyOn(Element.prototype, 'scrollHeight', 'get').mockReturnValue(900);
  const user = userEvent.setup();
  open();

  await user.click(opener());

  const description = await screen.findByText('Watched marks are kept.');
  await waitFor(() => expect(description.getAttribute('tabindex')).toBe('0'));
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Keep' })));
});

it('adds no tab stop for a text that fits', async () => {
  const user = userEvent.setup();
  open();

  await user.click(opener());

  expect((await screen.findByText('Watched marks are kept.')).getAttribute('tabindex')).toBeNull();
});

it('shows the whole of a clamped title to the pointer, and is still named by it', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
  const title = 'Download The Lighthouse at Low Tide, Season 3';
  render(
    <Dialog open clampTitle title={title} actions={<Button>Cancel</Button>}>
      Two episodes.
    </Dialog>,
  );
  const dialog = screen.getByRole('dialog', { name: title });
  expect(screen.getAllByText(title)).toHaveLength(1);

  await user.hover(screen.getByRole('heading', { name: title }));
  await act(() => vi.advanceTimersByTimeAsync(1000));

  expect(screen.getAllByText(title)).toHaveLength(2);
  expect(dialog).toBe(screen.getByRole('dialog', { name: title }));
  vi.useRealTimers();
});
