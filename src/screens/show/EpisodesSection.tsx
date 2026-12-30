// SPDX-License-Identifier: GPL-3.0-or-later
// The episode list of a show page (docs/02, Show page, Episode list).
import { EllipsisVertical, Eye, EyeOff, FolderOpen, ListChecks, Play, RotateCcw } from 'lucide-react';
import { useLayoutEffect, useRef, useState, type ReactNode, type Ref, type SubmitEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { CatalogEpisode } from '../../api/bindings/CatalogEpisode';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import type { LocalMediaFile } from '../../api/bindings/LocalMediaFile';
import type { PictureSource } from '../../api/images';
import { commands } from '../../api/commands';
import { uncovered } from '../../components/uncovered';
import { EpisodeRow } from '../../components/EpisodeRow';
import { ContextMenu } from '../../components/ui/ContextMenu';
import { Button } from '../../components/ui/Button';
import { IconButton } from '../../components/ui/IconButton';
import { Input } from '../../components/ui/Input';
import { Menu, MenuItem, MenuSeparator, MenuSubmenu } from '../../components/ui/Menu';
import { Tabs } from '../../components/ui/Tabs';
import { VirtualRows } from '../../components/VirtualRows';
import type { How, Intent } from '../../features/player/play';
import { PlayWith } from '../../features/player/PlayWith';
import { unwatchedBelow } from '../../features/show/marks';
import { nextUp } from '../../features/show/nextUp';
import { useShowStore } from '../../features/show/store';
import { clockTime } from '../../features/time';

const ROW_HEIGHT = 44;
const ROW_HEIGHT_THUMB = 64;
const RANGE = 100;
const itself = (episode: EpisodeNumber) => episode;

interface Actions {
  onPlay: (episode: EpisodeNumber, intent: Intent, how?: How) => void;
  onMark: (episodes: EpisodeNumber[], watched: boolean) => void;
}

export function EpisodesSection({
  ref,
  show,
  status,
  episodes,
  thumbnails,
  episodeDetails,
  filesByEpisode,
  instead,
  saved,
  settled,
  progress,
  onPlay,
  onMark,
}: Actions & {
  ref: Ref<HTMLElement>;
  show: string;
  status: ReactNode;
  episodes: EpisodeNumber[] | undefined;
  /** Optional map of episode number to 16:9 frame preview URL. */
  thumbnails?: ReadonlyMap<EpisodeNumber, PictureSource>;
  /** Optional map of episode number to AniList/Kitsu title & synopsis. */
  episodeDetails?: ReadonlyMap<EpisodeNumber, { title?: string | null; synopsis?: string | null }>;
  /** Optional map of episode number to all local files (for variants & Reveal in Folder). */
  filesByEpisode?: ReadonlyMap<EpisodeNumber, readonly LocalMediaFile[]>;
  instead: ReactNode;
  saved: readonly CatalogEpisode[];
  settled: boolean;
  progress: number | undefined;
}) {
  const { t } = useTranslation('show');
  const [chosen, setChosen] = useState<ReadonlySet<EpisodeNumber> | null>(null);
  const [unwatchedOnly, setUnwatchedOnly] = useState(false);
  const watchedSet = new Set(saved.filter((ep) => ep.watched).map((ep) => ep.episode));
  const rawListed = instead ? undefined : episodes;
  const listed = rawListed && unwatchedOnly ? rawListed.filter((ep) => !watchedSet.has(ep)) : rawListed;
  const picked = listed?.filter((episode) => chosen?.has(episode)) ?? [];
  const select = useRef<HTMLButtonElement>(null);

  const markPicked = (watched: boolean) => {
    onMark(picked, watched);
    setChosen(null);
    select.current?.focus();
  };

  return (
    <section ref={ref} aria-labelledby="episodes" className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-4">
        <h2 id="episodes" tabIndex={-1} className="text-title">
          {t('episodes')}
        </h2>
        <Button
          ref={select}
          variant="ghost"
          icon={<ListChecks />}
          disabled={!rawListed?.length}
          onClick={() => setChosen(chosen ? null : new Set())}
        >
          {chosen ? t('select_done') : t('select')}
        </Button>
        {rawListed && rawListed.length > 0 && watchedSet.size > 0 && (
          <Button
            variant={unwatchedOnly ? 'secondary' : 'ghost'}
            icon={<EyeOff />}
            aria-pressed={unwatchedOnly}
            onClick={() => setUnwatchedOnly((v) => !v)}
          >
            {t('unwatched_only')}
          </Button>
        )}
        {status}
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

      {instead ||
        (listed &&
          (listed.length === 0 ? (
            <div className="flex flex-wrap items-center gap-3 rounded-lg border border-border bg-surface-2 px-4 py-4 text-text-secondary">
              <span>{t('unwatched_empty')}</span>
              {unwatchedOnly && (
                <Button variant="ghost" onClick={() => setUnwatchedOnly(false)}>
                  {t('unwatched_only')}
                </Button>
              )}
            </div>
          ) : (
            <List
              show={show}
              episodes={listed}
              thumbnails={thumbnails}
              episodeDetails={episodeDetails}
              filesByEpisode={filesByEpisode}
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
            />
          )))}

      {listed && progress !== undefined && (
        <Offer show={show} episodes={listed} saved={saved} progress={progress} onMark={onMark} />
      )}
    </section>
  );
}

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

const RING = 4;

function Question({ text, onAccept, onDismiss }: { text: string; onAccept: () => void; onDismiss: () => void }) {
  const { t } = useTranslation('show');
  const box = useRef<HTMLDivElement>(null);
  const row = useRef<Element>(null);

  useLayoutEffect(() => {
    const question = box.current!;
    const list = question.parentElement!;
    let frame = 0;
    const note = (focused: Element | null) => {
      const item = focused?.closest('[role="listitem"]');
      if (!item || !list.contains(item)) return;
      row.current = item;
      if (!focused!.matches(':focus-visible')) return;
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        const main = question.closest('main')!;
        const { top, bottom } = item.getBoundingClientRect();
        const under = bottom + RING - question.getBoundingClientRect().top;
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
  thumbnails,
  episodeDetails,
  filesByEpisode,
  saved,
  settled,
  chosen,
  onChoose,
  onPlay,
  onMark,
}: Actions & {
  show: string;
  episodes: EpisodeNumber[];
  thumbnails?: ReadonlyMap<EpisodeNumber, PictureSource>;
  episodeDetails?: ReadonlyMap<EpisodeNumber, { title?: string | null; synopsis?: string | null }>;
  filesByEpisode?: ReadonlyMap<EpisodeNumber, readonly LocalMediaFile[]>;
  saved: readonly CatalogEpisode[];
  settled: boolean;
  chosen: ReadonlySet<EpisodeNumber> | null;
  onChoose: (episode: EpisodeNumber) => void;
}) {
  const { t } = useTranslation(['show', 'local']);
  const rows = new Map(saved.map((row) => [row.episode, row]));
  const range = useShowStore((state) => state.ranges[show]);
  const [reveal, setReveal] = useState<{ key: string }>();
  const groups = Math.max(1, Math.ceil(episodes.length / RANGE));
  const [first, setFirst] = useState<number>();
  const next = nextUp(episodes, saved)?.episode;
  const ofNext = Math.floor(Math.max(0, episodes.indexOf(next ?? '')) / RANGE);
  if (first === undefined && settled) setFirst(ofNext);
  const current = Math.max(0, Math.min(range ?? first ?? ofNext, groups - 1));
  const group = episodes.slice(current * RANGE, (current + 1) * RANGE);

  const row = (episode: EpisodeNumber) => {
    const kept = rows.get(episode);
    const stopped = kept && !kept.watched && kept.resume_at !== null && kept.duration ? kept : undefined;
    const epFiles = filesByEpisode?.get(episode) ?? [];
    const primaryFile = epFiles[0];
    const items = (
      <>
        <MenuItem icon={<Play />} onClick={() => onPlay(episode, 'saved')}>
          {t('row.play')}
        </MenuItem>
        <MenuItem icon={<RotateCcw />} onClick={() => onPlay(episode, 'beginning')}>
          {t('from_beginning')}
        </MenuItem>
        {epFiles.length > 1 && (
          <MenuSubmenu label={t('local:show.variants', { count: epFiles.length })}>
            {epFiles.map((file) => {
              const label =
                [file.variant, file.resolution, file.audio_tags, file.release_group].filter(Boolean).join(' · ') ||
                file.path.split(/[\\/]/).pop() ||
                String(file.id);
              return (
                <MenuItem key={file.id} icon={<Play />} onClick={() => onPlay(episode, 'saved', { file_id: file.id })}>
                  {label}
                </MenuItem>
              );
            })}
          </MenuSubmenu>
        )}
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
        <PlayWith onPick={(backend) => onPlay(episode, 'saved', { backend })} />
        {primaryFile && (
          <>
            <MenuSeparator />
            <MenuItem icon={<FolderOpen />} onClick={() => void commands.local_reveal_file(primaryFile.id)}>
              {t('local:show.reveal_folder')}
            </MenuItem>
          </>
        )}
      </>
    );
    const detail = episodeDetails?.get(episode);
    const fileTag = primaryFile
      ? [
          epFiles.length > 1 ? t('local:show.variants', { count: epFiles.length }) : null,
          primaryFile.resolution,
          primaryFile.audio_tags,
        ]
          .filter(Boolean)
          .join(' · ')
      : null;
    const stoppedText = stopped
      ? t('stopped_at', { position: clockTime(stopped.position), duration: clockTime(stopped.duration!) })
      : null;
    const rowFacts = [stoppedText, fileTag].filter(Boolean).join(' · ') || undefined;
    return (
      <EpisodeRow
        number={episode}
        title={detail?.title ?? undefined}
        synopsis={detail?.synopsis ?? undefined}
        thumbnail={thumbnails?.get(episode)}
        watched={kept?.watched}
        progress={stopped && stopped.position / stopped.duration!}
        facts={rowFacts}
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

  const hasThumbs = (thumbnails?.size ?? 0) > 0;
  const list = (
    <VirtualRows
      label={t('episodes')}
      items={group}
      keyOf={itself}
      rowHeight={hasThumbs ? ROW_HEIGHT_THUMB : ROW_HEIGHT}
      reveal={reveal}
    >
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
