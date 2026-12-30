// SPDX-License-Identifier: GPL-3.0-or-later
// A row of Home with its cards, their menus and previews (docs/02, Home). It is mounted once it
// nears the window; until then skeletons hold its height, so that nothing below it moves.
import { useLayoutEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { CatalogTaste } from '../../api/bindings/CatalogTaste';
import type { HomeRow as HomeRowName } from '../../api/bindings/HomeRow';
import type { RowId } from '../../api/bindings/RowId';
import type { ShowCard } from '../../api/bindings/ShowCard';
import { bannerOf, coverOf, frameOf } from '../../api/images';
import type { CardKind } from '../../components/cardRoom';
import { LandscapeCard } from '../../components/LandscapeCard';
import { PagedRail } from '../../components/PagedRail';
import { PosterCard } from '../../components/PosterCard';
import { PreviewCard } from '../../components/PreviewCard';
import { RankCard } from '../../components/RankCard';
import { hasPreviews } from '../../components/ui/previewStore';
import { useDiskCount } from '../local/useDiskCount';
import { cardFacts, startsOn, titleLang } from '../show/facts';
import { useNaming } from '../show/named';
import { useNextEpisode } from '../show/playing';
import { showPath } from '../show/show';
import { useShowActions } from '../show/useShowActions';
import { ROW_NAMES } from './arrange';
import { CardMenu } from './CardMenu';
import { useDiskBadge } from './cards';
import { ahead, minutesLeft, useListFacts } from './facts';

const GENRE = 'genre:';

/** Where a row leads: the whole of the same list, for one that a screen shows whole. */
function wholeList(row: HomeRowName, id: RowId): string | undefined {
  switch (row) {
    case 'new_on_disk':
      return '/library';
    case 'top10':
      return '/browse?list=trending';
    case 'airing_today':
      return '/schedule';
    case 'season':
      return '/browse';
    case 'genres':
      return id.startsWith(GENRE) ? `/discover?${new URLSearchParams({ genre: id.slice(GENRE.length) })}` : undefined;
    case 'popular':
      return '/discover?sort=popularity';
    default:
      return undefined;
  }
}

const KINDS: Partial<Record<HomeRowName, CardKind>> = { continue: 'landscape', top10: 'rank' };
const keyOf = ({ show }: ShowCard) => String(show.anilist_id);

/** What can be done with the show of a card. */
function useCard(card: ShowCard, row: HomeRowName, onMore: (card: ShowCard) => void) {
  const navigate = useNavigate();
  const { title, play } = useNextEpisode(card);
  const id = card.show.anilist_id;
  const openPage = () => void navigate(showPath({ anilist: id }));
  const goesOn = row === 'continue' ? play?.onClick : undefined;
  return {
    id,
    title,
    lang: titleLang(title),
    play,
    /** A press on the card. Where there are no previews, the quick view is the way to look at a show first. */
    onOpen: goesOn ?? (() => (hasPreviews() ? openPage() : onMore(card))),
  };
}

function Card({
  card,
  row,
  rank,
  onMore,
}: {
  card: ShowCard;
  row: HomeRowName;
  rank: number;
  onMore: (card: ShowCard) => void;
}) {
  const { t } = useTranslation('home');
  const said = useListFacts();
  const badge = useDiskBadge();
  const { id, title, lang, onOpen } = useCard(card, row, onMore);
  const { show, next, airing } = card;
  const { info } = show;

  if (row === 'continue') {
    const left = minutesLeft(next);
    const waits = ahead(airing);
    return (
      <LandscapeCard
        title={title}
        lang={lang}
        number={next?.episode ?? String(waits?.episode ?? '')}
        episode={next ? said.next(next) : waits ? said.waits(waits) : t('waiting')}
        left={left === undefined ? undefined : t('minutes_left', { count: left })}
        image={next?.file_id != null ? frameOf(next.file_id) : undefined}
        progress={next && left !== undefined ? next.position / next.duration! : undefined}
        onClick={onOpen}
      />
    );
  }

  const about = info ? cardFacts(info) : [];
  const facts =
    row === 'up_next' && next
      ? said.next(next)
      : row === 'airing_today' && airing
        ? said.airs(airing)
        : row === 'season' && info
          ? (said.season(info) ?? about)
          : row === 'upcoming' && info
            ? startsOn(info)
            : about;
  const poster = {
    title,
    lang,
    facts,
    score: info ? said.trending(info) : undefined,
    status: card.status,
    badge: badge(card.availability),
    image: info?.poster ? coverOf(id) : undefined,
    color: info?.cover_color ?? undefined,
    onClick: onOpen,
  };
  return row === 'top10' ? <RankCard {...poster} rank={rank} /> : <PosterCard {...poster} />;
}

function CardPreview({ card, row, onMore }: { card: ShowCard; row: HomeRowName; onMore: (card: ShowCard) => void }) {
  const said = useListFacts();
  const diskCount = useDiskCount();
  const { id, title, lang, play, onOpen } = useCard(card, row, onMore);
  const actions = useShowActions({ anilist: id });
  const { info } = card.show;
  const score = info ? said.trending(info) : undefined;
  return (
    <PreviewCard
      title={title}
      lang={lang}
      banner={info?.banner ? bannerOf(id) : undefined}
      poster={info?.poster ? coverOf(id) : undefined}
      color={info?.cover_color ?? undefined}
      facts={[...(info ? cardFacts(info) : []), ...(score ? [score] : [])]}
      genres={info?.genres}
      onDisk={diskCount(card.availability)}
      synopsis={info?.synopsis ?? null}
      play={play}
      status={card.status}
      onStatus={actions.setStatus}
      onMore={() => onMore(card)}
      onOpen={onOpen}
    />
  );
}

function RowMenu({ card, row, onMore }: { card: ShowCard; row: HomeRowName; onMore: (card: ShowCard) => void }) {
  const { play } = useNextEpisode(card);
  const goesOn = row === 'continue' || row === 'up_next';
  return (
    <CardMenu
      show={card.show.anilist_id}
      episode={goesOn || play ? card.next?.episode : undefined}
      onPlay={play?.onClick}
      onMore={() => onMore(card)}
      continuing={row === 'continue'}
    />
  );
}

/** Whether an element has been near the window. One that starts out so is drawn at once. */
function useNear<E extends HTMLElement>(atOnce: boolean) {
  const ref = useRef<E>(null);
  const [near, setNear] = useState(atOnce);
  useLayoutEffect(() => {
    if (near || !ref.current) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) setNear(true);
      },
      // As far below as the window is tall, so that a page further down is there already.
      { root: ref.current.closest('main'), rootMargin: '100% 0px' },
    );
    observer.observe(ref.current);
    return () => observer.disconnect();
  }, [near]);
  return [ref, near] as const;
}

