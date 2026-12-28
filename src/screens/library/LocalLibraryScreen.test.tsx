// SPDX-License-Identifier: GPL-3.0-or-later
import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { installMocks } from '../../api/mocks';
import { openApp } from '../../test/app';

describe('LocalLibraryScreen', () => {
  it('renders configured library folders, matched local shows, and unmatched tab', async () => {
    installMocks();
    openApp('/library');

    expect(await screen.findByRole('heading', { name: 'My Library' })).toBeTruthy();
    expect(await screen.findByText('Downloads')).toBeTruthy();

    const user = userEvent.setup();
    await user.click(screen.getByRole('tab', { name: /Unmatched \(1\)/i }));
    expect(await screen.findByText('Unknown Fan Project')).toBeTruthy();
  });
});
