// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { Input } from './Input';
import { Palette } from './Palette';

function show(onOpenChange = vi.fn()) {
  render(
    <Palette open onOpenChange={onOpenChange} title="Search" field={<Input label="Search" hideLabel />}>
      <a href="#one" data-result="">
        One
      </a>
      <button type="button">Forget one</button>
      <button type="button" data-result="">
        Two
      </button>
    </Palette>,
  );
  return onOpenChange;
}
const field = () => screen.getByRole('textbox', { name: 'Search' });

it('begins in its field, and the arrows go through the results and nothing else', async () => {
  const user = userEvent.setup();
  show();
  await waitFor(() => expect(document.activeElement).toBe(field()));
  await expectAccessible();

  await user.keyboard('{ArrowUp}');
  expect(document.activeElement).toBe(field());
  await user.keyboard('{ArrowDown}{ArrowDown}');
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Two' }));
  await user.keyboard('{ArrowUp}{ArrowUp}');
  expect(document.activeElement).toBe(field());
});

it('asks to be closed on Escape', async () => {
  const onOpenChange = show();
  await waitFor(() => expect(document.activeElement).toBe(field()));

  await userEvent.setup().keyboard('{Escape}');

  expect(onOpenChange).toHaveBeenCalledWith(false);
});
