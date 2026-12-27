// SPDX-License-Identifier: GPL-3.0-or-later
// A row for one setting, by the kind of its value.
import { useState } from 'react';
import type { Settings } from '../../api/bindings/Settings';
import { SettingRow } from '../../components/SettingRow';
import { Input } from '../../components/ui/Input';
import { Select, type SelectOption } from '../../components/ui/Select';
import { Slider } from '../../components/ui/Slider';
import { Switch } from '../../components/ui/Switch';
import { useDraft } from './useDraft';
import { useSetting } from './useSetting';

/** The keys whose value is a `T`. */
type KeyOf<T> = { [K in keyof Settings]: Settings[K] extends T ? K : never }[keyof Settings];

interface Words {
  label: string;
  help?: string;
}

export function SwitchRow({ setting, label, help }: Words & { setting: KeyOf<boolean> }) {
  const { value, write, error } = useSetting(setting);
  return (
    <SettingRow label={label} help={help} error={error}>
      {(tied) => <Switch {...tied} checked={value} onChange={write} />}
    </SettingRow>
  );
}

export function SelectRow<K extends KeyOf<string | number>>({
  setting,
  label,
  help,
  options,
}: Words & { setting: K; options: readonly SelectOption<Settings[K] & (string | number)>[] }) {
  const { value, write, error } = useSetting(setting);
  return (
    <SettingRow label={label} help={help} error={error}>
      {(tied) => (
        <Select
          {...tied}
          value={value as Settings[K] & (string | number)}
          options={options}
          onChange={(next) => write(next)}
        />
      )}
    </SettingRow>
  );
}

export function SliderRow({
  setting,
  label,
  help,
  min,
  max,
  step,
  format,
}: Words & {
  setting: KeyOf<number>;
  min: number;
  max: number;
  step?: number;
  format: (value: number) => string;
}) {
  const { value, write, error } = useSetting(setting);
  // Under the thumb, while it is dragged.
  const [dragged, setDragged] = useState<number>();
  return (
    <SettingRow label={label} help={help} error={error}>
      {(tied) => (
        <div className="flex w-72 max-w-full shrink-0 items-center gap-3">
          <Slider
            id={tied.id}
            label={label}
            describedBy={tied['aria-describedby']}
            value={value}
            min={min}
            max={max}
            step={step}
            valueText={format}
            onChange={setDragged}
            onCommit={(next) => {
              setDragged(undefined);
              write(next);
            }}
            className="flex-1"
          />
          <span aria-hidden="true" className="min-w-20 text-end text-numeric tabular-nums">
            {format(dragged ?? value)}
          </span>
        </div>
      )}
    </SettingRow>
  );
}

export function TextRow({
  setting,
  label,
  help,
  refusal,
}: Words & {
  setting: KeyOf<string>;
  /** Why the host does not take a value, where its own words say too little. */
  refusal?: string;
}) {
  const { value, write, error, forget } = useSetting(setting);
  const stored = value as string;
  const { draft, type, commit, drop } = useDraft<string>((typed) => {
    if (typed !== stored) write(typed as Settings[typeof setting]);
  });
  const written = () => {
    commit();
    drop();
  };
  return (
    <SettingRow label={label} help={help} error={error && (refusal ?? error)}>
      {(tied) => (
        <Input
          id={tied.id}
          label={label}
          hideLabel
          aria-describedby={tied['aria-describedby']}
          aria-invalid={error !== undefined || undefined}
          value={draft ?? stored}
          onValueChange={(next) => {
            forget();
            type(next);
          }}
          onBlur={written}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && !event.nativeEvent.isComposing) written();
          }}
          autoComplete="off"
          spellCheck={false}
          className="w-56 max-w-full shrink-0"
        />
      )}
    </SettingRow>
  );
}
