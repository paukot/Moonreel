// SPDX-License-Identifier: GPL-3.0-or-later
// What the show page plays next, and the other ways to play beside it (docs/02, Show page).
import { ChevronDown, ListVideo, Play, RotateCcw, Shuffle } from 'lucide-react';
import { useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { CatalogShow } from '../../api/bindings/CatalogShow';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import { useBackends, useSettings } from '../../app/queries';
import { Button } from '../../components/ui/Button';
import { IconButton } from '../../components/ui/IconButton';
import { Menu, MenuItem } from '../../components/ui/Menu';
import { playerName } from '../../features/player/names';
import type { How, Intent } from '../../features/player/play';
import { PlayWith } from '../../features/player/PlayWith';
import { nextUp } from '../../features/show/nextUp';
import { RangeDialog } from './RangeDialog';

const LABELS = { play: 'play', continue: 'continue', again: 'watch_again' } as const;
// "Continue" says that it resumes; "Watch again" that it starts over.
const INTENTS = { play: 'resume', continue: 'resume', again: 'beginning' } as const;

export function PlayButton({
  episodes,
  saved,
  gold,
  ranges,
  onPicture,
  onPlay,
  onShuffle,
}: {
  /** Those with a file on this computer. */
  episodes: EpisodeNumber[];
  saved: CatalogShow['episodes'];
  /** Whether it is the one gold button of the page. */
  gold: boolean;
  /** Whether several can be played in a row. */
  ranges: boolean;
  onPicture: boolean;
  onPlay: (episode: EpisodeNumber, intent: Intent, how?: How) => void;
  /** Plays all of them in an order of chance. */
  onShuffle: () => void;
}) {
  const { t } = useTranslation(['show', 'player']);
  const next = nextUp(episodes, saved);
  const arrow = useRef<HTMLButtonElement>(null);
  // Counted, so that each opening starts from what is next then.
  const [range, setRange] = useState({ open: false, openings: 0 });
  return (
    <div className="flex max-w-full items-center gap-1">
      <Button
        className="min-w-0 shrink"
        variant={gold ? 'primary' : 'secondary'}
        size="lg"
        icon={<Play />}
        disabled={!next}
        onClick={() => next && onPlay(next.episode, INTENTS[next.kind])}
      >
        {next ? t(LABELS[next.kind], { number: next.episode }) : t('play_nothing')}
      </Button>
      <Menu
        trigger={
          <IconButton
            ref={arrow}
            label={t('play_menu')}
            icon={<ChevronDown />}
            variant={onPicture ? 'on-video' : 'ghost'}
            disabled={!next}
          />
        }
      >
        <MenuItem icon={<RotateCcw />} onClick={() => next && onPlay(next.episode, 'beginning')}>
          {t('from_beginning')}
        </MenuItem>
        {episodes.length > 1 && (
          <InARow icon={<Shuffle />} onClick={onShuffle}>
            {t('shuffle')}
          </InARow>
        )}
        {ranges && (
          <InARow
            icon={<ListVideo />}
            onClick={() => setRange(({ openings }) => ({ open: true, openings: openings + 1 }))}
          >
            {t('player:range_play.menu')}
          </InARow>
        )}
        <PlayWith onPick={(backend) => next && onPlay(next.episode, INTENTS[next.kind], { backend })} />
      </Menu>
      {range.openings > 0 && next && (
        <RangeDialog
          key={range.openings}
          open={range.open}
          onClose={() => setRange((before) => ({ ...before, open: false }))}
          episodes={episodes}
          first={next.episode}
          onPlay={(queue) => onPlay(queue[0]!, 'beginning', { queue })}
          returnFocus={() => arrow.current}
        />
      )}
    </div>
  );
}

/**
 * Several episodes in a row need a player that says when a file has ended. It goes by the one a play would
 * use now, also where that is what is left after others.
 */
function InARow({ icon, onClick, children }: { icon: ReactNode; onClick: () => void; children: ReactNode }) {
  const { t } = useTranslation('player');
  const custom = useSettings().data?.['players.custom_name'];
  const backends = useBackends().data;
  const used = backends?.find((one) => one.used);
  const other = backends?.find((one) => one.available && one.control);
  const note =
    !backends || used?.control
      ? undefined
      : used && other
        ? t('range_play.switch', {
            player: playerName(used.backend, custom),
            other: playerName(other.backend, custom),
          })
        : t('range_play.needs_mpv');
  return (
    <MenuItem icon={icon} disabled={!used?.control} note={note} onClick={onClick}>
      {children}
    </MenuItem>
  );
}
