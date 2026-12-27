// SPDX-License-Identifier: GPL-3.0-or-later
import { Switch as BaseSwitch } from '@base-ui/react/switch';
import type { ComponentProps } from 'react';

/** On or off, named by the label that stands beside it. */
export function Switch({
  checked,
  onChange,
  ...props
}: Pick<ComponentProps<typeof BaseSwitch.Root>, 'id' | 'disabled' | 'aria-labelledby' | 'aria-describedby'> & {
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <span className="flex min-h-9 shrink-0 items-center controller:min-h-12">
      <BaseSwitch.Root
        {...props}
        checked={checked}
        onCheckedChange={(next) => onChange(next)}
        // The hit area is taller than the track.
        className="relative flex h-6 w-11 items-center rounded-full border border-control-border bg-surface-1 px-0.5 after:absolute after:-inset-2 data-checked:border-accent data-checked:bg-accent data-disabled:border-border"
      >
        <BaseSwitch.Thumb className="size-4.5 rounded-full bg-control-border transition-transform duration-(--duration-fast) ease-standard data-checked:translate-x-5 data-checked:bg-on-accent data-disabled:bg-text-disabled rtl:data-checked:-translate-x-5" />
      </BaseSwitch.Root>
    </span>
  );
}
