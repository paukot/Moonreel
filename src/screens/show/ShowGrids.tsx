// SPDX-License-Identifier: GPL-3.0-or-later
// The other shows of a show page: those that are liked by the same people, and those of the same
// story.
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { Recommendation } from '../../api/bindings/Recommendation';
import type { Relation } from '../../api/bindings/Relation';
import type { TitleLanguage } from '../../api/bindings/TitleLanguage';
import { anilistPicture, coverOf } from '../../api/images';
import { CARD } from '../../components/card';
import { PosterCard } from '../../components/PosterCard';
import { VirtualRows } from '../../components/VirtualRows';
import { CardMenu } from '../../features/home/CardMenu';
import { useDiskBadge } from '../../features/home/cards';
import { useLocalAvailabilityMap } from '../../features/local/queries';
import { FORMATS, showTitle, titleLang } from '../../features/show/facts';
import { RELATIONS } from '../../features/show/relations';
import { showPath } from '../../features/show/show';

interface Card {
  id: AnilistId;
  title: string | undefined;
  facts: (string | null | undefined | false)[];
  score?: string;
  cover_url: string | null;
  color: string | null;
}

const keyOf = ({ id }: Card) => String(id);

function Grid({ label, cards }: { label: string; cards: readonly Card[] }) {
  const { t } = useTranslation(['show', 'common']);
  const navigate = useNavigate();
  const badge = useDiskBadge();
  const onDisk = useLocalAvailabilityMap();
  return (
    <VirtualRows
      label={label}
      items={cards}
      keyOf={keyOf}
      cards="poster"
      rowHeight={CARD.height}
      menu={({ id }) => <CardMenu show={id} />}
    >
      {({ id, title = t('untitled'), facts, score, cover_url, color }) => (
        <PosterCard
          title={title}
          lang={titleLang(title)}
          facts={facts.filter((fact): fact is string => !!fact)}
          score={score}
          badge={badge(onDisk.get(id)?.availability)}
          image={anilistPicture(cover_url) ?? coverOf(id)}
          color={color ?? undefined}
          onClick={() => void navigate(showPath({ anilist: id }))}
        />
      )}
    </VirtualRows>
  );
}

const titled = (show: Recommendation | Relation, language: TitleLanguage) =>
  showTitle({ ...show, title_native: null }, language);

export function MoreLikeThis({ shows, language }: { shows: readonly Recommendation[]; language: TitleLanguage }) {
  const { t, i18n } = useTranslation(['show', 'common']);
  const score = new Intl.NumberFormat(i18n.language, { minimumFractionDigits: 1 });
  const cards = shows.map((show): Card => {
    const format = FORMATS[show.format as keyof typeof FORMATS];
    return {
      id: show.anilist_id,
      title: titled(show, language),
      facts: [
        format && t(format),
        show.episodes_total !== null && t('episode_count_short', { count: show.episodes_total }),
      ],
      score: show.score === null ? undefined : t('score', { score: score.format(show.score / 10) }),
      cover_url: show.cover_url,
      color: show.cover_color,
    };
  });
  return <Grid label={t('more_like_this')} cards={cards} />;
}

export function Related({ shows, language }: { shows: readonly Relation[]; language: TitleLanguage }) {
  const { t } = useTranslation(['show', 'common']);
  const cards = shows.map((show): Card => {
    const format = FORMATS[show.format as keyof typeof FORMATS];
    return {
      id: show.anilist_id,
      title: titled(show, language),
      facts: [t(RELATIONS[show.relation as keyof typeof RELATIONS] ?? RELATIONS.OTHER), format && t(format)],
      cover_url: show.cover_url,
      color: show.cover_color,
    };
  });
  return <Grid label={t('related')} cards={cards} />;
}