export function HomeRow({
  row,
  id,
  taste,
  shows,
  atOnce,
  onMore,
}: {
  row: HomeRowName;
  id: RowId;
  taste: CatalogTaste | undefined;
  /** Nothing while they are not known yet. */
  shows: readonly ShowCard[] | undefined;
  /** For the rows the page begins with. */
  atOnce: boolean;
  /** Opens the quick view. */
  onMore: (card: ShowCard) => void;
}) {
  const { t } = useTranslation(['home', 'show']);
  const naming = useNaming();
  const [ref, near] = useNear<HTMLDivElement>(atOnce);
  const watched = taste?.because.find((show) => id === `because:${show.anilist_id}`);
  const title = id.startsWith(GENRE)
    ? // AniList's word.
      id.slice(GENRE.length)
    : watched
      ? t('rows.because', { title: naming(watched.info, watched.title) })
      : t(ROW_NAMES[row]);

  return (
    <div
      ref={ref}
      // Nobody sees these move, and there may be many of them.
      className={near ? undefined : '[--animate-shimmer:none]'}
    >
      <PagedRail
        id={id}
        title={title}
        to={wholeList(row, id)}
        kind={KINDS[row]}
        items={near ? shows : undefined}
        keyOf={keyOf}
        menu={(card) => <RowMenu card={card} row={row} onMore={onMore} />}
        preview={(card) => <CardPreview card={card} row={row} onMore={onMore} />}
        onQuickView={onMore}
      >
        {(card) => <Card card={card} row={row} rank={(shows?.indexOf(card) ?? 0) + 1} onMore={onMore} />}
      </PagedRail>
    </div>
  );
}
