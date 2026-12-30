// SPDX-License-Identifier: GPL-3.0-or-later
import { Tooltip as BaseTooltip } from '@base-ui/react/tooltip';
import { createContext, use, useState, type ReactElement, type ReactNode } from 'react';

/** For the pointer only: a tooltip opens at once on keyboard focus. */
const HOVER_DELAY_MS = 500;

export function TooltipProvider({ children }: { children: ReactNode }) {
  return <BaseTooltip.Provider delay={HOVER_DELAY_MS}>{children}</BaseTooltip.Provider>;
}

const Shared = createContext<BaseTooltip.Handle<string> | undefined>(undefined);

/** Every `Tooltip` within is one and the same, which goes to whatever is pointed at: for long lists. */
export function SharedTooltip({ children }: { children: ReactNode }) {
  const [handle] = useState(() => BaseTooltip.createHandle<string>());
  return (
    <Shared value={handle}>
      {children}
      <BaseTooltip.Root handle={handle}>{({ payload }) => <Words>{payload}</Words>}</BaseTooltip.Root>
    </Shared>
  );
}

function Words({ children }: { children: ReactNode }) {
  return (
    <BaseTooltip.Portal>
      <BaseTooltip.Positioner sideOffset={8}>
        <BaseTooltip.Popup className="max-w-prose origin-(--transform-origin) rounded-sm bg-surface-4 px-2 py-1 text-caption wrap-anywhere whitespace-pre-line text-text shadow-raised transition-[opacity,scale] duration-(--duration-base) ease-standard data-ending-style:scale-(--scale-pop) data-ending-style:opacity-0 data-ending-style:ease-exit data-starting-style:scale-(--scale-pop) data-starting-style:opacity-0 light:border light:border-border">
          {children}
        </BaseTooltip.Popup>
      </BaseTooltip.Positioner>
    </BaseTooltip.Portal>
  );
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
  const shared = use(Shared);
  // The shared one does not ask what each trigger needs.
  if (shared && !needed) {
    return <BaseTooltip.Trigger handle={shared} payload={label} disabled={disabled} render={children} />;
  }
  return (
    <BaseTooltip.Root
      disabled={disabled}
      onOpenChange={(open, details) => {
        if (open && needed?.() === false) details.cancel();
      }}
    >
      <BaseTooltip.Trigger render={children} />
      <Words>{label}</Words>
    </BaseTooltip.Root>
  );
}
