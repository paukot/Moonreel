// SPDX-License-Identifier: GPL-3.0-or-later
// The primitives that hold a value or open something.
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, it, onTestFinished, vi } from 'vitest';
import { layerIsOpen } from '../../app/useShortcuts';
import { expectAccessible } from '../../test/axe';
import { Button } from './Button';
import { Checkbox } from './Checkbox';
import { Popover } from './Popover';
import { RadioGroup } from './RadioGroup';
import { Segmented } from './Segmented';
import { Select } from './Select';
import { RangeSlider, Slider } from './Slider';
import { Switch } from './Switch';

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

function Version() {
  const [value, setValue] = useState('sub');
  return (
    <Segmented
      label="Version"
      options={[
        { value: 'sub', label: 'Sub' },
        { value: 'dub', label: 'Dub' },
      ]}
      value={value}
      onChange={setValue}
    />
  );
}

it('switches between its choices with a press and with the arrow keys', async () => {
  const user = userEvent.setup();
  render(<Version />);
  const radio = (name: string) => screen.getByRole('radio', { name });
  const checked = (name: string) => radio(name).getAttribute('aria-checked');

  expect(screen.getByRole('radiogroup', { name: 'Version' })).toBeTruthy();
  await user.tab();
  expect(document.activeElement).toBe(radio('Sub'));
  await user.keyboard('{ArrowRight}');
  await waitFor(() => expect(checked('Dub')).toBe('true'));
  await user.click(radio('Sub'));

  expect(checked('Sub')).toBe('true');
  expect(checked('Dub')).toBe('false');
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

it('counts each key press from what was asked for, until the value moves', async () => {
  const onCommit = vi.fn();
  const user = userEvent.setup();
  const seek = (value: number) => <Slider label="Seek" value={value} max={90} onCommit={onCommit} />;
  const { rerender } = render(seek(10));
  const slider = screen.getByRole('slider', { name: 'Seek' }) as HTMLInputElement;

  slider.focus();
  await user.keyboard('{ArrowRight>3/}');

  expect(onCommit.mock.calls).toEqual([[11], [12], [13]]);
  expect(slider.value).toBe('13');
  rerender(seek(20));
  expect(slider.value).toBe('20');
});

it('moves each end of a stretch, says both, and keeps them in their order', async () => {
  const onCommit = vi.fn();
  const user = userEvent.setup();
  render(
    <RangeSlider
      label="Score"
      thumbs={['Score, at least', 'Score, at most']}
      min={0}
      max={100}
      step={5}
      value={[60, 65]}
      text={(from, to) => `${from} to ${to}`}
      onCommit={onCommit}
    />,
  );
  await expectAccessible();

  screen.getByRole('slider', { name: 'Score, at most' }).focus();
  await user.keyboard('{ArrowRight}');
  expect(screen.getByText('60 to 70')).toBeTruthy();
  screen.getByRole('slider', { name: 'Score, at least' }).focus();
  await user.keyboard('{ArrowRight>4/}');

  expect(onCommit.mock.calls.every(([from, to]) => from <= to)).toBe(true);
  expect(onCommit.mock.calls.slice(0, 3)).toEqual([
    [60, 70],
    [65, 70],
    [70, 70],
  ]);
});

it('leaves Alt and the arrows to the history', async () => {
  const onCommit = vi.fn();
  const heard = vi.fn();
  window.addEventListener('keydown', heard);
  onTestFinished(() => window.removeEventListener('keydown', heard));
  const user = userEvent.setup();
  render(<Slider label="Seek" value={10} max={90} onCommit={onCommit} />);

  screen.getByRole('slider', { name: 'Seek' }).focus();
  await user.keyboard('{Alt>}{ArrowLeft}{/Alt}');

  expect(heard.mock.calls.map(([event]) => (event as KeyboardEvent).key)).toContain('ArrowLeft');
  expect(onCommit).not.toHaveBeenCalled();
});

it('turns a switch by a press and by the keyboard, and not when disabled', async () => {
  const onChange = vi.fn();
  const user = userEvent.setup();
  render(
    <>
      <label htmlFor="exact">Exact match</label>
      <Switch id="exact" checked={false} onChange={onChange} />
      <label htmlFor="subtitles">Subtitles</label>
      <Switch id="subtitles" checked onChange={onChange} />
      <label htmlFor="off">Unavailable</label>
      <Switch id="off" checked={false} onChange={onChange} disabled />
    </>,
  );

  await user.click(screen.getByRole('switch', { name: 'Exact match' }));
  screen.getByRole('switch', { name: 'Subtitles' }).focus();
  await user.keyboard(' ');
  await user.click(screen.getByRole('switch', { name: 'Unavailable' }));

  expect(onChange.mock.calls).toEqual([[true], [false]]);
  await expectAccessible();
});

it('picks from a list that the keyboard opens, closes and returns from', async () => {
  const onChange = vi.fn();
  const user = userEvent.setup();
  render(
    <>
      <span id="quality">Quality</span>
      <Select
        aria-labelledby="quality"
        value="best"
        options={[
          { value: 'best', label: 'Best' },
          { value: '720', label: '720p' },
          { value: '360', label: '360p', disabled: true },
        ]}
        onChange={onChange}
      />
    </>,
  );
  const trigger = screen.getByRole('combobox', { name: 'Quality' });
  expect(trigger.textContent).toContain('Best');
  await expectAccessible();

  await user.tab();
  await user.keyboard('{Enter}');
  await screen.findByRole('option', { name: '720p' });
  expect(layerIsOpen()).toBe(true);
  await user.keyboard('{Escape}');
  await waitFor(() => expect(document.activeElement).toBe(trigger));
  expect(onChange).not.toHaveBeenCalled();

  await user.keyboard('{Enter}');
  await user.click(await screen.findByRole('option', { name: '720p' }));
  expect(onChange.mock.calls).toEqual([['720']]);
  expect(layerIsOpen()).toBe(false);
});
