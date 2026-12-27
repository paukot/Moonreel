// SPDX-License-Identifier: GPL-3.0-or-later
// A list of arguments, one field for each: what is in a field is one argument, whatever it
// holds. The list is written when the focus leaves it, on Enter and when a field is removed.
import { Plus, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { SettingRow } from '../../components/SettingRow';
import { Button } from '../../components/ui/Button';
import { IconButton } from '../../components/ui/IconButton';
import { Input } from '../../components/ui/Input';
import { useFocusAfter } from '../../components/useHeldFocus';
import { useDraft } from './useDraft';
import { useSetting } from './useSetting';

export function ArgumentsRow({
  setting,
  label,
  help,
  refusal,
  add,
  field,
  remove,
  written,
}: {
  setting: 'players.mpv_extra_args' | 'players.custom_command';
  label: string;
  help: string;
  refusal: string;
  add: string;
  /** What the field of an entry is called, from 0. */
  field: (index: number) => string;
  remove: (index: number) => string;
  /** What is stored of the fields: an empty one that was left is no argument. */
  written: (fields: string[]) => string[];
}) {
  const { value, write, error, forget } = useSetting(setting, refusal);
  const { draft, type, commit, leave } = useDraft<string[]>((fields, drop) => {
    const entries = written(fields);
    // A refused list goes back to what is stored, also where the focus stays in the group.
    if (JSON.stringify(entries) !== JSON.stringify(value)) write(entries, { onError: () => drop() });
  });
  const fields = draft ?? value;
  const box = useRef<HTMLDivElement>(null);
  const addButton = useRef<HTMLButtonElement>(null);
  // Where the focus goes once the fields have changed.
  const [focusAt, setFocusAt] = useState<{ index: number }>();
  useEffect(() => {
    if (!focusAt) return;
    const inputs = box.current?.querySelectorAll('input');
    (inputs?.[focusAt.index] ?? addButton.current)?.focus();
  }, [focusAt]);
  // A refused list takes its fields with it. Fields go from the end, so the last one is nearest.
  const holding = useFocusAfter(() => [...(box.current?.querySelectorAll('input') ?? [])].at(-1) ?? addButton.current);

  return (
    <SettingRow label={label} help={help} error={error} stacked>
      {(tied) => (
        <div
          ref={box}
          role="group"
          aria-labelledby={tied['aria-labelledby']}
          aria-describedby={tied['aria-describedby']}
          className="flex flex-col items-start gap-2"
          onFocus={holding.onFocus}
          onBlur={(event) => {
            holding.onBlur(event);
            if (!event.currentTarget.contains(event.relatedTarget)) leave(event);
          }}
        >
          {fields.map((entry, index) => (
            // The fields have no identity but their place.
            <div key={index} className="flex w-full items-center gap-2">
              <Input
                id={index === 0 ? tied.id : undefined}
                label={field(index)}
                hideLabel
                aria-invalid={error !== undefined || undefined}
                value={entry}
                onValueChange={(next) => {
                  forget();
                  type(fields.map((other, at) => (at === index ? next : other)));
                }}
                onKeyDown={(event) => {
                  if (event.key !== 'Enter' || event.nativeEvent.isComposing) return;
                  // The key stops here: a refusal may move the focus to a button, which it
                  // would press.
                  event.preventDefault();
                  commit();
                }}
                autoComplete="off"
                spellCheck={false}
                className="min-w-0 flex-1"
              />
              <IconButton
                label={remove(index)}
                icon={<X />}
                onClick={() => {
                  forget();
                  type(fields.filter((_, at) => at !== index));
                  commit();
                  setFocusAt({ index: Math.min(index, fields.length - 2) });
                }}
              />
            </div>
          ))}
          <Button
            ref={addButton}
            variant="ghost"
            icon={<Plus />}
            onClick={() => {
              forget();
              type([...fields, '']);
              setFocusAt({ index: fields.length });
            }}
          >
            {add}
          </Button>
        </div>
      )}
    </SettingRow>
  );
}
