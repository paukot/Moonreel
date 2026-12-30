// SPDX-License-Identifier: GPL-3.0-or-later
// The episode list of a show page (docs/02, Show page, Episodes).
import { ChevronDown, EllipsisVertical, Eye, EyeOff, FolderOpen, ListChecks, Play, RotateCcw } from 'lucide-react';
import { useId, useRef, useState, type ReactNode, type Ref, type SubmitEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { CatalogEpisode } from '../../api/bindings/CatalogEpisode';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import type { QueueItem } from '../../api/bindings/QueueItem';
import type { Relation } from '../../api/bindings/Relation';
import type { TitleLanguage } from '../../api/bindings/TitleLanguage';
import { commands } from '../../api/commands';
import { frameOf } from '../../api/images';
import { EpisodeRow } from '../../components/EpisodeRow';
import { Button } from '../../components/ui/Button';
import { ContextMenu } from '../../components/ui/ContextMenu';
import { IconButton } from '../../components/ui/IconButton';
import { Input } from '../../components/ui/Input';
import { Menu, MenuItem, MenuSeparator, MenuSubmenu } from '../../components/ui/Menu';
import { Select } from '../../components/ui/Select';
import { Tabs } from '../../components/ui/Tabs';
import { VirtualRows } from '../../components/VirtualRows';
import { fileName, fileTags } from '../../features/local/files';
import { useDiskCount } from '../../features/local/useDiskCount';
import { useLocalAvailabilityMap } from '../../features/local/queries';
import type { How, Intent } from '../../features/player/play';
import { PlayWith } from '../../features/player/PlayWith';
import { QueueItems } from '../../features/player/QueueItems';
import type { EpisodeWords, FilesByEpisode } from '../../features/show/episodes';
import { showTitle } from '../../features/show/facts';
import { nextUp } from '../../features/show/nextUp';
import { RELATIONS, sameStory } from '../../features/show/relations';
import { showPath } from '../../features/show/show';
import { useShowStore } from '../../features/show/store';
import { clockTime } from '../../features/time';
import { EarlierEpisodes } from './EarlierEpisodes';

/** First guesses, for a list with frames and for one without. */
const ROW_HEIGHT = { framed: 104, plain: 48 };
const RANGE = 100;
/** More ranges than these are a list to choose from, and not a row of tabs. */
const MOST_TABS = 12;
const itself = (episode: EpisodeNumber) => episode;

interface ListProps {
  show: string;
  episodes: EpisodeNumber[];
  files: FilesByEpisode;
  words: ReadonlyMap<EpisodeNumber, EpisodeWords>;
  /** How long an episode usually is, in minutes. */
  minutes: number | null | undefined;
  saved: readonly CatalogEpisode[];
  /** Whether `saved` is of this visit, and not left over from an earlier one. */
  settled: boolean;
  onPlay: (episode: EpisodeNumber, intent: Intent, how?: How) => void;
  onMark: (episodes: EpisodeNumber[], watched: boolean) => void;
  /** The episode as the queue takes it. */
  itemOf: (episode: EpisodeNumber) => QueueItem;
}

export function EpisodesSection({
  ref,
  instead,
  notice,
  seasons,
  progress,
  ...list
}: ListProps & {
  ref: Ref<HTMLElement>;
  /** Stands in the place of the list. */
  instead?: ReactNode;
  /** Stands above it. */
  notice?: ReactNode;
  seasons: ReactNode;
  progress: number | undefined;
}) {
  const { t } = useTranslation(['show', 'local']);
  const { show, episodes, files, saved, onMark } = list;
  const [chosen, setChosen] = useState<ReadonlySet<EpisodeNumber> | null>(null);
  const [unwatchedOnly, setUnwatchedOnly] = useState(false);
  const watched = new Set(saved.filter((one) => one.watched).map((one) => one.episode));
  const listed = unwatchedOnly ? episodes.filter((episode) => !watched.has(episode)) : episodes;
  const picked = listed.filter((episode) => chosen?.has(episode));
  const select = useRef<HTMLButtonElement>(null);

  const markPicked = (as: boolean) => {
    onMark(picked, as);
    setChosen(null);
    select.current?.focus();
  };

  return (
    <section ref={ref} aria-labelledby="episodes" className="flex flex-col gap-4">
      {/* The tab says it to the eye. */}
      <h2 id="episodes" tabIndex={-1} className="sr-only">
        {t('episodes')}
      </h2>
      <div className="flex flex-wrap items-center gap-2 empty:hidden">
        {seasons}
        {!instead && episodes.length > 0 && (
          <>
            <Button
              ref={select}
              variant="ghost"
              icon={<ListChecks />}
              onClick={() => setChosen(chosen ? null : new Set())}
            >
              {chosen ? t('select_done') : t('select')}
            </Button>
            {watched.size > 0 && (
              <Button
                variant={unwatchedOnly ? 'secondary' : 'ghost'}
                icon={<EyeOff />}
                aria-pressed={unwatchedOnly}
                onClick={() => setUnwatchedOnly(!unwatchedOnly)}
              >
                {t('unwatched_only')}
              </Button>
            )}
          </>
        )}
      </div>

      {notice}
      {instead}

      {!instead && chosen && (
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

      {!instead && listed.length > 0 && (
        <List
          {...list}
          episodes={listed}
          chosen={chosen}
          onChoose={(episode) => {
            const next = new Set(chosen);
            if (!next.delete(episode)) next.add(episode);
            setChosen(next);
          }}
        />
      )}
      {!instead && listed.length === 0 && episodes.length > 0 && (
        <div className="flex flex-wrap items-center gap-3 text-text-secondary">
          <p>{t('unwatched_empty')}</p>
          <Button onClick={() => setUnwatchedOnly(false)}>{t('show_all_episodes')}</Button>
        </div>
      )}

      {!instead && progress !== undefined && (
        // Only of what can be watched here: the others are not asked about.
        <EarlierEpisodes
          show={show}
          episodes={listed.filter((episode) => files.has(episode))}
          saved={saved}
          progress={progress}
          onMark={onMark}
        />
      )}
    </section>
  );
}

/** The other seasons, films and side stories of the same story, as a menu that leads to them. */
export function Seasons({ relations, language }: { relations: readonly Relation[]; language: TitleLanguage }) {
  const { t } = useTranslation(['show', 'common']);
  const navigate = useNavigate();
  const onDisk = useLocalAvailabilityMap();
  const diskCount = useDiskCount();
  const others = sameStory(relations);
  if (others.length === 0) return null;
  return (
    <Menu
      trigger={
        <Button>
          {t('seasons')}
          <ChevronDown />
        </Button>
      }
    >
      {others.map((other) => (
        <MenuItem
          key={other.anilist_id}
          note={[
            t(RELATIONS[other.relation as keyof typeof RELATIONS]),
            diskCount(onDisk.get(other.anilist_id)?.availability),
          ]
            .filter(Boolean)
            .join(', ')}
          onClick={() => void navigate(showPath({ anilist: other.anilist_id }))}
        >
          {showTitle({ ...other, title_native: null }, language) ?? t('untitled')}
        </MenuItem>
      ))}
    </Menu>
  );
}

function List({
  show,
  episodes,
  files,
  words,
  minutes,
  saved,
  settled,
  chosen,
  onChoose,
  onPlay,
  onMark,
  itemOf,
}: ListProps & {
  chosen: ReadonlySet<EpisodeNumber> | null;
  onChoose: (episode: EpisodeNumber) => void;
}) {
  const { t } = useTranslation(['show', 'local']);
  const label = useId();
  const marks = new Map(saved.map((one) => [one.episode, one]));
  const range = useShowStore((state) => state.ranges[show]);
  const [reveal, setReveal] = useState<{ key: string }>();
  const groups = Math.max(1, Math.ceil(episodes.length / RANGE));
  const [first, setFirst] = useState<number>();
  const here = episodes.filter((episode) => files.has(episode));
  const next = nextUp(here.length > 0 ? here : episodes, saved)?.episode;
  const ofNext = Math.floor(Math.max(0, episodes.indexOf(next ?? '')) / RANGE);
  if (first === undefined && settled) setFirst(ofNext);
  const current = Math.max(0, Math.min(range ?? first ?? ofNext, groups - 1));
  const group = episodes.slice(current * RANGE, (current + 1) * RANGE);
  const framed = here.length > 0;

  const row = (episode: EpisodeNumber) => {
    const kept = marks.get(episode);
    const stopped = kept && !kept.watched && kept.resume_at !== null && kept.duration ? kept : undefined;
    const cuts = files.get(episode) ?? [];
    const file = cuts[0];
    const variants = t('local:show.variants', { count: cuts.length });
    const items = (
      <>
        {file && (
          <>
            <MenuItem icon={<Play />} onClick={() => onPlay(episode, 'saved')}>
              {t('row.play')}
            </MenuItem>
            <MenuItem icon={<RotateCcw />} onClick={() => onPlay(episode, 'beginning')}>
              {t('from_beginning')}
            </MenuItem>
            <QueueItems item={itemOf(episode)} />
          </>
        )}
        {cuts.length > 1 && (
          <MenuSubmenu label={variants}>
            {cuts.map((cut) => (
              <MenuItem key={cut.id} icon={<Play />} onClick={() => onPlay(episode, 'saved', { file_id: cut.id })}>
                {[cut.variant, ...fileTags(cut)].filter(Boolean).join(', ') || fileName(cut)}
              </MenuItem>
            ))}
          </MenuSubmenu>
        )}
        <MenuItem icon={kept?.watched ? <EyeOff /> : <Eye />} onClick={() => onMark([episode], !kept?.watched)}>
          {kept?.watched ? t('row.mark_unwatched') : t('row.mark_watched')}
        </MenuItem>
        <MenuItem
          icon={<ListChecks />}
          onClick={() =>
            onMark(
              episodes.slice(0, episodes.indexOf(episode) + 1).filter((one) => !marks.get(one)?.watched),
              true,
            )
          }
        >
          {t('row.mark_up_to')}
        </MenuItem>
        {file && (
          <>
            <PlayWith onPick={(backend) => onPlay(episode, 'saved', { backend })} />
            <MenuSeparator />
            <MenuItem icon={<FolderOpen />} onClick={() => void commands.local_reveal_file(file.id)}>
              {t('local:show.reveal_folder')}
            </MenuItem>
          </>
        )}
      </>
    );
    const said = words.get(episode);
    const facts = [
      stopped && t('stopped_at', { position: clockTime(stopped.position), duration: clockTime(stopped.duration!) }),
      cuts.length > 1 && variants,
      file?.resolution,
      file?.audio_tags,
    ];
    return (
      <EpisodeRow
        roomy
        framed={framed}
        absent={!file}
        number={episode}
        title={said?.title ?? undefined}
        synopsis={said?.synopsis ?? undefined}
        thumbnail={file && frameOf(file.id)}
        length={minutes ? t('minutes', { number: minutes }) : undefined}
        watched={kept?.watched}
        progress={stopped && stopped.position / stopped.duration!}
        facts={facts.filter((fact): fact is string => !!fact)}
        selected={chosen ? chosen.has(episode) : undefined}
        onClick={() => (chosen ? onChoose(episode) : onPlay(episode, 'saved'))}
        actions={
          !chosen && (
            <Menu
              trigger={
                <IconButton
                  data-episode-menu={episode}
                  label={t('row.menu', { number: episode })}
                  icon={<EllipsisVertical />}
                />
              }
            >
              {items}
            </Menu>
          )
        }
        wrap={
          chosen
            ? undefined
            : (main) => (
                <ContextMenu menu={items} className="flex min-w-0 flex-1">
                  {main}
                </ContextMenu>
              )
        }
      />
    );
  };

  const list = (
    <VirtualRows
      label={t('episodes')}
      items={group}
      keyOf={itself}
      rowHeight={framed ? ROW_HEIGHT.framed : ROW_HEIGHT.plain}
      reveal={reveal}
    >
      {row}
    </VirtualRows>
  );
  if (groups < 2) return list;

  const choose = (group: number) => useShowStore.getState().setRange(show, group);
  const ranges = Array.from({ length: groups }, (_, at) => ({
    value: String(at),
    label: t('range', {
      from: episodes[at * RANGE],
      to: episodes[Math.min((at + 1) * RANGE, episodes.length) - 1],
    }),
  }));
  const turnTo = (value: string) => {
    setReveal(undefined);
    choose(Number(value));
  };
  const jump = (
    <Jump
      episodes={episodes}
      onJump={(episode) => {
        choose(Math.floor(episodes.indexOf(episode) / RANGE));
        setReveal({ key: episode });
      }}
    />
  );
  if (groups > MOST_TABS) {
    return (
      <>
        <div className="flex flex-wrap items-start gap-2">
          <span id={label} className="sr-only">
            {t('ranges')}
          </span>
          <Select aria-labelledby={label} value={String(current)} options={ranges} onChange={turnTo} />
          {jump}
        </div>
        {list}
      </>
    );
  }
  return (
    <>
      {jump}
      <Tabs label={t('ranges')} tabs={ranges} value={String(current)} onChange={turnTo}>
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
