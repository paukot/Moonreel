// SPDX-License-Identifier: GPL-3.0-or-later
import { Popover as BasePopover } from '@base-ui/react/popover';
import type { ReactElement, ReactNode } from 'react';

/** What there is no room for where its trigger is: controls, or a list. */
export function Popover({
  trigger,
  label,
  children,
  foot,
  side = 'top',
  open,
  onOpenChange,
}: {
  trigger: ReactElement;
  label: string;
  children: ReactNode;
  /** Stays below what scrolls. */
  foot?: ReactNode;
  side?: 'top' | 'bottom';
  /** With `onOpenChange`, for one that something else closes too. */
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
}) {
  return (
    <BasePopover.Root open={open} onOpenChange={onOpenChange}>
      <BasePopover.Trigger render={trigger} />
      <BasePopover.Portal>
        <BasePopover.Positioner side={side} align="end" sideOffset={8}>
          <BasePopover.Popup
            aria-label={label}
            className="flex max-h-(--available-height) w-80 origin-(--transform-origin) flex-col rounded-md bg-surface-4 text-body text-text shadow-raised transition-[opacity,scale] duration-(--duration-base) ease-standard data-ending-style:scale-(--scale-pop) data-ending-style:opacity-0 data-ending-style:ease-exit data-starting-style:scale-(--scale-pop) data-starting-style:opacity-0 light:border light:border-border"
          >
            {/* Scrolls inside the box, which would fade at its edges itself. */}
            <div className="flex min-h-0 fade-edges flex-col gap-3 overflow-y-auto p-4">{children}</div>
            {foot && <div className="flex shrink-0 flex-col p-4 pt-2">{foot}</div>}
          </BasePopover.Popup>
        </BasePopover.Positioner>
      </BasePopover.Portal>
    </BasePopover.Root>
  );
}

/** A button in a popover that closes it, after what the button itself does. */
export function PopoverClose({ children }: { children: ReactElement }) {
  return <BasePopover.Close render={children} />;
}
