// SPDX-License-Identifier: GPL-3.0-or-later
// What the watch page shows once a session is over that nobody stopped: the next episode, the
// next season or other shows, and the way to rate the one that was seen (docs/02, Player).
import { useQueryClient } from '@tanstack/react-query';
import { ArrowLeft, Play, Star } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { PlayerSnapshot } from '../../api/bindings/PlayerSnapshot';
import { coverOf } from '../../api/images';
import { useSettings } from '../../app/queries';
import { PosterCard } from '../../components/PosterCard';
import { ScoreDatesDialog } from '../../components/ScoreDatesDialog';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Button } from '../../components/ui/Button';
import { IconButton } from '../../components/ui/IconButton';
import { useLocalAvailabilityMap } from '../../features/local/queries';
import { useDiskBadge } from '../../features/home/cards';
import { EpisodeFrame } from '../../features/player/EpisodeFrame';
import { play, type Intent } from '../../features/player/play';
import type { Wish } from '../../features/player/store';
import { showTitle, titleLang } from '../../features/show/facts';
import { showPath, wantedShow } from '../../features/show/show';
import { useShowActions } from '../../features/show/useShowActions';
import { useShowEpisodes } from './useShowEpisodes';

const RECOMMENDED = 3;

export function PostPlay({ snapshot, onBack }: { snapshot: PlayerSnapshot; onBack: () => void }) {
  const { t } = useTranslation(['player', 'show', 'library']);
  const client = useQueryClient();
  const navigate = useNavigate();
  const language = useSettings().data?.['ui.title_language'] ?? 'english';
  const onDisk = useLocalAvailabilityMap();
  const badge = useDiskBadge();
  const id = snapshot.anilist_id;
  const { catalog, episodes } = useShowEpisodes(id);
  const actions = useShowActions({ anilist: id ?? 0 });
  const [rating, setRating] = useState({ open: false, openings: 0 });
  const rate = useRef<HTMLButtonElement>(null);
  const page = useRef<HTMLElement>(null);

  // The controls that had the focus went with the video.
  useEffect(() => {
    if (document.activeElement === document.body) page.current?.querySelector('h1')?.focus();
  }, []);

  const info = catalog?.info;
  const here = episodes.findIndex((one) => one.episode === snapshot.episode);
  const asleep = snapshot.ending === 'asleep';
  // The one that was cut short, or the one after it.
  const next = here < 0 ? undefined : episodes[asleep ? here : here + 1];
  const sequel = info?.relations.find(
    (one) => one.relation === 'SEQUEL' && onDisk.get(one.anilist_id)?.availability.has_files,
  );
  const season = useShowEpisodes(next || !sequel ? null : sequel.anilist_id);
  const seasonTitle = sequel && showTitle({ ...sequel, title_native: null }, language);
  // Those that can be watched at once come first.
  const others = [...(info?.recommendations ?? [])]
    .sort(
      (one, other) =>
        Number(onDisk.get(other.anilist_id)?.availability.has_files ?? false) -
        Number(onDisk.get(one.anilist_id)?.availability.has_files ?? false),
    )
    .slice(0, RECOMMENDED);
  const start = (wish: Pick<Wish, 'show' | 'title' | 'episode'>, intent: Intent) =>
    void play(client, { ...wish, mode: snapshot.mode }, intent);

  const show = wantedShow(id, null);
  const first = season.episodes[0];
  const offered =
    next && show
      ? {
          label: asleep ? t('after.go_on') : t('up_next.label'),
          wish: { show, title: snapshot.title, episode: next.episode },
          intent: asleep ? ('resume' as const) : ('saved' as const),
          fileId: next.fileId,
          name: next.title,
        }
      : first && sequel
        ? {
            label: t('after.next_season'),
            wish: {
              show: { anilist: sequel.anilist_id },
              title: seasonTitle ?? t('show:untitled'),
              episode: first.episode,
            },
            intent: 'saved' as const,
            fileId: first.fileId,
            name: seasonTitle,
          }
        : undefined;

  return (
    <main ref={page} className="@container h-dvh overflow-y-auto bg-canvas p-6 text-text">
      <div className="mx-auto flex max-w-256 flex-col gap-8">
        <div className="flex items-start gap-3">
          <IconButton label={t('overlay.back')} icon={<ArrowLeft />} onClick={onBack} />
          <div className="min-w-0">
            <ScreenHeading>
              <span lang={titleLang(snapshot.title)}>{snapshot.title}</span>
            </ScreenHeading>
            <p className="text-text-secondary">
              {asleep
                ? t('after.asleep', { episode: snapshot.episode })
                : t('after.watched', { episode: snapshot.episode })}
            </p>
          </div>
        </div>

        {offered && (
          <section aria-labelledby="after-next" className="flex flex-col gap-3">
            <h2 id="after-next" className="text-heading">
              {offered.label}
            </h2>
            <div className="flex flex-col items-start gap-4 @xs:flex-row @xs:items-center">
              <EpisodeFrame
                key={offered.fileId}
                fileId={offered.fileId}
                show={offered.wish.show}
                width={80}
                className="w-full max-w-80 rounded-md"
              />
              <div className="flex min-w-0 flex-col items-start gap-3">
                <div>
                  <p className="text-title">{t('overlay.episode', { episode: offered.wish.episode })}</p>
                  {offered.name && (
                    <p lang={titleLang(offered.name)} className="wrap-anywhere text-text-secondary">
                      {offered.name}
                    </p>
                  )}
                </div>
                <Button variant="primary" size="lg" icon={<Play />} onClick={() => start(offered.wish, offered.intent)}>
                  {t('show:play_episode', { episode: offered.wish.episode })}
                </Button>
              </div>
            </div>
          </section>
        )}

        <div className="flex flex-wrap gap-3">
          {catalog?.library && !asleep && (
            <Button
              ref={rate}
              icon={<Star />}
              onClick={() => setRating(({ openings }) => ({ open: true, openings: openings + 1 }))}
            >
              {t('after.rate')}
            </Button>
          )}
          {show && (
            <Button variant="ghost" onClick={() => void navigate(showPath(show))}>
              {t('overlay.show_details')}
            </Button>
          )}
        </div>

        {!offered && others.length > 0 && (
          <section aria-labelledby="after-others" className="flex flex-col gap-3">
            <h2 id="after-others" className="text-heading">
              {t('overlay.more_like_this')}
            </h2>
            <ul className="flex flex-wrap gap-4">
              {others.map((one) => {
                const title = showTitle({ ...one, title_native: null }, language) ?? t('show:untitled');
                return (
                  <li key={one.anilist_id}>
                    <PosterCard
                      title={title}
                      lang={titleLang(title)}
                      image={coverOf(one.anilist_id)}
                      color={one.cover_color ?? undefined}
                      badge={badge(onDisk.get(one.anilist_id)?.availability)}
                      onClick={() => void navigate(showPath({ anilist: one.anilist_id }))}
                    />
                  </li>
                );
              })}
            </ul>
          </section>
        )}
      </div>

      {catalog?.library && rating.openings > 0 && (
        <ScoreDatesDialog
          key={rating.openings}
          open={rating.open}
          onOpenChange={(open) => setRating((before) => ({ ...before, open }))}
          title={snapshot.title}
          entry={catalog.library}
          onSave={actions.change}
          returnFocus={() => rate.current}
        />
      )}
    </main>
  );
}
