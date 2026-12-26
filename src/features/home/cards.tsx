// SPDX-License-Identifier: GPL-3.0-or-later
// The cards of Home: what each says below its poster, and what opening it does.
import { useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { ContinueCard } from '../../api/bindings/ContinueCard';
import type { ShowInfo } from '../../api/bindings/ShowInfo';
import { coverUrl } from '../../api/images';
import { useSettings } from '../../app/queries';
import { PosterCard } from '../../components/PosterCard';
import { ContextMenu } from '../../components/ui/ContextMenu';
import { play } from '../player/play';
import { showTitle, titleLang } from '../show/facts';
import { showKey, showPath } from '../show/show';
import { useShowStore } from '../show/store';
import { timeUntil } from '../time';
import { CardMenu } from './CardMenu';
import { ahead } from './facts';

/** The title in the chosen language, else what the source calls the show. */
function useNamed(info: ShowInfo | null, stored: string) {
  const { t } = useTranslation('show');
  const language = useSettings().data?.['ui.title_language'] ?? 'english';
  return (info && showTitle(info, language)) || stored || t('untitled');
}

const poster = (id: AnilistId, info: ShowInfo | null) => (info?.poster ? coverUrl(id, 'large') : undefined);

export function ContinueItem({ card }: { card: ContinueCard }) {
  const { t } = useTranslation('home');
  const client = useQueryClient();
  const navigate = useNavigate();
  const settings = useSettings();
  const { anilist_id: id, info } = card.show;
  const show = { anilist: id };
  const title = useNamed(info, card.show.title);
  const chosen = useShowStore((state) => state.modes[showKey(show)]);
  // A started episode is gone on with as it was started. The page's switch is for the others.
  const picked = card.position > 0 ? (card.mode ?? chosen) : (chosen ?? card.mode);
  const mode = picked ?? settings.data?.['playback.mode'] ?? 'sub';
  const episode = card.episode ?? undefined;
  const left =
    episode && card.position > 0 && card.duration
      ? Math.max(1, Math.ceil((card.duration - card.position) / 60))
      : undefined;
  const next = ahead(card.awaited);
  const facts = !episode
    ? next
      ? t('airs', { episode: next.episode, when: timeUntil(next.at) })
      : t('waiting')
    : left !== undefined
      ? t('minutes_left', { episode, count: left })
      : card.new
        ? t('new_episode', { episode })
        : t('episode', { episode });
  // An episode that is only known to have aired is not played: the page asks the source.
  const start = episode && card.listed ? () => void play(client, { show, title, episode, mode }, 'resume') : undefined;

  return (
    <ContextMenu menu={<CardMenu show={id} episode={episode} onPlay={start} continuing />}>
      <PosterCard
        title={title}
        lang={titleLang(title)}
        facts={facts}
        image={poster(id, info)}
        progress={left !== undefined && card.duration ? card.position / card.duration : undefined}
        onClick={start ?? (() => void navigate(showPath(show)))}
      />
    </ContextMenu>
  );
}

/** A show of a list, which opens its page. */
export function ShowItem({
  id,
  info,
  stored = '',
  facts,
}: {
  id: AnilistId;
  info: ShowInfo | null;
  stored?: string;
  facts?: string;
}) {
  const navigate = useNavigate();
  const title = useNamed(info, stored);

  return (
    <ContextMenu menu={<CardMenu show={id} />}>
      <PosterCard
        title={title}
        lang={titleLang(title)}
        facts={facts}
        image={poster(id, info)}
        onClick={() => void navigate(showPath({ anilist: id }))}
      />
    </ContextMenu>
  );
}
