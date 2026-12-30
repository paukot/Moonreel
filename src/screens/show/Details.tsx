// SPDX-License-Identifier: GPL-3.0-or-later
// Everything AniList says of a show in words and numbers (docs/02, Show page).
import { ChevronDown, ExternalLink, FolderOpen } from 'lucide-react';
import { useId, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from 'react-router';
import type { LocalMediaFile } from '../../api/bindings/LocalMediaFile';
import type { Ranking } from '../../api/bindings/Ranking';
import type { ShowInfo } from '../../api/bindings/ShowInfo';
import type { ShowTag } from '../../api/bindings/ShowTag';
import type { StudioEntry } from '../../api/bindings/StudioEntry';
import { commands } from '../../api/commands';
import { openLinkOf } from '../../app/openPage';
import { Button } from '../../components/ui/Button';
import { cn } from '../../components/ui/cn';
import { StatBar } from '../../components/ui/StatBar';
import { Tooltip } from '../../components/ui/Tooltip';
import { studioPath } from '../../features/catalog/people';
import { browsePath } from '../../features/browse/filters';
import { fileTags } from '../../features/local/files';
import { ANILIST_LISTS, FORMATS, genreName, SEASONS, SOURCES, STATUSES, titleLang } from '../../features/show/facts';
import { useMalNumbers } from '../../features/trackers/mal';
import { Following } from './Following';
import { Part } from './Part';

export function Details({ info, files }: { info: ShowInfo; files: readonly LocalMediaFile[] }) {
  const { t, i18n } = useTranslation(['show', 'common']);
  const number = new Intl.NumberFormat(i18n.language);
  const most = (amounts: readonly { amount: number }[]) => Math.max(...amounts.map(({ amount }) => amount));
  const { score_distribution: scores, status_distribution: statuses } = info;
  return (
    <div className="grid grid-cols-1 items-start gap-8 @md:grid-cols-[minmax(0,1fr)_--spacing(88)]">
      <FactList info={info} files={files} className="@md:order-last" />
      <div className="flex min-w-0 flex-col gap-8">
        {info.synopsis && (
          <Part title={t('synopsis')}>
            {/* AniList writes it in English. */}
            <p lang="en" className="max-w-prose text-body-lg wrap-anywhere whitespace-pre-line">
              {info.synopsis}
            </p>
          </Part>
        )}
        {info.rankings.length > 0 && <Rankings rankings={info.rankings} />}
        {(scores.length > 0 || statuses.length > 0) && (
          <div className="grid grid-cols-1 gap-8 @sm:grid-cols-2">
            {scores.length > 0 && (
              <Part title={t('scores')}>
                <Bars>
                  {[...scores].reverse().map(({ score, amount }) => (
                    <StatBar
                      key={score}
                      label={number.format(score / 10)}
                      value={amount}
                      max={most(scores)}
                      text={t('people', { count: amount })}
                    />
                  ))}
                </Bars>
              </Part>
            )}
            {statuses.length > 0 && (
              <Part title={t('on_lists')}>
                <Bars>
                  {statuses.map(({ status, amount }) => {
                    const name = ANILIST_LISTS[status as keyof typeof ANILIST_LISTS];
                    return (
                      name && (
                        <StatBar
                          key={status}
                          label={t(name)}
                          value={amount}
                          max={most(statuses)}
                          text={t('people', { count: amount })}
                        />
                      )
                    );
                  })}
                </Bars>
              </Part>
            )}
          </div>
        )}
        <Following show={info.anilist_id} />
        {info.tags.length > 0 && <Tags tags={info.tags} />}
        {info.external_links.length > 0 && (
          <Part title={t('links')}>
            <ul className="flex flex-wrap gap-2">
              {info.external_links.map(({ url, site, language }) => (
                <li key={url} className="flex max-w-full">
                  <Button icon={<ExternalLink />} onClick={() => openLinkOf(info.anilist_id, url)}>
                    {site}
                    {language && <span className="font-normal text-text-secondary">{language}</span>}
                  </Button>
                </li>
              ))}
            </ul>
          </Part>
        )}
      </div>
    </div>
  );
}

const Bars = ({ children }: { children: ReactNode }) => <div className="flex flex-col gap-3">{children}</div>;

const PLACES = {
  RATED: { ever: 'ranking.rated.ever', year: 'ranking.rated.year', season: 'ranking.rated.season' },
  POPULAR: { ever: 'ranking.popular.ever', year: 'ranking.popular.year', season: 'ranking.popular.season' },
} as const;

function Rankings({ rankings }: { rankings: readonly Ranking[] }) {
  const { t } = useTranslation(['show', 'common']);
  const placed = rankings.flatMap(({ rank, kind, format, year, season, all_time }) => {
    const names = PLACES[kind as keyof typeof PLACES];
    if (!names) return [];
    const seasonName = SEASONS[season as keyof typeof SEASONS];
    const formatName = FORMATS[format as keyof typeof FORMATS];
    const said =
      all_time || year === null
        ? t(names.ever)
        : seasonName
          ? t(names.season, { season: t(seasonName), year })
          : t(names.year, { year });
    return [{ key: `${kind} ${year} ${season}`, rank, said, format: formatName && t(formatName) }];
  });
  if (placed.length === 0) return null;
  return (
    <Part title={t('ranking.title')}>
      <ul className="grid grid-cols-1 gap-3 @sm:grid-cols-2">
        {placed.map(({ key, rank, said, format }) => (
          <li key={key} className="flex items-baseline gap-3 rounded-lg bg-surface-2 px-4 py-3">
            <span className="text-title">{t('ranking.place', { rank })}</span>
            <span className="min-w-0">
              {said} {format && <span className="ms-1 text-text-muted">{format}</span>}
            </span>
          </li>
        ))}
      </ul>
    </Part>
  );
}

const chip =
  'inline-flex min-h-9 max-w-full items-center gap-2 rounded-full bg-surface-3 px-4 py-1.5 text-label wrap-anywhere text-text hover:bg-selected controller:min-h-12';

function Tags({ tags }: { tags: readonly ShowTag[] }) {
  const { t } = useTranslation(['show', 'common']);
  const [spoilers, setSpoilers] = useState(false);
  const hidden = tags.filter(({ is_spoiler }) => is_spoiler).length;
  return (
    <Part title={t('meta.tags')}>
      <ul className="flex flex-wrap gap-2">
        {tags
          .filter(({ is_spoiler }) => spoilers || !is_spoiler)
          .map(({ name, rank, is_spoiler }) => (
            <li key={name} className="flex max-w-full">
              <Link to={browsePath({ tags: [name] })} className={chip}>
                {/* AniList has them in English. */}
                <span lang="en">{name}</span>
                {is_spoiler && <span className="text-caption text-accent">{t('meta.spoiler')}</span>}
                {rank !== null && (
                  <span className="text-caption text-text-secondary">{t('meta.tag_rank', { rank })}</span>
                )}
              </Link>
            </li>
          ))}
      </ul>
      {hidden > 0 && (
        <Button variant="ghost" className="w-fit" aria-expanded={spoilers} onClick={() => setSpoilers(!spoilers)}>
          {spoilers ? t('meta.hide_spoilers') : t('meta.show_spoilers', { count: hidden })}
        </Button>
      )}
    </Part>
  );
}

/** A date of AniList, which may be a year or a month only. */
function dateOf(iso: string | null, language: string): string | null {
  const [year, month, day] = (iso ?? '').split('-').map(Number);
  if (!year) return null;
  return new Intl.DateTimeFormat(language, {
    year: 'numeric',
    month: month ? 'short' : undefined,
    day: day ? 'numeric' : undefined,
    timeZone: 'UTC',
  }).format(new Date(Date.UTC(year, (month || 1) - 1, day || 1)));
}

function Studios({ studios }: { studios: readonly StudioEntry[] }) {
  return (
    <span className="flex flex-wrap gap-x-3">
      {studios.map(({ id, name }) =>
        id === null ? (
          <span key={name}>{name}</span>
        ) : (
          <Link key={name} to={studioPath(id)} className="text-accent hover:underline">
            {name}
          </Link>
        ),
      )}
    </span>
  );
}

/** Beside the rest where there is room for it. Else before it and folded. */
function FactList({ info, files, className }: { info: ShowInfo; files: readonly LocalMediaFile[]; className: string }) {
  const { t, i18n } = useTranslation(['show', 'local']);
  const [open, setOpen] = useState(false);
  const list = useId();
  const number = new Intl.NumberFormat(i18n.language);
  const format = FORMATS[info.format as keyof typeof FORMATS];
  const status = STATUSES[info.status as keyof typeof STATUSES];
  const season = SEASONS[info.season as keyof typeof SEASONS];
  const source = SOURCES[info.source as keyof typeof SOURCES];
  const file = files[0];
  const tags = file ? fileTags(file) : [];

  const onMal = useMalNumbers(info.anilist_id);
  const score = onMal?.mean && new Intl.NumberFormat(i18n.language, { minimumFractionDigits: 2 }).format(onMal.mean);

  const rows: [label: string, value: ReactNode, lang?: string][] = [
    [t('meta.format'), format && t(format)],
    [t('meta.episodes'), info.episodes_total !== null && number.format(info.episodes_total)],
    [t('meta.duration'), info.duration_min !== null && t('minutes', { number: info.duration_min })],
    [t('meta.status'), status && t(status)],
    [t('meta.start_date'), dateOf(info.start_date, i18n.language)],
    [t('meta.end_date'), dateOf(info.end_date, i18n.language)],
    [t('meta.season'), season && [t(season), info.season_year].filter(Boolean).join(' ')],
    [t('meta.studios'), info.studios.length > 0 && <Studios studios={info.studios} />],
    [t('meta.producers'), info.producers.length > 0 && <Studios studios={info.producers} />],
    [t('meta.source'), source && t(source)],
    [
      t('genres'),
      info.genres.length > 0 && (
        <span className="flex flex-wrap gap-x-3">
          {info.genres.map((genre) => (
            <Link key={genre} to={browsePath({ genres: [genre] })} className="text-accent hover:underline">
              {genreName(genre)}
            </Link>
          ))}
        </span>
      ),
    ],
    [t('meta.popularity'), info.popularity !== null && number.format(info.popularity)],
    [t('meta.favorites'), info.favourites !== null && number.format(info.favourites)],
    [
      t('meta.mal_score'),
      score && (onMal.scored === null ? score : t('meta.mal_scored', { score, count: onMal.scored })),
    ],
    [t('meta.mal_rank'), onMal?.rank && t('ranking.place', { rank: number.format(onMal.rank) })],
    [t('meta.mal_popularity'), onMal?.popularity && t('ranking.place', { rank: number.format(onMal.popularity) })],
    [t('meta.romaji'), info.title_romaji],
    [t('meta.english'), info.title_english],
    [t('meta.native'), info.title_native, titleLang(info.title_native ?? '')],
    [t('meta.hashtag'), info.hashtag],
    [t('meta.local_files'), tags.length > 0 && tags.join(', ')],
  ];

  return (
    <aside aria-label={t('meta.facts')} className={cn('flex min-w-0 flex-col gap-3', className)}>
      <Button
        className="w-fit @md:hidden"
        aria-expanded={open}
        aria-controls={list}
        onClick={() => setOpen(!open)}
        icon={<ChevronDown className={cn('transition-transform duration-(--duration-fast)', open && 'rotate-180')} />}
      >
        {t('meta.facts')}
      </Button>
      <div id={list} className={cn('flex-col gap-4 rounded-lg bg-surface-2 p-4 @md:flex', open ? 'flex' : 'hidden')}>
        <dl className="flex flex-col gap-3">
          {rows.map(
            ([label, value, lang]) =>
              value && (
                <div key={label} className="flex flex-col gap-0.5">
                  <dt className="text-caption text-text-secondary">{label}</dt>
                  <dd lang={lang} className="wrap-anywhere">
                    {value}
                  </dd>
                </div>
              ),
          )}
        </dl>
        {file && (
          <Tooltip label={file.path}>
            <Button className="w-fit" icon={<FolderOpen />} onClick={() => void commands.local_reveal_file(file.id)}>
              {t('local:show.reveal_folder')}
            </Button>
          </Tooltip>
        )}
      </div>
    </aside>
  );
}
