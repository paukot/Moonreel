// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen } from '@testing-library/react';
import { expect, it } from 'vitest';
import { expectAccessible } from '../test/axe';
import { SettingGroup } from './SettingGroup';
import { SettingRow } from './SettingRow';
import { Switch } from './ui/Switch';

const row = (label: string, help?: string) => (
  <SettingRow label={label} help={help}>
    {(tied) => <Switch {...tied} checked={false} onChange={() => {}} />}
  </SettingRow>
);

/** What a screen reader says after the name of a control. */
const described = (name: string) =>
  (screen.getByRole('switch', { name }).getAttribute('aria-describedby') ?? '')
    .split(' ')
    .filter(Boolean)
    .map((id) => document.getElementById(id)?.textContent);

it('says what holds for every row once, and ties it to each control', async () => {
  render(
    <SettingGroup title="Video and sound" note="From the next time you press play.">
      {row('Volume')}
      {row('Subtitles', 'In mpv.')}
    </SettingGroup>,
  );

  expect(screen.getByRole('region', { name: 'Video and sound' })).toBeTruthy();
  expect(screen.getAllByText('From the next time you press play.')).toHaveLength(1);
  expect(described('Volume')).toEqual(['From the next time you press play.']);
  expect(described('Subtitles')).toEqual(['In mpv.', 'From the next time you press play.']);
  await expectAccessible();
});

it('needs neither a title nor a sentence', async () => {
  render(<SettingGroup>{row('Volume')}</SettingGroup>);

  expect(screen.queryByRole('region')).toBeNull();
  expect(screen.getByRole('switch', { name: 'Volume' }).hasAttribute('aria-describedby')).toBe(false);
  await expectAccessible();
});
