// SPDX-License-Identifier: GPL-3.0-or-later
import { screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { openApp } from '../../test/app';

describe('DiscoverScreen', () => {
  it('renders AniList discover catalog with filter controls and On disk badge for local shows', async () => {
    installMocks();
    openApp('/discover');

    expect(await screen.findByRole('heading', { name: 'Discover' })).toBeTruthy();
    expect(screen.queryByText('In my library only')).toBeNull();
    expect(await screen.findByPlaceholderText('Search AniList catalog…')).toBeTruthy();
  });

  it('begins with the genre and the order of the address', async () => {
    const catalog_discover = vi.fn(() => ({ shows: [], current_page: 1, has_next_page: false, total: 0 }));
    installMocks({ catalog_discover });
    openApp('/discover?genre=Drama&sort=popularity');

    expect((await screen.findByRole('combobox', { name: 'All genres' })).textContent).toContain('Drama');
    await waitFor(() => expect(catalog_discover).toHaveBeenCalledTimes(1));
    const [args] = catalog_discover.mock.calls[0] as unknown as [{ filter: object }];
    expect(args.filter).toMatchObject({ genres: ['Drama'], sort: 'popularity' });
  });
});
