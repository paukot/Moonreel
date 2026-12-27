// SPDX-License-Identifier: GPL-3.0-or-later
import { Autocomplete } from '@base-ui/react/autocomplete';
import { History, Search } from 'lucide-react';
import { useState } from 'react';

/**
 * The search field with what was searched before under it. Enter submits the form it is in,
 * unless a suggestion is highlighted.
 */
export function SearchField({
  id,
  label,
  placeholder,
  value,
  onValueChange,
  suggestions,
  suggestionsLabel,
  onPick,
}: {
  id: string;
  label: string;
  placeholder: string;
  value: string;
  onValueChange: (value: string) => void;
  suggestions: readonly string[];
  suggestionsLabel: string;
  onPick: (suggestion: string) => void;
}) {
  const [open, setOpen] = useState(false);
  // Base UI keeps an empty list shut and then says nothing more of it, so the wish to open
  // one is not noted: the list would open by itself once there is something in it.
  const wish = (next: boolean) => setOpen(next && suggestions.length > 0);

  return (
    <Autocomplete.Root
      items={suggestions}
      // What was searched is offered whole, whatever the field holds.
      filter={null}
      value={value}
      onValueChange={(next, details) => {
        // Escape leaves a text field (docs/14). Base UI would empty it on the way.
        if (details.reason === 'escape-key') details.cancel();
        else onValueChange(next);
      }}
      open={open && suggestions.length > 0}
      onOpenChange={wish}
    >
      <span className="relative flex items-center text-text-muted">
        <Search className="pointer-events-none absolute start-3" />
        <Autocomplete.Input
          id={id}
          type="search"
          aria-label={label}
          placeholder={placeholder}
          autoComplete="off"
          onFocus={() => wish(true)}
          onClick={() => wish(true)}
          className="h-9 w-full rounded-full border border-control-border bg-surface-1 ps-10 pe-4 text-body text-text placeholder:text-text-muted hover:border-text-muted controller:h-12"
        />
      </span>
      <Autocomplete.Portal>
        <Autocomplete.Positioner sideOffset={4} align="start">
          <Autocomplete.Popup className="max-h-(--available-height) w-(--anchor-width) min-w-80 overflow-y-auto rounded-lg bg-surface-4 p-1 shadow-raised light:border light:border-border">
            <p aria-hidden="true" className="px-3 py-1 text-caption text-text-muted">
              {suggestionsLabel}
            </p>
            <Autocomplete.List aria-label={suggestionsLabel}>
              {(suggestion: string) => (
                <Autocomplete.Item
                  key={suggestion}
                  value={suggestion}
                  onClick={() => onPick(suggestion)}
                  className="flex min-h-9 cursor-default items-center gap-2 rounded-md px-3 py-1.5 text-body wrap-anywhere text-text select-none data-highlighted:bg-selected controller:min-h-12"
                >
                  <History className="shrink-0 text-text-muted" />
                  <span className="min-w-0">{suggestion}</span>
                </Autocomplete.Item>
              )}
            </Autocomplete.List>
          </Autocomplete.Popup>
        </Autocomplete.Positioner>
      </Autocomplete.Portal>
    </Autocomplete.Root>
  );
}
