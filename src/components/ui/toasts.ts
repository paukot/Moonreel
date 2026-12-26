// SPDX-License-Identifier: GPL-3.0-or-later
// The queue of toasts, reachable from outside the React tree: host events, failed commands.
import { Toast as BaseToast } from '@base-ui/react/toast';
import type { ToastLevel } from '../../api/bindings/ToastLevel';

// docs/02, App shell. An error stays until it is dismissed, which is what 0 means.
const SHOWN_MS = 5_000;
const SHOWN_WITH_ACTION_MS = 10_000;

export const toastManager = BaseToast.createToastManager();

export function showToast({
  level,
  title,
  message,
  action,
}: {
  level: ToastLevel;
  title?: string;
  message: string;
  action?: { label: string; onClick: () => void };
}) {
  return toastManager.add({
    type: level,
    title,
    description: message,
    // An error is announced at once, the rest when the reader is free.
    priority: level === 'danger' ? 'high' : 'low',
    timeout: level === 'danger' ? 0 : action ? SHOWN_WITH_ACTION_MS : SHOWN_MS,
    actionProps: action && { children: action.label, onClick: action.onClick },
  });
}
