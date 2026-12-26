// SPDX-License-Identifier: GPL-3.0-or-later
import { Radio } from '@base-ui/react/radio';
import { RadioGroup as BaseRadioGroup } from '@base-ui/react/radio-group';
import { useId } from 'react';
import { cn } from './cn';

export function RadioGroup<T extends string>({
  label,
  hideLabel,
  options,
  value,
  onChange,
}: {
  label: string;
  /** For a group whose purpose is plain from its options. */
  hideLabel?: boolean;
  options: readonly { value: T; label: string }[];
  value: T;
  onChange: (value: T) => void;
}) {
  const id = useId();
  return (
    <div className="flex flex-wrap items-center gap-x-4">
      <span id={id} className={cn('text-label text-text-secondary', hideLabel && 'sr-only')}>
        {label}
      </span>
      <BaseRadioGroup
        aria-labelledby={id}
        value={value}
        onValueChange={(next) => onChange(next as T)}
        className="flex flex-wrap gap-x-4"
      >
        {options.map((option) => (
          <label
            key={option.value}
            className="flex min-h-9 items-center gap-2 text-body wrap-anywhere select-none controller:min-h-12"
          >
            <Radio.Root
              value={option.value}
              className="flex size-5 shrink-0 items-center justify-center rounded-full border border-control-border bg-surface-1 data-checked:border-accent"
            >
              <Radio.Indicator className="size-2.5 rounded-full bg-accent data-unchecked:hidden" />
            </Radio.Root>
            {option.label}
          </label>
        ))}
      </BaseRadioGroup>
    </div>
  );
}
