// SPDX-License-Identifier: GPL-3.0-or-later
import { screen } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';

/** Asks for the open show and its episodes again, from its menu. */
export async function refreshShow(user: UserEvent) {
  await user.click(await screen.findByRole('button', { name: 'More' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Refresh' }));
}
