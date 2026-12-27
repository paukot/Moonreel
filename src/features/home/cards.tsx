// SPDX-License-Identifier: GPL-3.0-or-later
// The cards of Home: what each says beside or below its poster, and what opening it does.
import { useRef } from 'react';
import { useNavigate } from 'react-router';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { ContinueCard } from '../../api/bindings/ContinueCard';
import type { ShowInfo } from '../../api/bindings/ShowInfo';
import { coverUrl } from '../../api/images';
import { PosterCard } from '../../components/PosterCard';
import { ContextMenu } from '../../components/ui/ContextMenu';
import { WideCard } from '../../components/WideCard';
import { titleLang } from '../show/facts';
import { useNaming } from '../show/named';
import { showPath } from '../show/show';
import { CardMenu } from './CardMenu';
import { useContinuingShow } from './continuing';

const poster = (id: AnilistId, info: ShowInfo | null) => (info?.poster ? coverUrl(id, 'large') : undefined);

export function ContinueItem({ card }: { card: ContinueCard }) {
  const navigate = useNavigate();
  const box = useRef<HTMLDivElement>(null);
  const { id, info, title, episode, left, facts, start, download } = useContinuingShow(card);
  const returnFocus = () => box.current?.querySelector('button') ?? null;

  return (
    <ContextMenu
      className="h-full"
      menu={
        <CardMenu
          show={id}
          episode={episode}
          onPlay={start}
          onDownload={download && (() => download(returnFocus))}
          continuing
        />
      }
    >
      <div ref={box} className="h-full">
        <WideCard
          title={title}
          lang={titleLang(title)}
          facts={facts}
          image={poster(id, info)}
          color={info?.cover_color ?? undefined}
          progress={left !== undefined && card.duration ? card.position / card.duration : undefined}
          onClick={start ?? (() => void navigate(showPath({ anilist: id })))}
        />
      </div>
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
  const title = useNaming()(info, stored);

  return (
    <ContextMenu menu={<CardMenu show={id} />}>
      <PosterCard
        title={title}
        lang={titleLang(title)}
        facts={facts}
        image={poster(id, info)}
        color={info?.cover_color ?? undefined}
        onClick={() => void navigate(showPath({ anilist: id }))}
      />
    </ContextMenu>
  );
}
