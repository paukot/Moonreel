// SPDX-License-Identifier: GPL-3.0-or-later
import { Popover as BasePopover } from '@base-ui/react/popover';
import type { ReactElement, ReactNode } from 'react';

/** Controls that there is no room for where their trigger is. Opens above it. */
export function Popover({ trigger, label, children }: { trigger: ReactElement; label: string; children: ReactNode }) {
  return (
    <BasePopover.Root>
      <BasePopover.Trigger render={trigger} />
      <BasePopover.Portal>
        <BasePopover.Positioner side="top" align="end" sideOffset={8}>
          <BasePopover.Popup
            aria-label={label}
            className="flex max-h-(--available-height) w-80 flex-col gap-3 overflow-y-auto rounded-md bg-surface-4 p-4 text-body text-text shadow-raised transition-opacity duration-(--duration-base) ease-standard data-ending-style:opacity-0 data-ending-style:ease-exit data-starting-style:opacity-0 light:border light:border-border"
          >
            {children}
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
