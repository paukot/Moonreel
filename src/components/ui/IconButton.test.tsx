// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Plus } from 'lucide-react';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { IconButton } from './IconButton';
import { TooltipProvider } from './Tooltip';

it.each(['ghost', 'on-video'] as const)('has a name, and shows it as a tooltip on focus: %s', async (variant) => {
  const onClick = vi.fn();
  const user = userEvent.setup();
  render(
    <TooltipProvider>
      <IconButton variant={variant} label="Add to watchlist" icon={<Plus />} onClick={onClick} />
    </TooltipProvider>,
  );
  expect(screen.queryByText('Add to watchlist')).toBeNull();

  await user.tab();

  // At once: the delay is for the pointer.
  expect(screen.getByText('Add to watchlist')).toBeDefined();
  await user.keyboard('{Enter}');
  expect(onClick).toHaveBeenCalledOnce();
  await expectAccessible();

  await user.keyboard('{Escape}');
  await waitFor(() => expect(screen.queryByText('Add to watchlist')).toBeNull());
});

it('cannot be pressed while loading or disabled', async () => {
  const onClick = vi.fn();
  const user = userEvent.setup({ pointerEventsCheck: 0 });
  render(
    <>
      <IconButton label="Loading one" icon={<Plus />} loading onClick={onClick} />
      <IconButton label="Disabled one" icon={<Plus />} disabled onClick={onClick} />
    </>,
  );

  for (const button of screen.getAllByRole('button')) await user.click(button);

  expect(onClick).not.toHaveBeenCalled();
  await expectAccessible();
});
