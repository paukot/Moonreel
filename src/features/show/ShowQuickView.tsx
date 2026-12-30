// SPDX-License-Identifier: GPL-3.0-or-later
// The quick view of a card's show (docs/02, Conventions). What the card does not know, such as
// the episodes on disk, is asked for once it is open.
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { LocalMediaFile } from '../../api/bindings/LocalMediaFile';
import type { ShowCard } from '../../api/bindings/ShowCard';
import { commands } from '../../api/commands';
import { bannerOf, coverOf, frameOf } from '../../api/images';
import { useSettings } from '../../app/queries';
import { EpisodeRow } from '../../components/EpisodeRow';
import { QuickView } from '../../components/QuickView';
import { useHeldError } from '../../components/useHeldError';
import { WatchlistButton } from '../../components/WatchlistButton';
import { useCatalogRefresh } from '../catalog/useCatalogRefresh';
import { localShowFilesQuery } from '../local/queries';
import { editEntry } from '../library/listStore';
import { play } from '../player/play';
import { genreName, pageFacts, titleLang } from './facts';
import { nextUp } from './nextUp';
import { useNextEpisode } from './playing';
import { catalogQuery, showKey, showPath } from './show';
import { useShowActions } from './useShowActions';

/** Of the episodes on disk. The page of the show has them all. */
const EPISODES = 3;

/** The first file of each episode, in the order of the files. */
function episodesOf(files: readonly LocalMediaFile[]) {
  const found = new Map<string, LocalMediaFile>();
  for (const file of files) {
    const episode = file.episode ?? (file.kind === 'movie' ? '1' : null);
    if (!file.missing && file.kind !== 'extra' && episode !== null && !found.has(episode)) found.set(episode, file);
  }
  return found;
}

export function ShowQuickView({ card, open, onClose }: { card: ShowCard; open: boolean; onClose: () => void }) {
  const { t } = useTranslation('show');
  const client = useQueryClient();
  const navigate = useNavigate();
  const settings = useSettings();
  const id = card.show.anilist_id;
  const show = { anilist: id };
  const query = catalogQuery(show);
  const catalog = useQuery({ ...query, enabled: open });
  const unread = useHeldError(catalog, showKey(show));
  const refresh = useCatalogRefresh({
    id: showKey(show),
    due: open && catalog.data?.stale === true,
    ask: () => commands.catalog_show(show, true),
    cached: query.queryKey,
  });
  const files = useQuery({ ...localShowFilesQuery(id), enabled: open });
  const actions = useShowActions(show);

  const info = catalog.data?.info ?? card.show.info;
  const known = { ...card.show, info };
  const episodes = episodesOf(files.data ?? []);
  const saved = catalog.data?.episodes ?? [];
  const up = catalog.data && nextUp([...episodes.keys()], saved);
  const file = up && episodes.get(up.episode);
  const { title, play: start } = useNextEpisode({
    show: known,
    next:
      up && file
        ? {
            episode: up.episode,
            file_id: file.id,
            position: saved.find((one) => one.episode === up.episode)?.resume_at ?? 0,
            duration: null,
            mode: card.next?.mode ?? null,
            new: false,
          }
        : files.data
          ? null
          : card.next,
  });
  const error = unread ?? (catalog.data?.stale ? refresh.failed : null);
  const asking = catalog.isPending || (catalog.data?.stale && !refresh.isFetchedAfterMount);
  /** The dialog makes way for what the press leads to. */
  const leavingFor = (act: () => void) => () => {
    onClose();
    act();
  };

  return (
    <QuickView
      open={open}
      onOpenChange={(next) => !next && onClose()}
      title={title}
      lang={titleLang(title)}
      banner={info?.banner ? bannerOf(id) : undefined}
      poster={info?.poster ? coverOf(id) : undefined}
      color={info?.cover_color ?? undefined}
      facts={info ? pageFacts(info) : undefined}
      genres={info?.genres.map(genreName)}
      synopsis={info ? info.synopsis : asking ? undefined : null}
      failed={
        !info && error
          ? {
              error,
              busy: refresh.isFetching || catalog.isFetching,
              onRetry: () => void (unread ? catalog.refetch() : refresh.refetch()),
            }
          : undefined
      }
      play={start && { label: start.label, onClick: leavingFor(start.onClick) }}
      list={
        <WatchlistButton
          title={title}
          entry={catalog.data ? catalog.data.library : card.status && { status: card.status }}
          onStatus={actions.setStatus}
          onRemove={actions.remove}
          onEdit={() => editEntry(card.show.anilist_id)}
        />
      }
      episodes={
        episodes.size > 0
          ? {
              said: t('episode_count', { count: episodes.size }),
              rows: [...episodes].slice(0, EPISODES).map(([number, { id: fileId }]) => {
                const mark = saved.find((one) => one.episode === number);
                return (
                  <EpisodeRow
                    key={number}
                    number={number}
                    title={info?.episode_titles.find((one) => one.episode === number)?.title}
                    thumbnail={frameOf(fileId)}
                    watched={mark?.watched}
                    progress={
                      mark && mark.resume_at !== null && mark.duration ? mark.resume_at / mark.duration : undefined
                    }
                    onClick={leavingFor(
                      () =>
                        void play(
                          client,
                          {
                            show,
                            title,
                            episode: number,
                            mode: card.next?.mode ?? settings.data?.['playback.mode'] ?? 'sub',
                          },
                          'saved',
                        ),
                    )}
                  />
                );
              }),
            }
          : undefined
      }
      onOpenPage={leavingFor(() => void navigate(showPath(show)))}
    />
  );
}
