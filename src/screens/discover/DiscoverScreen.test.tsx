// SPDX-License-Identifier: GPL-3.0-or-later
import { screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { installMocks } from '../../api/mocks';
import { openApp } from '../../test/app';

describe('DiscoverScreen', () => {
  it('renders AniList discover catalog with filter controls', async () => {
    installMocks();
    openApp('/discover');

    expect(await screen.findByRole('heading', { name: 'Discover' })).toBeTruthy();
    expect(await screen.findByText('In my library only')).toBeTruthy();
  });
});
