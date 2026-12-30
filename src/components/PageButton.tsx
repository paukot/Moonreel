// SPDX-License-Identifier: GPL-3.0-or-later
import type { ReactNode } from 'react';
import { openPage } from '../app/openPage';
import { Button } from './ui/Button';

/** Opens a page of the project in the user's browser. */
export function PageButton({ address, children }: { address: string; children: ReactNode }) {
  return <Button onClick={() => openPage(address)}>{children}</Button>;
}
