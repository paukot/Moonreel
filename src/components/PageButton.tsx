// SPDX-License-Identifier: GPL-3.0-or-later
import type { ReactNode } from 'react';
import { commands } from '../api/commands';
import { toIpcError } from '../api/ipc';
import { errorText } from '../app/errorText';
import { Button } from './ui/Button';
import { showToast } from './ui/toasts';

/** Opens a page of the project in the user's browser. */
export function PageButton({ address, children }: { address: string; children: ReactNode }) {
  const open = () =>
    void commands.app_open_external(address).catch((error: unknown) => {
      const { title, body } = errorText(toIpcError(error));
      showToast({ level: 'danger', title, message: body });
    });
  return <Button onClick={open}>{children}</Button>;
}
