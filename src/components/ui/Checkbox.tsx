// SPDX-License-Identifier: GPL-3.0-or-later
import { Checkbox as BaseCheckbox } from '@base-ui/react/checkbox';
import { Check } from 'lucide-react';

export function Checkbox({
  label,
  checked,
  onChange,
  disabled,
}: {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
}) {
  return (
    <label className="flex min-h-9 items-center gap-2 text-body wrap-anywhere select-none has-data-disabled:text-text-disabled controller:min-h-12">
      <BaseCheckbox.Root
        checked={checked}
        onCheckedChange={(next) => onChange(next)}
        disabled={disabled}
        className="flex size-5 shrink-0 items-center justify-center rounded-sm border border-control-border bg-surface-1 data-checked:border-accent data-checked:bg-accent data-checked:text-on-accent data-disabled:border-border"
      >
        <BaseCheckbox.Indicator>
          <Check className="size-4" />
        </BaseCheckbox.Indicator>
      </BaseCheckbox.Root>
      {label}
    </label>
  );
}
