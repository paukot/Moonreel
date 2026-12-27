// SPDX-License-Identifier: GPL-3.0-or-later
// The episode list of a show page with what is done to it (docs/02, Show page, Episode
// list).
import { Download, EllipsisVertical, Eye, EyeOff, ListChecks, Play, RotateCcw } from 'lucide-react';
import { useLayoutEffect, useRef, useState, type ReactNode, type Ref, type SubmitEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { CatalogEpisode } from '../../api/bindings/CatalogEpisode';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import { uncovered } from '../../components/uncovered';
import { EpisodeRow } from '../../components/EpisodeRow';
import { ContextMenu } from '../../components/ui/ContextMenu';
import { Button } from '../../components/ui/Button';
import { IconButton } from '../../components/ui/IconButton';
import { Input } from '../../components/ui/Input';
import { Menu, MenuItem } from '../../components/ui/Menu';
import { Tabs } from '../../components/ui/Tabs';
import { VirtualRows } from '../../components/VirtualRows';
import type { How, Intent } from '../../features/player/play';
import { PlayWith } from '../../features/player/PlayWith';
import { unwatchedBelow } from '../../features/show/marks';
import { nextUp } from '../../features/show/nextUp';
import { useShowStore } from '../../features/show/store';
import type { Ask } from '../../features/downloads/dialogStore';
import type { Marks } from '../../features/downloads/marks';
import { clockTime } from '../../features/time';

/** `controller:h-14` and the bar below a watched-in-part row make it taller; rows are measured. */
const ROW_HEIGHT = 44;
/** A longer list is cut into groups of this many. */
const RANGE = 100;

const itself = (episode: EpisodeNumber) => episode;

interface Actions {
  onPlay: (episode: EpisodeNumber, intent: Intent, how?: How) => void;
  onMark: (episodes: EpisodeNumber[], watched: boolean) => void;
  onDownload: (ask: Pick<Ask, 'choice' | 'episode' | 'selected' | 'returnFocus'>) => void;
}

export function EpisodesSection({
  ref,
  show,
  version,
  status,
  refresh,
  episodes,
  instead,
  notice,
  marks,
  incomplete,
  saved,
  settled,
  progress,
  onPlay,
  onMark,
  onDownload,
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
  /** What is said above the list. */
  notice?: ReactNode;
  marks: Marks;
  /** Those whose file is possibly incomplete. */
  incomplete: readonly EpisodeNumber[];
  saved: readonly CatalogEpisode[];
  /** Whether `saved` is this visit's own answer or it has failed, so that what follows from it can be decided. */
  settled: boolean;
  /** Of the list entry. Undefined for a show that is on no list. */
  progress: number | undefined;
}) {
  const { t } = useTranslation('show');
  // What is ticked. Null outside the select mode.
  const [chosen, setChosen] = useState<ReadonlySet<EpisodeNumber> | null>(null);
  const listed = instead ? undefined : episodes;
  const picked = listed?.filter((episode) => chosen?.has(episode)) ?? [];

  const select = useRef<HTMLButtonElement>(null);

  const markPicked = (watched: boolean) => {
    onMark(picked, watched);
    setChosen(null);
    // The bar goes, with the button that has the focus.
    select.current?.focus();
  };

  return (
    <section ref={ref} aria-labelledby="episodes" className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-4">
        <h2 id="episodes" tabIndex={-1} className="text-title">
          {t('episodes')}
        </h2>
        {version}
        <Button
          ref={select}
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
          <Button
            icon={<Download />}
            disabled={picked.length === 0}
            onClick={(event) => {
              const opener = event.currentTarget;
              onDownload({ choice: 'selected', selected: picked, returnFocus: () => opener });
            }}
          >
            {t('download_picked')}
          </Button>
        </div>
      )}

      {notice}

      {instead ||
        (listed && (
          <List
            show={show}
            episodes={listed}
            marks={marks}
            incomplete={incomplete}
            saved={saved}
            settled={settled}
            chosen={chosen}
            onChoose={(episode) => {
              const next = new Set(chosen);
              if (!next.delete(episode)) next.add(episode);
              setChosen(next);
            }}
            onPlay={onPlay}
            onMark={onMark}
            onDownload={onDownload}
          />
        ))}

      {listed && progress !== undefined && (
        <Offer show={show} episodes={listed} saved={saved} progress={progress} onMark={onMark} />
      )}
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
  const offered = missing.filter((episode) => !declined?.has(episode));
  if (offered.length === 0) return null;

  const [from, to] = [offered[0]!, offered[offered.length - 1]!];
  // A range says that every episode between its ends gets marked.
  const whole = missing.indexOf(to) - missing.indexOf(from) + 1 === offered.length;
  return (
    <Question
      text={
        offered.length === 1
          ? t('offer.one', { number: from })
          : whole
            ? t('offer.many', { from, to })
            : t('offer.count', { count: offered.length })
      }
      onAccept={() => onMark(offered, true)}
      onDismiss={() => useShowStore.getState().decline(show, offered)}
    />
  );
}

/** How far the focus ring reaches outside its row (styles/index.css). */
const RING = 4;

/**
 * The question, under the list and held in view, so that no row moves from under the pointer
 * as it comes. A focused row is never left under it (docs/14), and answering it moves neither
 * the focus out of view nor the page.
 */
