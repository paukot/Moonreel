// SPDX-License-Identifier: GPL-3.0-or-later
// The parts of a show page. Which one is open is in the address, so that Back from another page
// finds it again. All but the episodes are loaded when they are first opened.
import { lazy, Suspense, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocation, useSearchParams } from 'react-router';
import type { LocalMediaFile } from '../../api/bindings/LocalMediaFile';
import type { ShowInfo } from '../../api/bindings/ShowInfo';
import type { TitleLanguage } from '../../api/bindings/TitleLanguage';
import { Skeleton } from '../../components/ui/Skeleton';
import { Tabs } from '../../components/ui/Tabs';
import { Waiting } from '../../components/Waiting';

const MoreLikeThis = lazy(async () => ({ default: (await import('./ShowGrids')).MoreLikeThis }));
const Related = lazy(async () => ({ default: (await import('./ShowGrids')).Related }));
const Details = lazy(async () => ({ default: (await import('./Details')).Details }));
const CastAndStaff = lazy(async () => ({ default: (await import('./CastAndStaff')).CastAndStaff }));
const Reviews = lazy(async () => ({ default: (await import('./Reviews')).Reviews }));
const Extras = lazy(async () => ({ default: (await import('./Extras')).Extras }));

export function ShowTabs({
  info,
  files,
  language,
  episodes,
  onPlayFile,
}: {
  /** What AniList says. Without it there are the files, and no more. */
  info: ShowInfo | null;
  files: readonly LocalMediaFile[];
  language: TitleLanguage;
  /** The first tab, which is always there. */
  episodes: ReactNode;
  onPlayFile: (file: LocalMediaFile) => void;
}) {
  const { t } = useTranslation(['show', 'local']);
  const [address, setAddress] = useSearchParams();
  const { state } = useLocation();
  const extras = files.filter(({ kind }) => kind === 'extra');

  const parts: { value: string; label: string; body: ReactNode }[] = [
    { value: 'episodes', label: t('episodes'), body: episodes },
  ];
  const add = (value: string, label: string, body: ReactNode) => parts.push({ value, label, body });
  if (info && info.recommendations.length > 0) {
    add(
      'more',
      t('more_like_this'),
      <MoreLikeThis of={info.anilist_id} shows={info.recommendations} language={language} />,
    );
  }
  if (info) add('details', t('meta.title'), <Details info={info} files={files} />);
  if (info && (info.characters.length > 0 || info.staff.length > 0)) {
    add('cast', t('cast_and_staff'), <CastAndStaff info={info} />);
  }
  if (info && info.relations.length > 0) {
    add('related', t('related'), <Related shows={info.relations} language={language} />);
  }
  if (info && info.reviews.length > 0) add('reviews', t('reviews.title'), <Reviews reviews={info.reviews} />);
  if (extras.length > 0) add('extras', t('local:show.extras'), <Extras files={extras} onPlay={onPlayFile} />);

  // What the address names may not be there yet, or not for this show.
  const open = parts.find(({ value }) => value === address.get('tab')) ?? parts[0]!;
  return (
    <Tabs
      label={t('parts')}
      tabs={parts}
      value={open.value}
      onChange={(tab) => {
        const { sameShow } = (state as { sameShow?: string } | null) ?? {};
        // Each choice takes the place of the one before, or Back would go through all of them.
        setAddress(tab === 'episodes' ? {} : { tab }, { replace: true, state: sameShow && { sameShow } });
      }}
    >
      <Suspense
        fallback={
          <Waiting on="computer" wordless>
            <Skeleton className="h-40 w-full rounded-lg" />
          </Waiting>
        }
      >
        <div className="pt-4">{open.body}</div>
      </Suspense>
    </Tabs>
  );
}
