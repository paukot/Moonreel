// SPDX-License-Identifier: GPL-3.0-or-later
import { QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createMemoryRouter } from 'react-router';
import { RouterProvider } from 'react-router/dom';
import { afterEach, expect, it, vi } from 'vitest';
import { createQueryClient } from '../../app/queryClient';
import { useOpenShow } from './useOpenShow';

function Cards() {
  const open = useOpenShow();
  return [1, 2].map((id) => (
    <button key={id} data-show={id} onClick={() => open(id)}>
      <span data-card-art="" data-testid={`art-${id}`} />
      {`Show ${id}`}
    </button>
  ));
}

function show() {
  const router = createMemoryRouter([
    { path: '/', element: <Cards /> },
    { path: '/show/:id', element: <h1>The page</h1> },
  ]);
  render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
}

afterEach(() => {
  Reflect.deleteProperty(document, 'startViewTransition');
});

it('names the picture of the pressed card alone, and has the page drawn when the change is over', async () => {
  let named: string[] = [];
  let drawn = false;
  const start = vi.fn((change: () => Promise<void>) => {
    named = [1, 2].map((id) => screen.getByTestId(`art-${id}`).style.viewTransitionName);
    const done = change().then(() => {
      drawn = screen.queryByRole('heading', { name: 'The page' }) !== null;
    });
    return { ready: done, finished: done } as unknown as ViewTransition;
  });
  Object.assign(document, { startViewTransition: start });
  show();
  await userEvent.click(screen.getByRole('button', { name: 'Show 2' }));
  await screen.findByRole('heading', { name: 'The page' });
  await vi.waitFor(() => expect(drawn).toBe(true));
  expect(start).toHaveBeenCalledTimes(1);
  expect(named).toEqual(['', 'show-art']);
});

it('just goes there in a web view without transitions', async () => {
  show();
  await userEvent.click(screen.getByRole('button', { name: 'Show 1' }));
  await screen.findByRole('heading', { name: 'The page' });
});
