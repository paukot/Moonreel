// SPDX-License-Identifier: GPL-3.0-or-later
import { Radio } from '@base-ui/react/radio';
import { RadioGroup } from '@base-ui/react/radio-group';
import { useId } from 'react';
import { cn } from './cn';
import { segment } from './segment';

/** One of two or three short choices, side by side. For a longer list there is `Select`. */
export function Segmented<T extends string>({
  label,
  hideLabel,
  options,
  value,
  onChange,
}: {
  label: string;
  /** For a switch whose purpose is plain from its choices. */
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
      <RadioGroup
        aria-labelledby={id}
        value={value}
        onValueChange={(next) => onChange(next as T)}
        className={segment.track}
      >
        {options.map((option) => (
          <Radio.Root
            key={option.value}
            value={option.value}
            className={cn(
              segment.choice,
              // The ring, not only the colour, says which one is chosen.
              'data-checked:bg-accent-subtle data-checked:text-accent data-checked:inset-ring data-checked:inset-ring-accent',
            )}
          >
            {option.label}
          </Radio.Root>
        ))}
      </RadioGroup>
    </div>
  );
}
