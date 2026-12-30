// SPDX-License-Identifier: GPL-3.0-or-later
// The show at the top of Home (docs/02, Home): what is being watched if it is on disk, then those
// of this season that are not in Continue watching.
import { useTranslation } from 'react-i18next';
import { useLocation, useNavigate } from 'react-router';
import type { ShowCard } from '../../api/bindings/ShowCard';
import { bannerOf, coverOf } from '../../api/images';
import { Billboard } from '../../components/Billboard';
import { useRailStore } from '../../components/railStore';
import { WatchlistButton } from '../../components/WatchlistButton';
import { useDiskCount } from '../local/useDiskCount';
import { pageFacts, titleLang } from '../show/facts';
import { useNaming } from '../show/named';
import { useNextEpisode } from '../show/playing';
import { showPath } from '../show/show';
import { useShowActions } from '../show/useShowActions';
import { minutesLeft } from './facts';
import { opening } from './opening';

/** More of them would not be gone through one at a time. */
const MOST = 6;

export function billboardShows(continuing: readonly ShowCard[], season: readonly ShowCard[]): ShowCard[] {
  const goesOn = continuing.find(({ next }) => next?.file_id != null);
  const watched = new Set(continuing.map(({ show }) => show.anilist_id));
  const others = season.filter(({ show }) => !watched.has(show.anilist_id));
  return [...(goesOn ? [goesOn] : []), ...others].slice(0, MOST);
}

export function HomeBillboard({
  cards,
  focused,
  onLeaveFocused,
  onMore,
}: {
  cards: readonly ShowCard[];
  /** The card a controller rests on, in the place of those above. */
  focused: ShowCard | undefined;
  /** It was turned to another show. */
  onLeaveFocused: () => void;
  onMore: (card: ShowCard) => void;
}) {
  const { t } = useTranslation('home');
  const navigate = useNavigate();
  const naming = useNaming();
  const diskCount = useDiskCount();
  // Kept with where the rows of this visit stand, so that Back finds the show that was left.
  const place = `${useLocation().key} billboard`;
  const chosen = useRailStore((state) => state.places[place]?.card);
  const at = Math.max(
    0,
    cards.findIndex(({ show }) => String(show.anilist_id) === chosen),
  );
  const card = focused ?? cards[at]!;
  const { anilist_id: id, info } = card.show;
  const { title, play } = useNextEpisode(card);
  const actions = useShowActions({ anilist: id });
  const left = play && minutesLeft(card.next);
  const note = left !== undefined ? t('minutes_left', { count: left }) : play && card.next?.new && t('billboard.new');
  const onDisk = diskCount(card.availability);

  return (
    <Billboard
      title={title}
      lang={titleLang(title)}
      banner={info?.banner ? bannerOf(id) : undefined}
      poster={info?.poster ? coverOf(id) : undefined}
      color={info?.cover_color ?? undefined}
      facts={[note, ...(info ? pageFacts(info) : []), onDisk].filter((fact): fact is string => !!fact)}
      synopsis={info?.synopsis ? opening(info.synopsis) : undefined}
      action={
        play
          ? { ...play, plays: true }
          : {
              label: t('billboard.details'),
              plays: false,
              onClick: () => void navigate(showPath({ anilist: id })),
            }
      }
      onMore={() => onMore(card)}
      list={
        <WatchlistButton
          title={title}
          entry={card.status && { status: card.status }}
          onStatus={actions.setStatus}
          onRemove={actions.remove}
        />
      }
      shows={cards.map(({ show }) => naming(show.info, show.title))}
      at={at}
      follows={focused !== undefined}
      onTurn={(to) => {
        onLeaveFocused();
        useRailStore.setState(({ places }) => ({
          places: { ...places, [place]: { first: to, card: String(cards[to]!.show.anilist_id) } },
        }));
      }}
    />
  );
}
