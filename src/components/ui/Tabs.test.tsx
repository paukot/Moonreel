// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, it } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { Tabs } from './Tabs';

const parts = [
  { value: '0', label: '1–100' },
  { value: '1', label: '101–200' },
];

function Parts() {
  const [value, setValue] = useState('0');
  return (
    <Tabs label="Episode ranges" tabs={parts} value={value} onChange={setValue}>
      Part {value}
    </Tabs>
  );
}

const tab = (name: string) => screen.getByRole('tab', { name });

it('shows the current part, and changes it with the arrow keys', async () => {
  const user = userEvent.setup();
  render(<Parts />);

  await user.tab();
  expect(document.activeElement).toBe(tab('1–100'));
  expect(tab('1–100').getAttribute('aria-selected')).toBe('true');
  expect(screen.getByRole('tabpanel').textContent).toBe('Part 0');
  await expectAccessible();

  await user.keyboard('{ArrowRight}');
  expect(document.activeElement).toBe(tab('101–200'));
  await user.keyboard('{Enter}');

  expect(tab('101–200').getAttribute('aria-selected')).toBe('true');
  expect(screen.getByRole('tabpanel').textContent).toBe('Part 1');
  await expectAccessible();
});
