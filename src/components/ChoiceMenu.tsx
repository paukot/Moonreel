// SPDX-License-Identifier: GPL-3.0-or-later
// The filters of a list, each a button that says what it is set to.
import { ChevronDown } from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from './ui/Button';
import { Menu, MenuCheckboxItem, MenuRadioGroup, MenuRadioItem } from './ui/Menu';

interface Option {
  value: string;
  label: string;
}

/** A button that says what is chosen, and the menu to choose from. */
export function ChoiceMenu({ words, children }: { words: string; children: ReactNode }) {
  return (
    <Menu
      trigger={
        <Button>
          {words}
          <ChevronDown />
        </Button>
      }
    >
      {children}
    </Menu>
  );
}

/** Any number of them, all of which hold. The menu stays open. */
export function SeveralOf({
  name,
  options,
  value,
  onChange,
}: {
  name: string;
  options: readonly Option[];
  value: readonly string[];
  onChange: (value: string[]) => void;
}) {
  const { t } = useTranslation('common');
  return (
    <ChoiceMenu words={value.length > 0 ? t('choice.chosen', { name, number: value.length }) : name}>
      {options.map((option) => (
        <MenuCheckboxItem
          key={option.value}
          checked={value.includes(option.value)}
          onCheckedChange={(on) =>
            onChange(on ? [...value, option.value] : value.filter((one) => one !== option.value))
          }
        >
          {option.label}
        </MenuCheckboxItem>
      ))}
    </ChoiceMenu>
  );
}

/** One of them, or none. */
export function OneOf({
  name,
  options,
  value,
  onChange,
}: {
  name: string;
  options: readonly Option[];
  value: string | null;
  onChange: (value: string | null) => void;
}) {
  const { t } = useTranslation('common');
  const chosen = options.find((option) => option.value === value)?.label ?? value;
  return (
    <ChoiceMenu words={chosen === null ? name : t('choice.set', { name, value: chosen })}>
      <MenuRadioGroup
        aria-label={name}
        value={value ?? ''}
        onValueChange={(next) => onChange((next as string) || null)}
      >
        <MenuRadioItem value="">{t('choice.any')}</MenuRadioItem>
        {options.map((option) => (
          <MenuRadioItem key={option.value} value={option.value}>
            {option.label}
          </MenuRadioItem>
        ))}
      </MenuRadioGroup>
    </ChoiceMenu>
  );
}