function Question({ text, onAccept, onDismiss }: { text: string; onAccept: () => void; onDismiss: () => void }) {
  const { t } = useTranslation('show');
  const box = useRef<HTMLDivElement>(null);
  // The row the focus was last in.
  const row = useRef<Element>(null);

  useLayoutEffect(() => {
    const question = box.current!;
    const list = question.parentElement!;
    let frame = 0;
    const note = (focused: Element | null) => {
      const item = focused?.closest('[role="listitem"]');
      if (!item || !list.contains(item)) return;
      row.current = item;
      // A click shows no ring, and rows do not move under the pointer.
      if (!focused!.matches(':focus-visible')) return;
      cancelAnimationFrame(frame);
      // Once the browser has scrolled to what took the focus, if it was going to.
      frame = requestAnimationFrame(() => {
        const main = question.closest('main')!;
        const { top, bottom } = item.getBoundingClientRect();
        const under = bottom + RING - question.getBoundingClientRect().top;
        // A row scrolled out of view altogether is not the question's doing.
        if (under > 0 && top < main.getBoundingClientRect().bottom) main.scrollTop += under;
      });
    };
    const taken = (event: Event) => note(event.target as Element);
    list.addEventListener('focusin', taken);
    note(document.activeElement);
    return () => {
      list.removeEventListener('focusin', taken);
      cancelAnimationFrame(frame);
    };
  }, []);

  // The question goes with its buttons. The focus goes to a row in view: the one it was in,
  // or else the one nearest the question.
  const answer = (change: () => void) => {
    const question = box.current!;
    const view = uncovered(question.closest('main')!);
    const end = question.getBoundingClientRect().top;
    const inView = (item: Element) => {
      const { top, bottom } = item.getBoundingClientRect();
      return top >= view.top && bottom <= end;
    };
    const rows = [...question.parentElement!.querySelectorAll('[role="listitem"]')];
    const was = row.current;
    const next = was && rows.includes(was) && inView(was) ? was : (rows.filter(inView).at(-1) ?? rows.at(-1));
    next?.querySelector<HTMLElement>('button')?.focus({ preventScroll: true });
    change();
  };

  return (
    <div
      ref={box}
      role="status"
      className="sticky bottom-4 flex flex-wrap items-center gap-2 rounded-lg bg-surface-4 p-3 shadow-raised light:border light:border-border"
    >
      <p className="me-auto">{text}</p>
      <Button onClick={() => answer(onAccept)}>{t('offer.accept')}</Button>
      <Button variant="ghost" onClick={() => answer(onDismiss)}>
        {t('offer.dismiss')}
      </Button>
    </div>
  );
}

function List({
  show,
  episodes,
  marks,
  incomplete,
  saved,
  settled,
  chosen,
  onChoose,
  onPlay,
  onMark,
  onDownload,
}: Actions & {
  show: string;
  episodes: EpisodeNumber[];
  marks: Marks;
  incomplete: readonly EpisodeNumber[];
  saved: readonly CatalogEpisode[];
  settled: boolean;
  chosen: ReadonlySet<EpisodeNumber> | null;
  onChoose: (episode: EpisodeNumber) => void;
}) {
  const { t } = useTranslation('show');
  const rows = new Map(saved.map((row) => [row.episode, row]));
  const range = useShowStore((state) => state.ranges[show]);
  const [reveal, setReveal] = useState<{ key: string }>();
  const groups = Math.ceil(episodes.length / RANGE);
  // Until one is chosen: the group that held what would be played next as the list came. It
  // stays, or a mark would take the list away from under the user.
  const [first, setFirst] = useState<number>();
  const next = nextUp(episodes, saved)?.episode;
  const ofNext = Math.floor(Math.max(0, episodes.indexOf(next ?? '')) / RANGE);
  if (first === undefined && settled) setFirst(ofNext);
  const current = Math.min(range ?? first ?? ofNext, groups - 1);
  const group = episodes.slice(current * RANGE, (current + 1) * RANGE);

  const row = (episode: EpisodeNumber) => {
    const kept = rows.get(episode);
    const mark = marks[episode];
    // In progress is where playing it would go on; a watched one is just watched.
    const stopped = kept && !kept.watched && kept.resume_at !== null && kept.duration ? kept : undefined;
    // The same items for the button beside the row and for a right click or Shift+F10 on it.
    const items = (
      <>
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
        <MenuItem
          icon={<Download />}
          disabled={mark !== undefined}
          note={
            mark && t(mark === 'queued' || mark === 'downloading' ? 'row.already_queued' : 'row.already_downloaded')
          }
          onClick={() =>
            onDownload({
              choice: 'episode',
              episode,
              // The row may have been scrolled out of the list by then.
              returnFocus: () => document.querySelector<HTMLElement>(`[data-episode-menu="${episode}"]`),
            })
          }
        >
          {t('row.download')}
        </MenuItem>
        <PlayWith onPick={(backend) => onPlay(episode, 'saved', { backend })} />
      </>
    );
    return (
      <EpisodeRow
        number={episode}
        watched={kept?.watched}
        download={mark}
        incomplete={incomplete.includes(episode)}
        progress={stopped && stopped.position / stopped.duration!}
        facts={
          stopped && t('stopped_at', { position: clockTime(stopped.position), duration: clockTime(stopped.duration!) })
        }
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
        // The row's own menu stays outside, or its events would open this one over it. While
        // episodes are being chosen a row has neither.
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
