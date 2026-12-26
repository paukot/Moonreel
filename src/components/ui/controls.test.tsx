// SPDX-License-Identifier: GPL-3.0-or-later
// The primitives that hold a value or open something.
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { Button } from './Button';
import { Checkbox } from './Checkbox';
import { Popover } from './Popover';
import { RadioGroup } from './RadioGroup';
import { Slider } from './Slider';

it('ticks and clears a checkbox by its words, and not when disabled', async () => {
  const onChange = vi.fn();
  const user = userEvent.setup();
  render(
    <>
      <Checkbox label="Exact match" checked={false} onChange={onChange} />
      <Checkbox label="Subtitles" checked onChange={onChange} />
      <Checkbox label="Unavailable" checked={false} onChange={onChange} disabled />
    </>,
  );

  await user.click(screen.getByText('Exact match'));
  await user.click(screen.getByRole('checkbox', { name: 'Subtitles' }));
  await user.click(screen.getByText('Unavailable'));

  expect(onChange.mock.calls).toEqual([[true], [false]]);
  await expectAccessible();
});

it.each([false, true])('names a group of radios, its label hidden: %s', async (hideLabel) => {
  const onChange = vi.fn();
  const user = userEvent.setup();
  render(
    <RadioGroup
      label="Version"
      hideLabel={hideLabel}
      options={[
        { value: 'sub', label: 'Sub' },
        { value: 'dub', label: 'Dub' },
      ]}
      value="sub"
      onChange={onChange}
    />,
  );

  expect(screen.getByRole('radiogroup', { name: 'Version' })).toBeTruthy();
  expect(screen.getByRole('radio', { name: 'Sub' }).getAttribute('aria-checked')).toBe('true');
  await user.click(screen.getByRole('radio', { name: 'Dub' }));

  expect(onChange).toHaveBeenCalledWith('dub');
  await expectAccessible();
});

it('asks for a slider’s value once a key press is over, and says it in words', async () => {
  const onCommit = vi.fn();
  const user = userEvent.setup();
  render(<Slider label="Seek" value={10} max={90} valueText={(value) => `${value} s`} onCommit={onCommit} />);
  const slider = screen.getByRole('slider', { name: 'Seek' });

  expect(slider.getAttribute('aria-valuetext')).toBe('10 s');
  slider.focus();
  await user.keyboard('{ArrowRight}');
  await user.keyboard('{End}');

  expect(onCommit.mock.calls).toEqual([[11], [90]]);
  await expectAccessible();
});

it('opens a popover from its trigger, and gives the focus back on Escape', async () => {
  const user = userEvent.setup();
  render(
    <Popover label="More controls" trigger={<Button>More</Button>}>
      <Button>Episodes</Button>
    </Popover>,
  );
  const trigger = screen.getByRole('button', { name: 'More' });

  await user.click(trigger);
  expect(await screen.findByRole('dialog', { name: 'More controls' })).toBeTruthy();
  await expectAccessible(screen.getByRole('dialog'));
  await user.keyboard('{Escape}');

  await vi.waitFor(() => expect(document.activeElement).toBe(trigger));
});
