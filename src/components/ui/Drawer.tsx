// SPDX-License-Identifier: GPL-3.0-or-later
// Base UI's own Drawer adds swiping to its Dialog, which none of the three inputs has. Without
// it, its documentation says to place a Dialog at the edge.
import { Dialog as BaseDialog } from '@base-ui/react/dialog';
import { X } from 'lucide-react';
import { useRef, type ReactElement, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { backdrop } from './backdrop';
import { IconButton } from './IconButton';

export interface DrawerProps {
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  /** The button that opens it. Focus returns there. */
  trigger?: ReactElement;
  title: string;
  /** Controls that act at once, so that closing is all that is left to do. */
  children: ReactNode;
  /** Buttons that stay in view below them, such as one that clears them all. */
  actions?: ReactNode;
}

/** A panel at the end edge of the window, for controls that belong to the page beside it. */
export function Drawer({ open, onOpenChange, trigger, title, children, actions }: DrawerProps) {
  const { t } = useTranslation();
  const body = useRef<HTMLDivElement>(null);

  return (
    <BaseDialog.Root open={open} onOpenChange={(next) => onOpenChange?.(next)}>
      {trigger && <BaseDialog.Trigger render={trigger} />}
      <BaseDialog.Portal>
        <BaseDialog.Backdrop className={backdrop} />
        <BaseDialog.Popup
          // What it is opened for, not the button that closes it, whose tooltip would open too.
          initialFocus={() =>
            body.current?.querySelector<HTMLElement>(
              ':is(button, input, select, textarea, a[href], [tabindex]):not(:disabled, [tabindex="-1"])',
            ) ?? true
          }
          className="fixed inset-y-0 end-0 flex w-96 max-w-11/12 flex-col gap-4 rounded-s-lg bg-surface-4 py-6 wrap-anywhere text-text shadow-dialog transition-[translate,opacity] duration-(--duration-slow) ease-standard data-ending-style:translate-x-(--drawer-from) data-ending-style:opacity-0 data-ending-style:ease-exit data-starting-style:translate-x-(--drawer-from) data-starting-style:opacity-0 light:border-s light:border-border"
        >
          <div className="flex items-start justify-between gap-2 px-6">
            <BaseDialog.Title className="min-w-0 pt-1 text-title">{title}</BaseDialog.Title>
            <BaseDialog.Close render={<IconButton label={t('close')} icon={<X />} className="-me-2" />} />
          </div>
          {/* The padding is also the room a focus ring needs, which a scrolling box would cut. */}
          <div ref={body} className="flex min-h-0 flex-1 fade-edges flex-col gap-6 overflow-y-auto px-6 py-1">
            {children}
          </div>
          {actions && <div className="flex flex-wrap justify-end gap-2 px-6">{actions}</div>}
        </BaseDialog.Popup>
      </BaseDialog.Portal>
    </BaseDialog.Root>
  );
}
