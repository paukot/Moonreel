// SPDX-License-Identifier: GPL-3.0-or-later
import { Radio } from '@base-ui/react/radio';
import { RadioGroup as BaseRadioGroup } from '@base-ui/react/radio-group';
import { useId, type ReactNode } from 'react';
import { cn } from './cn';

export function RadioGroup<T extends string>({
  label,
  hideLabel,
  stacked,
  options,
  value,
  onChange,
}: {
  label: string;
  /** For a group whose purpose is plain from its options. */
  hideLabel?: boolean;
  /** One under another, for options that are more than a word. */
  stacked?: boolean;
  options: readonly { value: T; label: ReactNode; disabled?: boolean }[];
  /** Null while nothing is chosen. */
  value: T | null;
  onChange: (value: T) => void;
}) {
  const id = useId();
  return (
    <div className={cn('flex gap-x-4', stacked ? 'flex-col' : 'flex-wrap items-center')}>
      <span id={id} className={cn('text-label text-text-secondary', hideLabel && 'sr-only')}>
        {label}
      </span>
      <BaseRadioGroup
        aria-labelledby={id}
        value={value}
        onValueChange={(next) => onChange(next as T)}
        className={cn('flex gap-x-4', stacked ? 'flex-col gap-y-1' : 'flex-wrap')}
      >
        {options.map((option) => (
          <label
            key={option.value}
            className="flex min-h-9 items-center gap-2 text-body wrap-anywhere select-none has-data-disabled:text-text-disabled controller:min-h-12"
          >
            <Radio.Root
              value={option.value}
              disabled={option.disabled}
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
