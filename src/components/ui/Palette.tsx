// SPDX-License-Identifier: GPL-3.0-or-later
import { Dialog as BaseDialog } from '@base-ui/react/dialog';
import { useRef, type KeyboardEvent, type ReactNode } from 'react';
import { backdrop } from './backdrop';

export interface PaletteProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Read out, and not shown: the field says what it is for. */
  title: string;
  /** The field, and what stands beside it. */
  field: ReactNode;
  /** What the field finds: links and buttons, which the arrow keys go through. */
  children: ReactNode;
}

/**
 * A field that lies over the page with what it finds below it. The results are links and buttons and
 * not the options of a list box, so that a controller reaches them as it reaches anything else.
 */
export function Palette({ open, onOpenChange, title, field, children }: PaletteProps) {
  const popup = useRef<HTMLDivElement>(null);
  const results = useRef<HTMLDivElement>(null);
  const input = () => popup.current?.querySelector('input') ?? null;

  const step = (event: KeyboardEvent) => {
    const by = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!by || event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    // A dialog that is opened from here is drawn elsewhere, and its keys are its own.
    if (!popup.current?.contains(event.target as Node)) return;
    const stops = [...(results.current?.querySelectorAll<HTMLElement>('[data-result]') ?? [])];
    const at = stops.findIndex((stop) => stop.contains(document.activeElement));
    event.preventDefault();
    if (at < 0 && by < 0) return;
    (stops[at + by] ?? (at + by < 0 ? input() : null))?.focus();
  };

  return (
    <BaseDialog.Root open={open} onOpenChange={(next) => onOpenChange(next)}>
      <BaseDialog.Portal>
        <BaseDialog.Backdrop className={backdrop} />
        <BaseDialog.Popup
          ref={popup}
          initialFocus={input}
          onKeyDown={step}
          className="fixed top-1/12 left-1/2 flex max-h-5/6 w-160 max-w-[calc(100%-(--spacing(4)))] -translate-x-1/2 flex-col rounded-lg bg-surface-4 wrap-anywhere text-text shadow-dialog transition-opacity duration-(--duration-base) ease-standard data-ending-style:opacity-0 data-ending-style:ease-exit data-starting-style:opacity-0 light:border light:border-border"
        >
          <BaseDialog.Title className="sr-only">{title}</BaseDialog.Title>
          <div className="p-3">{field}</div>
          <div
            ref={results}
            className="flex min-h-0 scroll-py-3 flex-col gap-3 overflow-y-auto border-t border-border p-3"
          >
            {children}
          </div>
        </BaseDialog.Popup>
      </BaseDialog.Portal>
    </BaseDialog.Root>
  );
}
