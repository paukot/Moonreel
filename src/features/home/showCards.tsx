// SPDX-License-Identifier: GPL-3.0-or-later
// The card of a show with all it can do: a press, a preview, a menu and the quick view (docs/02,
// Conventions).
import { useState } from 'react';
import { useNavigate } from 'react-router';
import type { ShowCard } from '../../api/bindings/ShowCard';
import { bannerOf, coverOf } from '../../api/images';
import { PosterCard } from '../../components/PosterCard';
import { PreviewCard } from '../../components/PreviewCard';
import { hasPreviews } from '../../components/ui/previewStore';
import { useDiskCount } from '../local/useDiskCount';
import { cardFacts, genreName, titleLang } from '../show/facts';
import { useNextEpisode } from '../show/playing';
import { showPath } from '../show/show';
import { ShowQuickView } from '../show/ShowQuickView';
import { useShowActions } from '../show/useShowActions';
import { FavouriteButton } from '../trackers/FavouriteButton';
import { CardMenu } from './CardMenu';
import { useDiskBadge } from './cards';
import { useListFacts } from './facts';

export interface ShowCardProps {
  card: ShowCard;
  /** Opens the quick view. */
  onMore: (card: ShowCard) => void;
  /** A press goes on with the episode, while there is a file of it, and does not lead to the show. */
  playsOnPress?: boolean;
  /** What is true of every card beside it, by the name of the list, so that none of them says it. */
  given?: readonly ('disk' | 'status')[];
}

export const keyOfCard = ({ show }: ShowCard) => String(show.anilist_id);

/** What can be done with the show of a card. */
function useShowCard({ card, onMore, playsOnPress }: ShowCardProps) {
  const navigate = useNavigate();
  const { title, play } = useNextEpisode(card);
  const id = card.show.anilist_id;
  return {
    id,
    title,
    lang: titleLang(title),
    play,
    /** Where there are no previews, the quick view is the way to look at a show first. */
    onOpen:
      (playsOnPress && play?.onClick) ||
      (() => (hasPreviews() ? void navigate(showPath({ anilist: id })) : onMore(card))),
  };
}

/** What a poster says of a show, whichever list it is in. */
export function usePoster(props: ShowCardProps) {
  const said = useListFacts();
  const badge = useDiskBadge();
  const { id, title, lang, onOpen } = useShowCard(props);
  const { card, given } = props;
  const { info } = card.show;
  return {
    title,
    lang,
    facts: info ? cardFacts(info) : [],
    score: info ? said.trending(info) : undefined,
    status: given?.includes('status') ? undefined : card.status,
    badge: given?.includes('disk') ? undefined : badge(card.availability),
    image: info?.poster ? coverOf(id) : undefined,
    color: info?.cover_color ?? undefined,
    show: id,
    onClick: onOpen,
  };
}

export function ShowPoster({
  says,
  ...props
}: ShowCardProps & {
  /** In the place of its facts. */
  says?: readonly string[];
}) {
  const poster = usePoster(props);
  return <PosterCard {...poster} {...(says && { facts: says, score: undefined })} />;
}

export function ShowPreview(props: ShowCardProps) {
  const said = useListFacts();
  const diskCount = useDiskCount();
  const { card, onMore } = props;
  const { id, title, lang, play, onOpen } = useShowCard(props);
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
      genres={info?.genres.map(genreName)}
      onDisk={diskCount(card.availability)}
      synopsis={info?.synopsis ?? null}
      play={play}
      status={card.status}
      onStatus={actions.setStatus}
      favourite={<FavouriteButton kind="show" id={id} variant="on-video" />}
      onMore={() => onMore(card)}
      onOpen={onOpen}
    />
  );
}

export function ShowMenu({
  card,
  onMore,
  goesOn,
  continuing,
}: Omit<ShowCardProps, 'playsOnPress'> & {
  /** For a card that names the episode to go on with, also while no file of it is here. */
  goesOn?: boolean;
  continuing?: boolean;
}) {
  const { play, item } = useNextEpisode(card);
  return (
    <CardMenu
      item={item}
      show={card.show.anilist_id}
      episode={goesOn || play ? card.next?.episode : undefined}
      onPlay={play?.onClick}
      onMore={() => onMore(card)}
      continuing={continuing}
    />
  );
}

/** The quick view of a page with cards, and what opens it. */
export function useQuickView() {
  // The card stays while the dialog fades out.
  const [looked, setLooked] = useState<{ card: ShowCard; open: boolean }>();
  return {
    look: (card: ShowCard) => setLooked({ card, open: true }),
    quickView: looked && (
      <ShowQuickView
        key={looked.card.show.anilist_id}
        card={looked.card}
        open={looked.open}
        onClose={() => setLooked({ ...looked, open: false })}
      />
    ),
  };
}
