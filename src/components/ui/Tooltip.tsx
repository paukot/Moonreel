// SPDX-License-Identifier: GPL-3.0-or-later
import { Tooltip as BaseTooltip } from '@base-ui/react/tooltip';
import type { ReactElement, ReactNode } from 'react';

/** For the pointer only: a tooltip opens at once on keyboard focus. */
const HOVER_DELAY_MS = 500;

export function TooltipProvider({ children }: { children: ReactNode }) {
  return <BaseTooltip.Provider delay={HOVER_DELAY_MS}>{children}</BaseTooltip.Provider>;
}

/**
 * Text that shows beside its trigger. It is seen, not read out: a trigger without text of
 * its own needs `aria-label` too.
 */
export function Tooltip({
  label,
  disabled,
  needed,
  children,
}: {
  label: string;
  /** While the trigger shows the same words itself. */
  disabled?: boolean;
  /** Asked as it is about to open, where only the layout knows whether the trigger shows the words. */
  needed?: () => boolean;
  children: ReactElement;
}) {
  return (
    <BaseTooltip.Root
      disabled={disabled}
      onOpenChange={(open, details) => {
        if (open && needed?.() === false) details.cancel();
      }}
    >
      <BaseTooltip.Trigger render={children} />
      <BaseTooltip.Portal>
        <BaseTooltip.Positioner sideOffset={8}>
          <BaseTooltip.Popup className="max-w-prose rounded-sm bg-surface-4 px-2 py-1 text-caption wrap-anywhere text-text shadow-raised transition-opacity duration-(--duration-base) ease-standard data-ending-style:opacity-0 data-ending-style:ease-exit data-starting-style:opacity-0 light:border light:border-border">
            {label}
          </BaseTooltip.Popup>
        </BaseTooltip.Positioner>
      </BaseTooltip.Portal>
    </BaseTooltip.Root>
  );
}
