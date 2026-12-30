// SPDX-License-Identifier: GPL-3.0-or-later
import { toIpcError } from '../api/ipc';
import { showToast } from '../components/ui/toasts';
import { errorText } from './errorText';

/** Says why an action failed that has no place of its own to say it in (docs/10, Where errors appear). */
export function toastError(error: unknown): void {
  const { title, body } = errorText(toIpcError(error));
  showToast({ level: 'danger', title, message: body });
}
