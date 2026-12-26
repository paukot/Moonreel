// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { ListRow } from './ListRow';

it('is pressed as a whole, with what is beside it apart', async () => {
  const user = userEvent.setup();
  const pressed = vi.fn();
  const beside = vi.fn();
  render(
    <ListRow onClick={pressed} actions={<button onClick={beside}>Options</button>}>
      The Lantern Keeper
    </ListRow>,
  );

  await user.click(screen.getByRole('button', { name: 'The Lantern Keeper' }));
  expect(pressed).toHaveBeenCalledOnce();
  await user.click(screen.getByRole('button', { name: 'Options' }));
  expect(beside).toHaveBeenCalledOnce();
  expect(pressed).toHaveBeenCalledOnce();
  await expectAccessible();
});

it('says a second line, and that it is the selected one', async () => {
  render(
    <ListRow onClick={() => {}} second="Episode 7" selected>
      The Lantern Keeper
    </ListRow>,
  );

  const row = screen.getByRole('button', { name: /The Lantern Keeper/ });
  expect(row.textContent).toContain('Episode 7');
  expect(row.getAttribute('aria-current')).toBe('true');
  await expectAccessible();
});
