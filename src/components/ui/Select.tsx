// SPDX-License-Identifier: GPL-3.0-or-later
import { Select as BaseSelect } from '@base-ui/react/select';
import { Check, ChevronDown } from 'lucide-react';
import type { ComponentProps } from 'react';
import { menuBox, menuScroll } from './menuBox';

export interface SelectOption<T> {
  value: T;
  label: string;
  disabled?: boolean;
}

/** One choice of a short list, named by the label that stands beside it. */
export function Select<T extends string | number>({
  value,
  options,
  onChange,
  disabled,
  ...props
}: Pick<ComponentProps<typeof BaseSelect.Trigger>, 'id' | 'disabled' | 'aria-labelledby' | 'aria-describedby'> & {
  value: T;
  options: readonly SelectOption<T>[];
  onChange: (value: T) => void;
}) {
  return (
    <BaseSelect.Root
      items={options}
      value={value}
      disabled={disabled}
      onValueChange={(next) => {
        if (next !== null) onChange(next);
      }}
    >
      <BaseSelect.Trigger
        {...props}
        className="flex min-h-9 w-56 max-w-full shrink-0 items-center justify-between gap-2 rounded-md border border-control-border bg-surface-1 px-4 py-1.5 text-start text-body wrap-anywhere text-text select-none hover:border-text-muted data-disabled:border-border data-disabled:text-text-disabled controller:min-h-12"
      >
        <BaseSelect.Value />
        <BaseSelect.Icon className="flex text-text-muted">
          <ChevronDown />
        </BaseSelect.Icon>
      </BaseSelect.Trigger>
      <BaseSelect.Portal>
        <BaseSelect.Positioner sideOffset={4} align="start" alignItemWithTrigger={false}>
          <BaseSelect.Popup {...menuBox} className={`${menuBox.className} max-h-(--available-height)`}>
            <div className={menuScroll}>
              {options.map((option) => (
                <BaseSelect.Item
                  key={option.value}
                  value={option.value}
                  disabled={option.disabled}
                  className="flex min-h-9 cursor-default items-center gap-2 rounded-sm px-3 py-1.5 text-body wrap-anywhere text-text select-none data-disabled:text-text-disabled data-highlighted:bg-selected data-selected:text-accent controller:min-h-12"
                >
                  <BaseSelect.ItemText className="min-w-0 flex-1">{option.label}</BaseSelect.ItemText>
                  <BaseSelect.ItemIndicator>
                    <Check />
                  </BaseSelect.ItemIndicator>
                </BaseSelect.Item>
              ))}
            </div>
          </BaseSelect.Popup>
        </BaseSelect.Positioner>
      </BaseSelect.Portal>
    </BaseSelect.Root>
  );
}
