// SPDX-License-Identifier: GPL-3.0-or-later
// The tags of AniList, of which there are hundreds: a category is opened, or a name looked for.
import { ChevronDown, Search } from 'lucide-react';
import { useId, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { TagFilter } from '../../api/bindings/TagFilter';
import { cn } from '../../components/ui/cn';
import { ChipGroup } from '../../components/ui/Chip';
import { Input } from '../../components/ui/Input';

/** As many as are drawn of what was looked for. */
const MOST = 40;

export function Tags({
  all,
  value,
  onChange,
}: {
  all: readonly TagFilter[];
  value: readonly string[];
  onChange: (value: string[]) => void;
}) {
  const { t } = useTranslation('browse');
  const [text, setText] = useState('');
  const [open, setOpen] = useState<string>();
  const wanted = text.trim().toLowerCase();
  const found = all.filter(({ name }) => name.toLowerCase().includes(wanted)).slice(0, MOST);
  const categories = new Map<string, TagFilter[]>();
  for (const tag of all) {
    const category = tag.category ?? '';
    categories.set(category, [...(categories.get(category) ?? []), tag]);
  }

  /** A group knows only the tags in it, and the others stay as they are. */
  const chips = (label: string, tags: readonly TagFilter[], hideLabel?: boolean) => {
    const names = tags.map(({ name }) => name);
    return (
      <ChipGroup
        label={label}
        hideLabel={hideLabel}
        multiple
        options={names.map((name) => ({ value: name, label: name }))}
        value={value.filter((name) => names.includes(name))}
        onChange={(next) => onChange([...value.filter((name) => !names.includes(name)), ...next])}
      />
    );
  };

  return (
    <section className="flex flex-col gap-2">
      <h3 className="text-label text-text-secondary">{t('tags')}</h3>
      <Input
        type="search"
        label={t('find_tag')}
        hideLabel
        icon={<Search />}
        placeholder={t('find_tag')}
        autoComplete="off"
        value={text}
        onValueChange={setText}
      />
      {/* AniList's words, which are English. */}
      <div lang="en" className="flex flex-col gap-1">
        {!wanted &&
          [...categories].map(([category, tags]) => (
            <Category
              key={category}
              // "Theme-Slice of Life" is one of the themes.
              name={category.replace('-', ': ') || t('other_tags')}
              open={open === category}
              onToggle={() => setOpen(open === category ? undefined : category)}
              set={tags.filter(({ name }) => value.includes(name)).length}
            >
              {chips(category, tags, true)}
            </Category>
          ))}
        {wanted && found.length > 0 && chips(t('tags'), found, true)}
      </div>
      <p role="status" className="text-text-secondary empty:hidden">
        {wanted && found.length === 0 ? t('no_tag', { text: text.trim() }) : ''}
      </p>
    </section>
  );
}

function Category({
  name,
  open,
  onToggle,
  set,
  children,
}: {
  name: string;
  open: boolean;
  onToggle: () => void;
  set: number;
  children: ReactNode;
}) {
  const { t } = useTranslation(['browse', 'common']);
  const id = useId();
  return (
    <>
      <button
        type="button"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onClick={onToggle}
        className="flex min-h-9 items-center justify-between gap-2 rounded-sm px-3 py-1.5 text-start hover:bg-surface-3 controller:min-h-12"
      >
        <span className="min-w-0">{set > 0 ? t('common:choice.chosen', { name, number: set }) : name}</span>
        <ChevronDown className={cn('shrink-0 text-text-muted', open && 'rotate-180')} />
      </button>
      {open && (
        <div id={id} className="px-3 pb-2">
          {children}
        </div>
      )}
    </>
  );
}
