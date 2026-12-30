// SPDX-License-Identifier: GPL-3.0-or-later
import { Menu as BaseMenu } from '@base-ui/react/menu';
import { Check, ChevronRight } from 'lucide-react';
import { createContext, use, useId, useRef, type ReactElement, type ReactNode } from 'react';
import { menuBox, menuBoxInstant, menuScroll } from './menuBox';
import { useMenuOpen, type Subject } from './useMenuOpen';

const item =
  'flex min-h-7 cursor-default items-center gap-2 rounded-sm px-2 py-1 text-body text-text wrap-anywhere select-none controller:min-h-12 data-highlighted:bg-selected data-disabled:text-text-disabled';

/** Told by a link that leads to another screen, whose heading takes the focus. */
const Leaving = createContext<() => void>(() => undefined);

export function Menu({
  trigger,
  subject,
  children,
}: {
  trigger: ReactElement;
  /** What the menu acts on, where that can change while it is open. */
  subject?: Subject;
  children: ReactNode;
}) {
  const leaves = useRef(false);
  return (
    <BaseMenu.Root {...useMenuOpen(subject)}>
      <BaseMenu.Trigger render={trigger} />
      <BaseMenu.Portal>
        <BaseMenu.Positioner sideOffset={4} align="start">
          <BaseMenu.Popup
            {...menuBox}
            finalFocus={() => {
              const stays = !leaves.current;
              leaves.current = false;
              return stays;
            }}
            className={`${menuBox.className} max-h-(--available-height)`}
          >
            <div className={menuScroll}>
              <Leaving value={() => (leaves.current = true)}>{children}</Leaving>
            </div>
          </BaseMenu.Popup>
        </BaseMenu.Positioner>
      </BaseMenu.Portal>
    </BaseMenu.Root>
  );
}

export function MenuItem({
  icon,
  children,
  disabled,
  note,
  onClick,
}: {
  icon?: ReactNode;
  children: ReactNode;
  disabled?: boolean;
  /** A line below, such as why the item cannot be picked. */
  note?: string;
  onClick?: () => void;
}) {
  const id = useId();
  return (
    <BaseMenu.Item
      className={item}
      disabled={disabled}
      onClick={onClick}
      // The line below describes the item, and is no part of its name.
      aria-labelledby={note && `${id}label`}
      aria-describedby={note && `${id}note`}
    >
      {icon}
      <span className="min-w-0">
        <span id={`${id}label`}>{children}</span>
        {note && (
          <span id={`${id}note`} className="block text-caption text-text-secondary">
            {note}
          </span>
        )}
      </span>
    </BaseMenu.Item>
  );
}

/** An item that leads somewhere: `<MenuLink render={<Link to="/history" />}>`. */
export function MenuLink({
  render,
  icon,
  current,
  children,
}: {
  render: ReactElement;
  icon?: ReactNode;
  /** Whether it leads to where we are. */
  current?: boolean;
  children: ReactNode;
}) {
  const leave = use(Leaving);
  return (
    <BaseMenu.LinkItem
      render={render}
      closeOnClick
      onClick={() => !current && leave()}
      aria-current={current ? 'page' : undefined}
      className={`${item} aria-[current=page]:text-accent`}
    >
      {icon}
      <span className="min-w-0 flex-1">{children}</span>
      {current && <Check />}
    </BaseMenu.LinkItem>
  );
}

/** Items under a name of their own. */
export function MenuGroup({ label, children }: { label: string; children: ReactNode }) {
  return (
    <BaseMenu.Group className="mt-1 border-t border-border pt-1">
      <BaseMenu.GroupLabel className="px-2 py-1 text-caption text-text-muted">{label}</BaseMenu.GroupLabel>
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

/** A toggleable checkbox row inside a menu or context menu. */
export function MenuCheckboxItem({
  checked,
  onCheckedChange,
  icon,
  disabled,
  children,
}: {
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
  icon?: ReactNode;
  disabled?: boolean;
  children: ReactNode;
}) {
  return (
    <BaseMenu.CheckboxItem
      checked={checked}
      onCheckedChange={onCheckedChange}
      disabled={disabled}
      className={`${item} data-checked:text-accent`}
    >
      {icon}
      <span className="min-w-0 flex-1">{children}</span>
      <BaseMenu.CheckboxItemIndicator>
        <Check />
      </BaseMenu.CheckboxItemIndicator>
    </BaseMenu.CheckboxItem>
  );
}

/** A horizontal divider between sections of a menu. */
export function MenuSeparator() {
  return <BaseMenu.Separator className="my-1 h-px bg-border" />;
}

/** A cascading submenu inside a Menu or ContextMenu (opens immediately with zero hover delay or fade). */
export function MenuSubmenu({
  label,
  icon,
  disabled,
  children,
}: {
  label: string;
  icon?: ReactNode;
  disabled?: boolean;
  children: ReactNode;
}) {
  return (
    <BaseMenu.SubmenuRoot>
      <BaseMenu.SubmenuTrigger disabled={disabled} delay={0} closeDelay={0} className={item}>
        {icon}
        <span className="min-w-0 flex-1">{label}</span>
        <ChevronRight className="size-4 text-text-muted" aria-hidden="true" />
      </BaseMenu.SubmenuTrigger>
      <BaseMenu.Portal>
        <BaseMenu.Positioner sideOffset={4} alignOffset={-4}>
          <BaseMenu.Popup {...menuBoxInstant} className={`${menuBoxInstant.className} max-h-96`}>
            <div className={menuScroll}>{children}</div>
          </BaseMenu.Popup>
        </BaseMenu.Positioner>
      </BaseMenu.Portal>
    </BaseMenu.SubmenuRoot>
  );
}
