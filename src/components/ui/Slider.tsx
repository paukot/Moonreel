// SPDX-License-Identifier: GPL-3.0-or-later
import { Slider as BaseSlider } from '@base-ui/react/slider';
import { useState } from 'react';
import { cn } from './cn';

export interface SliderProps {
  /** The accessible name. */
  label: string;
  value: number;
  max: number;
  /** What a screen reader says for a value, where the number alone does not do. */
  valueText?: (value: number) => string;
  /** For a seek bar: how far it is loaded, from 0 to `max`. */
  buffered?: number;
  /** Once a drag or a key press is over. Until then the thumb moves and nothing is asked. */
  onCommit: (value: number) => void;
  disabled?: boolean;
  className?: string;
}

export function Slider({ label, value, max, valueText, buffered, onCommit, disabled, className }: SliderProps) {
  const [dragged, setDragged] = useState<number>();

  return (
    <BaseSlider.Root
      value={dragged ?? value}
      max={max}
      disabled={disabled}
      onValueChange={(next) => setDragged(next as number)}
      onValueCommitted={(next) => {
        setDragged(undefined);
        onCommit(next as number);
      }}
      className={cn('min-w-0', className)}
    >
      <BaseSlider.Control className="group flex h-9 w-full items-center px-1.5 controller:h-12">
        <BaseSlider.Track className="relative h-1 w-full rounded-full bg-surface-3 group-hover:h-1.5">
          {buffered !== undefined && max > 0 && (
            <span
              aria-hidden="true"
              className="absolute inset-y-0 start-0 rounded-full bg-text-muted/50"
              style={{ width: `${Math.min(buffered / max, 1) * 100}%` }}
            />
          )}
          <BaseSlider.Indicator className="rounded-full bg-accent" />
          <BaseSlider.Thumb
            getAriaLabel={() => label}
            getAriaValueText={valueText ? (_, now) => valueText(now) : undefined}
            className="size-3 rounded-full bg-accent has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-focus"
          />
        </BaseSlider.Track>
      </BaseSlider.Control>
    </BaseSlider.Root>
  );
}
