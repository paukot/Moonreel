// SPDX-License-Identifier: GPL-3.0-or-later
// All the filters of Browse (docs/02, Browse). Each acts at once.
import type { ReactElement } from 'react';
import { useTranslation } from 'react-i18next';
import { LoadError } from '../../components/LoadError';
import { useHeldError } from '../../components/useHeldError';
import { Button } from '../../components/ui/Button';
import { Checkbox } from '../../components/ui/Checkbox';
import { ChipGroup } from '../../components/ui/Chip';
import { Drawer } from '../../components/ui/Drawer';
import { Segmented } from '../../components/ui/Segmented';
import { Select } from '../../components/ui/Select';
import { RangeSlider } from '../../components/ui/Slider';
import { COUNTRIES, SCALES, type Range } from '../../features/browse/filters';
import { useGenresAndTags } from '../../features/browse/results';
import { COUNTRY_NAMES, SCALE_KEYS, useFilterWords, type Scale } from '../../features/browse/words';
import { FORMATS, genreName, SEASONS, SOURCES, STATUSES } from '../../features/show/facts';
import type { FilterProps } from './FilterBar';
import { Tags } from './Tags';
import { years } from './years';

const keysOf = <W extends object>(words: W) => Object.keys(words) as (keyof W & string)[];

export function FilterDrawer({ filters, onChange, onClear, genres, trigger }: FilterProps & { trigger: ReactElement }) {
  const { t } = useTranslation(['browse', 'show', 'common']);
  const known = useGenresAndTags();
  const error = useHeldError(known);
  const choices = <W extends Record<string, string>>(words: W, say: (key: W[keyof W]) => string) =>
    keysOf(words).map((value) => ({ value: value as string, label: say(words[value]) }));

  return (
    <Drawer trigger={trigger} title={t('filters')} actions={<Button onClick={onClear}>{t('clear')}</Button>}>
      <div className="flex flex-col gap-2">
        <Checkbox label={t('on_disk')} checked={filters.onDisk} onChange={(onDisk) => onChange({ onDisk })} />
        <Segmented
          label={t('watchlist')}
          options={[
            { value: 'any', label: t('common:choice.any') },
            { value: 'yes', label: t('on_list') },
            { value: 'no', label: t('off_list') },
          ]}
          value={filters.onList === null ? 'any' : filters.onList ? 'yes' : 'no'}
          onChange={(next) => onChange({ onList: next === 'any' ? null : next === 'yes' })}
        />
      </div>
      <ChipGroup
        label={t('genre')}
        multiple
        options={genres.map((genre) => ({ value: genre, label: genreName(genre) }))}
        value={filters.genres}
        onChange={(next) => onChange({ genres: next })}
      />
      <div className="flex flex-col gap-2">
        <span id="filter-year" className="text-label text-text-secondary">
          {t('year')}
        </span>
        <Select
          aria-labelledby="filter-year"
          value={filters.year ?? 0}
          options={[
            { value: 0, label: t('common:choice.any') },
            ...years().map((year) => ({ value: year, label: String(year) })),
          ]}
          onChange={(year) => onChange({ year: year || null })}
        />
      </div>
      <ChipGroup
        label={t('season')}
        options={choices(SEASONS, t)}
        value={filters.season ? [filters.season] : []}
        onChange={([season]) => onChange({ season: season ?? null })}
      />
      <ChipGroup
        label={t('format')}
        multiple
        options={choices(FORMATS, t)}
        value={filters.formats}
        onChange={(next) => onChange({ formats: next })}
      />
      <ChipGroup
        label={t('status')}
        multiple
        options={choices(STATUSES, t)}
        value={filters.statuses}
        onChange={(next) => onChange({ statuses: next })}
      />
      <div className="flex flex-col gap-4">
        {SCALE_KEYS.map((scale) => (
          <Stretch key={scale} scale={scale} value={filters[scale]} onChange={(next) => onChange({ [scale]: next })} />
        ))}
      </div>
      <ChipGroup
        label={t('source')}
        multiple
        options={choices(SOURCES, t)}
        value={filters.sources}
        onChange={(next) => onChange({ sources: next })}
      />
      <ChipGroup
        label={t('country')}
        options={COUNTRIES.map((country) => ({ value: country, label: t(COUNTRY_NAMES[country]) }))}
        value={filters.country ? [filters.country] : []}
        onChange={([country]) => onChange({ country: country ?? null })}
      />
      {known.data ? (
        <Tags all={known.data.tags} value={filters.tags} onChange={(tags) => onChange({ tags })} />
      ) : (
        error && <LoadError error={error} busy={known.isFetching} onAction={() => void known.refetch()} />
      )}
    </Drawer>
  );
}

function Stretch({ scale, value, onChange }: { scale: Scale; value: Range; onChange: (value: Range) => void }) {
  const { t } = useTranslation('browse');
  const { range, scaleName } = useFilterWords();
  const { min, max, step } = SCALES[scale];
  const name = scaleName(scale);
  /** A thumb at the end of its scale lets everything beyond it pass. */
  const open = (from: number, to: number): Range => [from <= min ? null : from, to >= max ? null : to];
  return (
    <RangeSlider
      label={name}
      thumbs={[t('lowest', { name }), t('highest', { name })]}
      min={min}
      max={max}
      step={step}
      value={[Math.min(value[0] ?? min, max), Math.min(value[1] ?? max, max)]}
      text={(from, to) => range(scale, open(from, to))}
      onCommit={(from, to) => onChange(open(from, to))}
    />
  );
}
