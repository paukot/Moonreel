// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import { SharedTooltip, Tooltip } from './Tooltip';

it('is one tooltip for a list, with the words of what has the focus', async () => {
  const user = userEvent.setup();
  render(
    <SharedTooltip>
      {['Frieren', 'Mushishi'].map((name) => (
        <Tooltip key={name} label={`All of ${name}`}>
          <button type="button">{name}</button>
        </Tooltip>
      ))}
    </SharedTooltip>,
  );

  await user.tab();
  expect(await screen.findByText('All of Frieren')).toBeTruthy();
  await user.tab();
  expect(await screen.findByText('All of Mushishi')).toBeTruthy();
  expect(screen.queryByText('All of Frieren')).toBeNull();
  await user.keyboard('{Escape}');
  await waitFor(() => expect(screen.queryByText('All of Mushishi')).toBeNull());
});
