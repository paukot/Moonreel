// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { Input } from './Input';

const field = () => screen.getByRole<HTMLInputElement>('textbox', { name: 'Proxy' });

it('is named by its label, also a hidden one, and takes typing', async () => {
  const user = userEvent.setup();
  render(<Input label="Proxy" hideLabel />);

  await user.tab();
  await user.keyboard('localhost');

  expect(field().value).toBe('localhost');
  expect(field().getAttribute('aria-invalid')).toBeNull();
  await expectAccessible();
});

it('says what is wrong below the field, and ties the text to it', async () => {
  render(<Input label="Proxy" error="Write it as host:port." />);

  expect(field().getAttribute('aria-invalid')).toBe('true');
  // Said as it appears, wherever the focus is.
  const message = screen.getByRole('alert');
  expect(message.textContent).toBe('Write it as host:port.');
  expect(field().getAttribute('aria-describedby')).toContain(message.closest('[id]')?.id);
  await expectAccessible();
});

it('cannot be reached while disabled', async () => {
  const user = userEvent.setup();
  render(<Input label="Proxy" disabled />);

  await user.tab();

  expect(document.activeElement).toBe(document.body);
  await expectAccessible();
});

it('shakes when its value is refused, but not while it is checked as someone types', () => {
  const { rerender } = render(<Input label="Proxy" error="Write it as host:port." />);
  expect(field().className).toContain('aria-invalid:animate-shake');
  rerender(<Input live label="Proxy" error="Write it as host:port." />);
  expect(field().className).not.toContain('animate-shake');
});
