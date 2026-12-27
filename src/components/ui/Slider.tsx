// SPDX-License-Identifier: GPL-3.0-or-later
import { Slider as BaseSlider } from '@base-ui/react/slider';
import type { BaseUIEvent } from '@base-ui/react/types';
import { useId, useState } from 'react';
import { cn } from './cn';

export interface SliderProps {
  /** The accessible name. */
  label: string;
  value: number;
  /** 0 unless said. */
  min?: number;
  max: number;
  /** What an arrow key moves by, and a drag stops at. 1 unless said. */
  step?: number;
  /** The IDs of what says more of it. */
  describedBy?: string;
  id?: string;
  /** What a screen reader says for a value, where the number alone does not do. */
  valueText?: (value: number) => string;
  /** For a seek bar: how far it is loaded, from 0 to `max`. */
  buffered?: number;
  /** For a seek bar: stretches of it that stand out, each with what a screen reader says of it. */
  marks?: { start: number; end: number; label: string }[];
  /**
   * Once a drag or a key press is over. Until then the thumb moves and nothing is asked. After
   * it, the thumb stays at what was asked for until `value` moves.
   */
  onCommit: (value: number) => void;
  /** As the thumb moves, for what is written beside it. */
  onChange?: (value: number) => void;
  disabled?: boolean;
  className?: string;
}

export function Slider(props: SliderProps) {
  const { label, value, min = 0, max, step, valueText, buffered, marks = [], onCommit, onChange } = props;
  const { disabled, className, describedBy, id } = props;
  const description = useId();
  const share = (of: number) => `${Math.min(Math.max((of - min) / (max - min), 0), 1) * 100}%`;
  // Shown in place of `value`: a drag, then what was asked for while the answer is on its way.
  const [own, setOwn] = useState<{ to: number; from?: number }>();
  // Said during the render, so that the old value is not drawn once more.
  if (own?.from !== undefined && own.from !== value) setOwn(undefined);

  return (
    <BaseSlider.Root
      value={own?.to ?? value}
      id={id}
      min={min}
      max={max}
      step={step}
      disabled={disabled}
      onValueChange={(next) => {
        setOwn({ to: next as number });
        onChange?.(next as number);
      }}
      onValueCommitted={(next) => {
        setOwn({ to: next as number, from: value });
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
              style={{ width: share(buffered) }}
            />
          )}
          <BaseSlider.Indicator className="rounded-full bg-accent" />
          {/* Over what was played, and taller than the track: the hue alone would not tell them
              from it. */}
          {max > 0 &&
            marks.map(({ start, end }) => (
              <span
                key={start}
                aria-hidden="true"
                data-mark=""
                className="absolute -inset-y-0.5 bg-info"
                style={{ insetInlineStart: share(start), width: share(end - start) }}
              />
            ))}
          <BaseSlider.Thumb
            getAriaLabel={() => label}
            getAriaValueText={valueText ? (_, now) => valueText(now) : undefined}
            aria-describedby={marks.length > 0 ? description : describedBy}
            // Alt and the arrows go through the history (docs/14): the thumb lets them pass.
            onKeyDown={(event) => {
              // Base UI hands its own event here, which the prop's type does not say.
              if (event.altKey) (event as BaseUIEvent<typeof event>).preventBaseUIHandler();
            }}
            className="size-3 rounded-full bg-accent has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-focus"
          />
        </BaseSlider.Track>
      </BaseSlider.Control>
      {marks.length > 0 && (
        <span id={description} hidden>
          {marks.map((mark) => mark.label).join(' ')}
        </span>
      )}
    </BaseSlider.Root>
  );
}
