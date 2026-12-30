// SPDX-License-Identifier: GPL-3.0-or-later
import { Button as BaseButton } from '@base-ui/react/button';
import { Toggle } from '@base-ui/react/toggle';
import { ToggleGroup } from '@base-ui/react/toggle-group';
import { Check, X } from 'lucide-react';
import { useId } from 'react';
import { cn } from './cn';

const chip =
  'relative inline-flex min-h-9 max-w-full items-center rounded-md py-1.5 text-start text-label wrap-anywhere select-none controller:min-h-12 transition-[scale] duration-(--duration-fast) ease-standard active:scale-(--scale-press)';

export interface ChipGroupProps<T extends string> {
  label: string;
  /** For a group whose purpose is plain from its choices. */
  hideLabel?: boolean;
  options: readonly { value: T; label: string; disabled?: boolean }[];
  /** What is selected: nothing, one, or with `multiple` any number. */
  value: readonly T[];
  onChange: (value: T[]) => void;
  /** Several can be selected at once. Otherwise selecting one lets go of the other. */
  multiple?: boolean;
}

/**
 * Choices that narrow what is shown, any of which can be off. Where one always holds there is
 * `Segmented`. It is one stop for the Tab key, and the arrow keys move inside it.
 */
export function ChipGroup<T extends string>({
  label,
  hideLabel,
  options,
  value,
  onChange,
  multiple,
}: ChipGroupProps<T>) {
  const id = useId();
  return (
    <div className="flex flex-col gap-2">
      <span id={id} className={cn('text-label text-text-secondary', hideLabel && 'sr-only')}>
        {label}
      </span>
      <ToggleGroup
        aria-labelledby={id}
        multiple={multiple}
        value={value}
        onValueChange={(next) => onChange(next)}
        className="flex flex-wrap gap-2"
      >
        {options.map((option) => (
          <Toggle
            key={option.value}
            value={option.value}
            disabled={option.disabled}
            className={cn(
              chip,
              'group border border-control-border bg-surface-1 px-6 text-text-secondary hover:bg-surface-3 hover:text-text',
              'data-pressed:border-accent data-pressed:bg-accent-subtle data-pressed:text-accent',
              'data-disabled:pointer-events-none data-disabled:border-border data-disabled:text-text-disabled',
            )}
          >
            {/* In the padding, so that no chip moves when one is selected. */}
            <Check className="absolute start-1.5 size-4 opacity-0 group-data-pressed:opacity-100" />
            {option.label}
          </Toggle>
        ))}
      </ToggleGroup>
    </div>
  );
}

/** Something that is set, such as a filter: pressing it takes it away. */
export function RemovableChip({
  children,
  removeLabel,
  onRemove,
}: {
  children: string;
  /** What a press does, for a screen reader: "Remove the filter Action". */
  removeLabel: string;
  onRemove: () => void;
}) {
  return (
    <BaseButton
      aria-label={removeLabel}
      onClick={onRemove}
      className={cn(chip, 'gap-2 bg-surface-3 ps-4 pe-3 text-text hover:bg-selected')}
    >
      {children}
      <X className="size-4 text-text-muted" />
    </BaseButton>
  );
}
