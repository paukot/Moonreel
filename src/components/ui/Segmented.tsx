// SPDX-License-Identifier: GPL-3.0-or-later
import { Radio } from '@base-ui/react/radio';
import { RadioGroup } from '@base-ui/react/radio-group';
import { useId, useLayoutEffect, useRef, useState } from 'react';
import { cn } from './cn';
import { glide, segment } from './segment';

/** Where the chosen one stands in the track, for the sign under it. */
function useChosenPlace(value: string) {
  const track = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState<{ width: number; height: number; translate: string }>();
  useLayoutEffect(() => {
    const box = track.current;
    if (!box) return undefined;
    const look = () => {
      const chosen = box.querySelector<HTMLElement>('[data-checked]');
      setPlace(
        chosen
          ? {
              width: chosen.offsetWidth,
              height: chosen.offsetHeight,
              translate: `${chosen.offsetLeft}px ${chosen.offsetTop}px`,
            }
          : undefined,
      );
    };
    look();
    const observer = new ResizeObserver(look);
    observer.observe(box);
    return () => observer.disconnect();
  }, [value]);
  return { track, place };
}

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
  const { track, place } = useChosenPlace(value);
  return (
    <div className="flex flex-wrap items-center gap-x-4">
      <span id={id} className={cn('text-label text-text-secondary', hideLabel && 'sr-only')}>
        {label}
      </span>
      <RadioGroup
        ref={track}
        aria-labelledby={id}
        value={value}
        onValueChange={(next) => onChange(next as T)}
        className={segment.track}
      >
        {options.map((option) => (
          <Radio.Root
            key={option.value}
            value={option.value}
            className={cn(segment.choice, 'data-checked:bg-transparent data-checked:text-accent')}
          >
            {option.label}
          </Radio.Root>
        ))}
        {place && <span aria-hidden="true" className={cn(glide, segment.sign)} style={place} />}
      </RadioGroup>
    </div>
  );
}
