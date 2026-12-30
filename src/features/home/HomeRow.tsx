// SPDX-License-Identifier: GPL-3.0-or-later
// A row of Home with its cards, their menus and previews (docs/02, Home). It is mounted once it
// nears the window; until then skeletons hold its height, so that nothing below it moves.
import { useLayoutEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { To } from 'react-router';
import type { CatalogTaste } from '../../api/bindings/CatalogTaste';
import type { HomeRow as HomeRowName } from '../../api/bindings/HomeRow';
import type { RowId } from '../../api/bindings/RowId';
import type { ShowCard } from '../../api/bindings/ShowCard';
import { frameOf } from '../../api/images';
import type { CardKind } from '../../components/cardRoom';
import { LandscapeCard } from '../../components/LandscapeCard';
import { PagedRail } from '../../components/PagedRail';
import { PosterCard } from '../../components/PosterCard';
import { RankCard } from '../../components/RankCard';
import { browsePath } from '../browse/filters';
import { genreName, startsOn } from '../show/facts';
import { useNaming } from '../show/named';
import { ROW_NAMES } from './arrange';
import { ahead, minutesLeft, useListFacts } from './facts';
import { keyOfCard, ShowMenu, ShowPreview, usePoster, type ShowCardProps } from './showCards';

const GENRE = 'genre:';
const COLLECTION = 'collection:';

/** Where a row leads: the whole of the same list, for one that a screen shows whole. */
function wholeList(row: HomeRowName, id: RowId, shows: readonly ShowCard[] = []): To | undefined {
  switch (row) {
    case 'new_on_disk':
      return '/library';
    case 'top10':
      return browsePath();
    case 'airing_today':
      return '/schedule';
    case 'season':
    case 'upcoming': {
      // The host knows which season it is, and its shows say so.
      const info = shows.map(({ show }) => show.info).find((one) => one?.season && one.season_year);
      return info ? browsePath({ season: info.season, year: info.season_year }) : undefined;
    }
    case 'genres':
      return id.startsWith(GENRE) ? browsePath({ genres: [id.slice(GENRE.length)] }) : undefined;
    case 'popular':
      return browsePath({ sort: 'popularity' });
    default:
      return undefined;
  }
}

const KINDS: Partial<Record<HomeRowName, CardKind>> = { continue: 'landscape', top10: 'rank' };

/** What the name of a row says of all its cards. */
const GIVEN: Partial<Record<HomeRowName, ShowCardProps['given']>> = {
  up_next: ['disk', 'status'],
  new_on_disk: ['disk'],
  ready_to_start: ['disk', 'status'],
  favourites_on_disk: ['disk'],
  rewatch: ['status'],
};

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
  const poster = usePoster({ card, onMore, playsOnPress: row === 'continue', given: GIVEN[row] });
  const { show, next, airing } = card;
  const { info } = show;

  if (row === 'continue') {
    const left = minutesLeft(next);
    const waits = ahead(airing);
    return (
      <LandscapeCard
        title={poster.title}
        lang={poster.lang}
        number={next?.episode ?? String(waits?.episode ?? '')}
        episode={next ? said.next(next) : waits ? said.waits(waits) : t('waiting')}
        left={left === undefined ? undefined : t('minutes_left', { count: left })}
        image={next?.file_id != null ? frameOf(next.file_id) : undefined}
        progress={next && left !== undefined ? next.position / next.duration! : undefined}
        show={poster.show}
        onClick={poster.onClick}
      />
    );
  }

  const facts =
    row === 'up_next' && next
      ? said.next(next)
      : row === 'airing_today' && airing
        ? said.airs(airing)
        : row === 'season' && info
          ? (said.season(info) ?? poster.facts)
          : row === 'upcoming' && info
            ? startsOn(info)
            : poster.facts;
  return row === 'top10' ? (
    <RankCard {...poster} facts={facts} rank={rank} />
  ) : (
    <PosterCard {...poster} facts={facts} />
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
    ? genreName(id.slice(GENRE.length))
    : id.startsWith(COLLECTION)
      ? id.slice(COLLECTION.length)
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
        to={wholeList(row, id, shows)}
        kind={KINDS[row]}
        items={near ? shows : undefined}
        keyOf={keyOfCard}
        menu={(card) => (
          <ShowMenu
            card={card}
            onMore={onMore}
            goesOn={row === 'continue' || row === 'up_next'}
            continuing={row === 'continue'}
          />
        )}
        preview={(card) => <ShowPreview card={card} onMore={onMore} playsOnPress={row === 'continue'} />}
        onQuickView={onMore}
      >
        {(card) => <Card card={card} row={row} rank={(shows?.indexOf(card) ?? 0) + 1} onMore={onMore} />}
      </PagedRail>
    </div>
  );
}
