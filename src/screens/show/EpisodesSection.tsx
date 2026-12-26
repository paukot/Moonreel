// SPDX-License-Identifier: GPL-3.0-or-later
// The episode list of a show page with what is done to it (docs/02, Show page, Episode
// list).
import { EllipsisVertical, Eye, EyeOff, ListChecks, Play, RotateCcw } from 'lucide-react';
import { useState, type ReactNode, type Ref, type SubmitEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { CatalogEpisode } from '../../api/bindings/CatalogEpisode';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import { EpisodeRow } from '../../components/EpisodeRow';
import { Button } from '../../components/ui/Button';
import { IconButton } from '../../components/ui/IconButton';
import { Input } from '../../components/ui/Input';
import { Menu, MenuItem } from '../../components/ui/Menu';
import { Tabs } from '../../components/ui/Tabs';
import { VirtualRows } from '../../components/VirtualRows';
import type { Intent } from '../../features/player/play';
import { unwatchedBelow } from '../../features/show/marks';
import { nextUp } from '../../features/show/nextUp';
import { useShowStore } from '../../features/show/store';
import { clockTime } from '../../features/time';

/** `controller:h-14` and the bar below a watched-in-part row make it taller; rows are measured. */
const ROW_HEIGHT = 44;
/** A longer list is cut into groups of this many. */
const RANGE = 100;

const itself = (episode: EpisodeNumber) => episode;

interface Actions {
  onPlay: (episode: EpisodeNumber, intent: Intent) => void;
  onMark: (episodes: EpisodeNumber[], watched: boolean) => void;
}

export function EpisodesSection({
  ref,
  show,
  version,
  status,
  refresh,
  episodes,
  instead,
  saved,
  progress,
  onPlay,
  onMark,
}: Actions & {
  ref: Ref<HTMLElement>;
  /** Names the show for what is chosen on the list. */
  show: string;
  /** The switch between sub and dub. */
  version: ReactNode;
  /** How many there are. */
  status: ReactNode;
  refresh: ReactNode;
  episodes: EpisodeNumber[] | undefined;
  /** What stands where the list would be, while there is none. */
  instead: ReactNode;
  saved: readonly CatalogEpisode[];
  /** Of the list entry. Undefined for a show that is on no list. */
  progress: number | undefined;
}) {
  const { t } = useTranslation('show');
  // What is ticked. Null outside the select mode.
  const [chosen, setChosen] = useState<ReadonlySet<EpisodeNumber> | null>(null);
  const listed = instead ? undefined : episodes;
  const picked = listed?.filter((episode) => chosen?.has(episode)) ?? [];

  const markPicked = (watched: boolean) => {
    onMark(picked, watched);
    setChosen(null);
  };

  return (
    <section ref={ref} aria-labelledby="episodes" className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-4">
        <h2 id="episodes" className="text-title">
          {t('episodes')}
        </h2>
        {version}
        <Button
          variant="ghost"
          icon={<ListChecks />}
          disabled={!listed?.length}
          onClick={() => setChosen(chosen ? null : new Set())}
        >
          {chosen ? t('select_done') : t('select')}
        </Button>
        {status}
        {refresh}
      </div>

      {chosen && listed && (
        <div className="flex flex-wrap items-center gap-2">
          <p role="status" className="me-2 text-text-secondary">
            {t('selected', { count: picked.length })}
          </p>
          <Button icon={<Eye />} disabled={picked.length === 0} onClick={() => markPicked(true)}>
            {t('mark_watched')}
          </Button>
          <Button icon={<EyeOff />} disabled={picked.length === 0} onClick={() => markPicked(false)}>
            {t('mark_unwatched')}
          </Button>
        </div>
      )}

      {listed && progress !== undefined && (
        <Offer show={show} episodes={listed} saved={saved} progress={progress} onMark={onMark} />
      )}

      {instead ||
        (listed && (
          <List
            show={show}
            episodes={listed}
            saved={saved}
            chosen={chosen}
            onChoose={(episode) => {
              const next = new Set(chosen);
              if (!next.delete(episode)) next.add(episode);
              setChosen(next);
            }}
            onPlay={onPlay}
            onMark={onMark}
          />
        ))}
    </section>
  );
}

/** "Mark episodes 4–8 as watched too?", after a later one was marked. */
function Offer({
  show,
  episodes,
  saved,
  progress,
  onMark,
}: {
  show: string;
  episodes: EpisodeNumber[];
  saved: readonly CatalogEpisode[];
  progress: number;
  onMark: Actions['onMark'];
}) {
  const { t } = useTranslation('show');
  const declined = useShowStore((state) => state.declined[show]);
  const missing = unwatchedBelow(episodes, saved, progress);
  const asked = missing.join(' ');
  if (missing.length === 0 || asked === declined) return null;

  return (
    <div role="status" className="flex flex-wrap items-center gap-2 rounded-md bg-surface-2 p-3">
      <p className="me-auto">
        {missing.length === 1
          ? t('offer.one', { number: missing[0] })
          : t('offer.many', { from: missing[0], to: missing[missing.length - 1] })}
      </p>
      <Button onClick={() => onMark(missing, true)}>{t('offer.accept')}</Button>
      <Button variant="ghost" onClick={() => useShowStore.getState().decline(show, asked)}>
        {t('offer.dismiss')}
      </Button>
    </div>
  );
}

function List({
  show,
  episodes,
  saved,
  chosen,
  onChoose,
  onPlay,
  onMark,
}: Actions & {
  show: string;
  episodes: EpisodeNumber[];
  saved: readonly CatalogEpisode[];
  chosen: ReadonlySet<EpisodeNumber> | null;
  onChoose: (episode: EpisodeNumber) => void;
}) {
  const { t } = useTranslation('show');
  const rows = new Map(saved.map((row) => [row.episode, row]));
  const range = useShowStore((state) => state.ranges[show]);
  const [reveal, setReveal] = useState<{ key: string }>();
  const groups = Math.ceil(episodes.length / RANGE);
  // Until one is chosen: the group that holds what would be played next.
  const next = nextUp(episodes, saved)?.episode;
  const current = Math.min(range ?? Math.floor(Math.max(0, episodes.indexOf(next ?? '')) / RANGE), groups - 1);
  const group = episodes.slice(current * RANGE, (current + 1) * RANGE);

  const row = (episode: EpisodeNumber) => {
    const kept = rows.get(episode);
    // In progress is where playing it would go on; a watched one is just watched.
    const stopped = kept && !kept.watched && kept.resume_at !== null && kept.duration ? kept : undefined;
    return (
      <EpisodeRow
        number={episode}
        watched={kept?.watched}
        progress={stopped && stopped.position / stopped.duration!}
        facts={
          stopped && t('stopped_at', { position: clockTime(stopped.position), duration: clockTime(stopped.duration!) })
        }
        selected={chosen ? chosen.has(episode) : undefined}
        onClick={() => (chosen ? onChoose(episode) : onPlay(episode, 'saved'))}
        actions={
          !chosen && (
            <Menu trigger={<IconButton label={t('row.menu', { number: episode })} icon={<EllipsisVertical />} />}>
              <MenuItem icon={<Play />} onClick={() => onPlay(episode, 'saved')}>
                {t('row.play')}
              </MenuItem>
              <MenuItem icon={<RotateCcw />} onClick={() => onPlay(episode, 'beginning')}>
                {t('from_beginning')}
              </MenuItem>
              <MenuItem icon={kept?.watched ? <EyeOff /> : <Eye />} onClick={() => onMark([episode], !kept?.watched)}>
                {kept?.watched ? t('row.mark_unwatched') : t('row.mark_watched')}
              </MenuItem>
              <MenuItem
                icon={<ListChecks />}
                onClick={() =>
                  onMark(
                    episodes.slice(0, episodes.indexOf(episode) + 1).filter((one) => !rows.get(one)?.watched),
                    true,
                  )
                }
              >
                {t('row.mark_up_to')}
              </MenuItem>
            </Menu>
          )
        }
      />
    );
  };

  const list = (
    <VirtualRows label={t('episodes')} items={group} keyOf={itself} rowHeight={ROW_HEIGHT} reveal={reveal}>
      {row}
    </VirtualRows>
  );
  if (groups < 2) return list;

  const choose = (group: number) => useShowStore.getState().setRange(show, group);
  return (
    <>
      <Jump
        episodes={episodes}
        onJump={(episode) => {
          choose(Math.floor(episodes.indexOf(episode) / RANGE));
          setReveal({ key: episode });
        }}
      />
      <Tabs
        label={t('ranges')}
        tabs={Array.from({ length: groups }, (_, at) => ({
          value: String(at),
          label: t('range', {
            from: episodes[at * RANGE],
            to: episodes[Math.min((at + 1) * RANGE, episodes.length) - 1],
          }),
        }))}
        value={String(current)}
        onChange={(value) => {
          setReveal(undefined);
          choose(Number(value));
        }}
      >
        {list}
      </Tabs>
    </>
  );
}

function Jump({ episodes, onJump }: { episodes: EpisodeNumber[]; onJump: (episode: EpisodeNumber) => void }) {
  const { t } = useTranslation('show');
  const [text, setText] = useState('');
  const [unknown, setUnknown] = useState<string>();
  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    const episode = text.trim();
    if (!episode) return;
    if (!episodes.includes(episode)) return setUnknown(episode);
    onJump(episode);
    setText('');
  };

  return (
    <form onSubmit={submit} className="w-fit">
      <Input
        label={t('jump')}
        hideLabel
        placeholder={t('jump')}
        inputMode="decimal"
        value={text}
        onValueChange={(next) => {
          setText(next);
          setUnknown(undefined);
        }}
        error={unknown === undefined ? undefined : t('jump_none', { number: unknown })}
      />
    </form>
  );
}
