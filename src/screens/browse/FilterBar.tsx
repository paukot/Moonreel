// SPDX-License-Identifier: GPL-3.0-or-later
// The filters most used, in one line above the grid (docs/02, Browse). The narrower the window, the
// more of them are only in the drawer, which has them all.
import { Search, SlidersHorizontal } from 'lucide-react';
import { useEffect, useEffectEvent, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ChoiceMenu, OneOf, SeveralOf } from '../../components/ChoiceMenu';
import { Button } from '../../components/ui/Button';
import { Input } from '../../components/ui/Input';
import { MenuRadioGroup, MenuRadioItem } from '../../components/ui/Menu';
import { SORTS, type BrowseFilters, type Sort } from '../../features/browse/filters';
import { SORT_NAMES, useFilterWords } from '../../features/browse/words';
import { useKeepSearch } from '../../features/search/recent';
import { FORMATS, genreName, SEASONS } from '../../features/show/facts';
import { FilterDrawer } from './FilterDrawer';
import { years } from './years';

/** How long the keys have to rest before anything is asked. */
const REST_MS = 300;

export type Change = (change: Partial<BrowseFilters>) => void;

export interface FilterProps {
  filters: BrowseFilters;
  onChange: Change;
  /** As AniList has them. */
  genres: readonly string[];
  onClear: () => void;
}

/** The text of the field, which the address follows once the keys rest. */
function useText({ filters, onChange }: Pick<FilterProps, 'filters' | 'onChange'>) {
  const [text, setText] = useState(filters.text);
  const [followed, setFollowed] = useState(filters.text);
  if (filters.text !== followed) {
    setFollowed(filters.text);
    // A search from elsewhere, or "Clear all". What was typed here is there already, but for its spaces.
    if (filters.text !== text.trim()) setText(filters.text);
  }
  const typed = text.trim();
  const apply = () => {
    if (typed !== filters.text) onChange({ text: typed });
  };
  const rested = useEffectEvent(apply);
  useEffect(() => {
    const timer = setTimeout(() => rested(), REST_MS);
    return () => clearTimeout(timer);
  }, [typed]);
  const keep = useKeepSearch();
  const submit = () => {
    keep(typed);
    apply();
  };
  return { text, setText, submit };
}

export function FilterBar({ set, ...props }: FilterProps & { set: number }) {
  const { t } = useTranslation(['browse', 'show', 'common']);
  const { filters, onChange, genres } = props;
  const { text, setText, submit } = useText(props);
  const names = Object.keys(FORMATS) as (keyof typeof FORMATS)[];

  return (
    <div data-nav-group="row" className="flex flex-wrap items-center gap-2">
      <form
        role="search"
        className="min-w-48 flex-1 @md:max-w-80"
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
      >
        <Input
          type="search"
          label={t('text')}
          hideLabel
          icon={<Search />}
          placeholder={t('text_placeholder')}
          autoComplete="off"
          value={text}
          onValueChange={setText}
        />
      </form>
      <div className="hidden flex-wrap items-center gap-2 @md:flex">
        <SeveralOf
          name={t('genre')}
          options={genres.map((genre) => ({ value: genre, label: genreName(genre) }))}
          value={filters.genres}
          onChange={(next) => onChange({ genres: next })}
        />
        <OneOf
          name={t('year')}
          options={years().map((year) => ({ value: String(year), label: String(year) }))}
          value={filters.year === null ? null : String(filters.year)}
          onChange={(next) => onChange({ year: next === null ? null : Number(next) })}
        />
        <OneOf
          name={t('season')}
          options={(Object.keys(SEASONS) as (keyof typeof SEASONS)[]).map((season) => ({
            value: season,
            label: t(SEASONS[season]),
          }))}
          value={filters.season}
          onChange={(season) => onChange({ season })}
        />
        <SeveralOf
          name={t('format')}
          options={names.map((format) => ({ value: format, label: t(FORMATS[format]) }))}
          value={filters.formats}
          onChange={(next) => onChange({ formats: next })}
        />
      </div>
      <SortMenu {...props} />
      <FilterDrawer
        {...props}
        trigger={
          <Button icon={<SlidersHorizontal />}>
            {set > 0 ? t('common:choice.chosen', { name: t('more_filters'), number: set }) : t('more_filters')}
          </Button>
        }
      />
    </div>
  );
}

const BEST = 'match';

function SortMenu({ filters, onChange }: Pick<FilterProps, 'filters' | 'onChange'>) {
  const { t } = useTranslation(['browse']);
  const { set } = useFilterWords();
  // What holds without a choice: the best match for words, and what is trending without any.
  const usual = filters.text ? BEST : 'trending';
  const sort = filters.sort ?? usual;
  const nameOf = (one: string) => (one === BEST ? t('sorts.match') : t(SORT_NAMES[one as Sort]));
  return (
    <ChoiceMenu words={set(t('sort'), nameOf(sort))}>
      <MenuRadioGroup
        aria-label={t('sort')}
        value={sort}
        onValueChange={(next) => onChange({ sort: next === usual ? null : (next as Sort) })}
      >
        {[...(filters.text ? [BEST] : []), ...SORTS].map((one) => (
          <MenuRadioItem key={one} value={one}>
            {nameOf(one)}
          </MenuRadioItem>
        ))}
      </MenuRadioGroup>
    </ChoiceMenu>
  );
}
