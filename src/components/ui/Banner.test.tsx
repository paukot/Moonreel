// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { Banner } from './Banner';
import { Button } from './Button';

it.each([
  ['info', 'status'],
  ['warning', 'status'],
  ['blocking', 'alert'],
] as const)('is announced by its level: %s', async (level, role) => {
  render(<Banner level={level}>Something changed.</Banner>);

  expect(screen.getByRole(role).textContent).toBe('Something changed.');
  expect(screen.queryByRole('button')).toBeNull();
  await expectAccessible();
});

it('offers its action and can be dismissed by keyboard', async () => {
  const onDismiss = vi.fn();
  const user = userEvent.setup();
  render(
    <Banner level="info" action={<Button variant="primary">Update</Button>} onDismiss={onDismiss}>
      An update is ready.
    </Banner>,
  );

  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Update' }));
  await user.tab();
  await user.keyboard('{Enter}');

  expect(onDismiss).toHaveBeenCalledOnce();
  await expectAccessible();
});
