// SPDX-License-Identifier: GPL-3.0-or-later
import { Dialog as BaseDialog } from '@base-ui/react/dialog';
import type { ReactElement, ReactNode } from 'react';

/** Wraps the button that closes the dialog it is in: `<DialogClose render={<Button />} />`. */
export const DialogClose = BaseDialog.Close;

export interface DialogProps {
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  /** The button that opens it. Focus returns there. */
  trigger?: ReactElement;
  title: string;
  children: ReactNode;
  /** Buttons, the primary one last. */
  actions: ReactNode;
  /** While destructive work is in flight, neither Escape nor a click outside closes it. */
  busy?: boolean;
}

export function Dialog({ open, onOpenChange, trigger, title, children, actions, busy }: DialogProps) {
  return (
    <BaseDialog.Root
      open={open}
      disablePointerDismissal={busy}
      onOpenChange={(next, details) => {
        if (!next && busy) details.cancel();
        else onOpenChange?.(next);
      }}
    >
      {trigger && <BaseDialog.Trigger render={trigger} />}
      <BaseDialog.Portal>
        <BaseDialog.Backdrop className="fixed inset-0 bg-scrim transition-opacity duration-(--duration-slow) ease-standard data-ending-style:opacity-0 data-ending-style:ease-exit data-starting-style:opacity-0" />
        <BaseDialog.Popup className="fixed top-1/2 left-1/2 flex max-h-4/5 w-120 max-w-11/12 -translate-x-1/2 -translate-y-1/2 flex-col gap-4 rounded-lg bg-surface-4 p-6 wrap-anywhere text-text shadow-dialog transition-opacity duration-(--duration-slow) ease-standard data-ending-style:opacity-0 data-ending-style:ease-exit data-starting-style:opacity-0 light:border light:border-border">
          <BaseDialog.Title className="text-title">{title}</BaseDialog.Title>
          <BaseDialog.Description render={<div />} className="min-h-0 max-w-prose overflow-y-auto">
            {children}
          </BaseDialog.Description>
          <div className="flex flex-wrap justify-end gap-2">{actions}</div>
        </BaseDialog.Popup>
      </BaseDialog.Portal>
    </BaseDialog.Root>
  );
}
