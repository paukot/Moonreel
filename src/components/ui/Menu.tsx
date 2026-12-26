// SPDX-License-Identifier: GPL-3.0-or-later
import { Menu as BaseMenu } from '@base-ui/react/menu';
import { Check } from 'lucide-react';
import type { ReactElement, ReactNode } from 'react';

const item =
  'flex min-h-9 cursor-default items-center gap-2 rounded-sm px-3 py-1.5 text-body text-text wrap-anywhere select-none controller:min-h-12 data-highlighted:bg-selected data-disabled:text-text-disabled';

/** The box of a menu, however it was opened. */
export const menuPopup =
  'max-w-80 min-w-48 rounded-md bg-surface-4 p-1 shadow-raised transition-opacity duration-(--duration-base) ease-standard data-ending-style:opacity-0 data-ending-style:ease-exit data-starting-style:opacity-0 light:border light:border-border';

export function Menu({ trigger, children }: { trigger: ReactElement; children: ReactNode }) {
  return (
    <BaseMenu.Root>
      <BaseMenu.Trigger render={trigger} />
      <BaseMenu.Portal>
        <BaseMenu.Positioner sideOffset={4} align="start">
          <BaseMenu.Popup className={menuPopup}>{children}</BaseMenu.Popup>
        </BaseMenu.Positioner>
      </BaseMenu.Portal>
    </BaseMenu.Root>
  );
}

export function MenuItem({
  icon,
  children,
  disabled,
  onClick,
}: {
  icon?: ReactNode;
  children: ReactNode;
  disabled?: boolean;
  onClick?: () => void;
}) {
  return (
    <BaseMenu.Item className={item} disabled={disabled} onClick={onClick}>
      {icon}
      <span className="min-w-0">{children}</span>
    </BaseMenu.Item>
  );
}

/** Items under a name of their own. */
export function MenuGroup({ label, children }: { label: string; children: ReactNode }) {
  return (
    <BaseMenu.Group className="mt-1 border-t border-border pt-1">
      <BaseMenu.GroupLabel className="px-3 py-1 text-caption text-text-muted">{label}</BaseMenu.GroupLabel>
      {children}
    </BaseMenu.Group>
  );
}

/** Items of which one is the current one. */
export const MenuRadioGroup = BaseMenu.RadioGroup;

export function MenuRadioItem({ value, children }: { value: string; children: ReactNode }) {
  return (
    <BaseMenu.RadioItem value={value} className={`${item} data-checked:text-accent`} closeOnClick>
      <span className="min-w-0 flex-1">{children}</span>
      <BaseMenu.RadioItemIndicator>
        <Check />
      </BaseMenu.RadioItemIndicator>
    </BaseMenu.RadioItem>
  );
}
