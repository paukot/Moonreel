// SPDX-License-Identifier: GPL-3.0-or-later
// The whole interface of an external player (docs/02, External playback). It draws a session
// and says what was asked for; whoever owns the session does it.
import { CircleAlert, Ellipsis, Pause, Play, SkipBack, SkipForward, Square, Volume2, VolumeX, X } from 'lucide-react';
import { useLayoutEffect, useRef, type KeyboardEvent, type MouseEvent, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { SPEEDS } from '../features/player/speeds';
import { Link } from 'react-router';
import type { Backend } from '../api/bindings/Backend';
import type { EpisodeNumber } from '../api/bindings/EpisodeNumber';
import type { Mode } from '../api/bindings/Mode';
import type { PlayerCommand } from '../api/bindings/PlayerCommand';
import type { PlayerSnapshot } from '../api/bindings/PlayerSnapshot';
import type { SegmentKind } from '../api/bindings/SegmentKind';
import { errorText } from '../app/errorText';
import { ReportError } from '../features/diagnostics/ReportError';
import { InstallCommand } from './InstallCommand';
import { clockTime, spokenTime } from '../features/time';
import { Facts } from './Facts';
import { Button } from './ui/Button';
import { Checkbox } from './ui/Checkbox';
import { IconButton } from './ui/IconButton';
import { Menu, MenuItem } from './ui/Menu';
import { Popover, PopoverClose } from './ui/Popover';
import { RadioGroup } from './ui/RadioGroup';
import { Slider } from './ui/Slider';
import { Spinner } from './ui/Spinner';
import { useFocusAfter } from './useHeldFocus';

// Each key in full: `i18n:check` finds only what is written out.
const INTRO = { skip: 'skip.intro', offered: 'skip.offered_intro', mark: 'marks.intro' } as const;
const OUTRO = { skip: 'skip.outro', offered: 'skip.offered_outro', mark: 'marks.outro' } as const;
const RECAP = { skip: 'skip.recap', offered: 'skip.offered_recap', mark: 'marks.recap' } as const;
/** What is said of each kind of segment, to a user who knows three sorts of them. */
const WORDS = {
  op: INTRO,
  mixed_op: INTRO,
  ed: OUTRO,
  mixed_ed: OUTRO,
  recap: RECAP,
} satisfies Record<SegmentKind, unknown>;

/**
 * For a button that takes the focus of the one that was pressed: the repeats of a held key belong
 * to that press. Enter alone clicks with every repeat, and Tab, held, has to go on.
 */
const ignoreHeldEnter = (event: KeyboardEvent) => {
  if (event.repeat && event.key === 'Enter') event.preventDefault();
};

/** For one that takes its place too, where the second click of a double click lands. */
const ownPress = (act: () => void) => ({
  onClick: (event: MouseEvent) => {
    if (event.detail <= 1) act();
  },
  onKeyDown: ignoreHeldEnter,
});

export interface NowPlayingBarProps {
  snapshot: PlayerSnapshot;
  /** The next episode that is counted down to. */
  offer?: { episode: EpisodeNumber; seconds: number };
  /** The show page. Without it the title is no link. */
  showPath?: string;
  /** How the player is called, such as "mpv". */
  playerName: string;
  /** Other players to try where this one failed, each to play the episode again. */
  playWith?: { backend: Backend; name: string; play: () => void }[];
  onCommand: (command: PlayerCommand) => void;
  onEpisodes: () => void;
  /** Left out where trying again cannot help. */
  onRetry?: () => void;
  /** The other version, where this one cannot be had. */
  onOtherMode?: { mode: Mode; downloaded: boolean; play: () => void };
  /** Where the downloaded file is gone. */
  onStream?: () => void;
  /** Where the downloaded file does not play. */
  onShowDownloads?: () => void;
  onSearchAgain?: () => void;
  /** The way to where a tool that the error is about can be mended. */
  toolsAction?: ReactNode;
}

export function NowPlayingBar(props: NowPlayingBarProps) {
  const { t } = useTranslation(['player', 'show', 'common']);
  const { snapshot, offer } = props;
  const section = useRef<HTMLElement>(null);
  // Controls come and go with the session. The focus one of them takes along stays in the bar.
  const holding = useFocusAfter(() => section.current?.querySelector<HTMLElement>('[data-takes-focus]'));
  const said = useRef<HTMLParagraphElement>(null);
  // Toasts keep clear of the bar, which takes as many rows as it needs.
  useLayoutEffect(() => {
    const bar = section.current;
    if (!bar) return;
    const { style } = document.documentElement;
    const tell = () => style.setProperty('--now-playing-height', `${bar.offsetHeight}px`);
    const observer = new ResizeObserver(tell);
    observer.observe(bar, { box: 'border-box' });
    tell();
    return () => {
      observer.disconnect();
      style.removeProperty('--now-playing-height');
    };
  }, []);
  // A player that cannot be controlled, while it plays and while it is asked about.
  const mayAsk = snapshot.asks_if_watched || (snapshot.state === 'playing' && !snapshot.capabilities.control);
  const question = snapshot.asks_if_watched ? t('bar.mark_watched', { episode: snapshot.episode }) : '';
  // After the hook above, which may take the focus to the question: then it is read from there,
  // and is not said here too.
  useLayoutEffect(() => {
    if (!said.current) return;
    const read = section.current?.querySelector('[data-takes-focus]') === document.activeElement;
    said.current.textContent = read ? '' : question;
  }, [question]);

  return (
    <section
      ref={section}
      {...holding}
      aria-label={t('bar.label')}
      className="flex min-h-16 shrink-0 flex-wrap items-center gap-3 bg-surface-4 px-4 py-2 text-text shadow-raised light:border-t light:border-border"
    >
      {snapshot.state === 'error' ? (
        <Failed {...props} />
      ) : snapshot.state === 'resolving' || snapshot.state === 'loading' ? (
        <>
          <Spinner />
          <Title {...props} />
          <p role="status" className="min-w-0 grow basis-48 text-text-secondary">
            {/* Takes the focus from a control of the episode that is being left. Not the button
                beside it: a second press of the same key would end the session. */}
            <span data-takes-focus="" tabIndex={-1} className="rounded-sm">
              {t(snapshot.state === 'resolving' ? 'bar.resolving' : 'bar.loading')}
            </span>
          </p>
          <Button onClick={() => props.onCommand('stop')}>{t('common:cancel')}</Button>
        </>
      ) : snapshot.asks_if_watched ? (
        <Question {...props} />
      ) : snapshot.state === 'ended' && offer ? (
        <>
          <Title {...props} />
          <p className="min-w-0 grow basis-48 text-end">{t('bar.next_in', { ...offer })}</p>
          {/* Not the gold one: the screen above has its own. */}
          <Button data-takes-focus="" {...ownPress(() => props.onCommand('next'))}>
            {t('bar.play_now')}
          </Button>
          <Button variant="ghost" onClick={() => props.onCommand('cancel_auto_next')}>
            {t('common:cancel')}
          </Button>
        </>
      ) : snapshot.capabilities.control ? (
        <Controls {...props} />
      ) : (
        <>
          <Title {...props} />
          <p className="min-w-0 grow basis-48 text-text-secondary">
            {/* A lost connection says why there are no controls. */}
            {snapshot.error ? errorText(snapshot.error).body : t('bar.playing_in', { player: props.playerName })}
          </p>
          <Stop {...props} />
        </>
      )}
      {/* There before the question comes, or it would not be said. */}
      {mayAsk && <p ref={said} role="status" className="sr-only" />}
    </section>
  );
}

function Title({ snapshot, showPath }: NowPlayingBarProps) {
  const { t } = useTranslation(['show', 'player']);
  const { range } = snapshot;
  const words = (
    <>
      <span className="truncate text-label">{snapshot.title}</span>
      <span className="truncate text-caption text-text-muted">
        <Facts
          facts={[
            t('episode.number', { number: snapshot.episode }),
            ...(range ? [t('player:bar.range', { from: range.first, to: range.last })] : []),
          ]}
        />
      </span>
    </>
  );
  const look = 'flex max-w-1/4 min-w-24 flex-col rounded-sm';
  return showPath ? (
    <Link to={showPath} title={snapshot.title} className={`${look} hover:text-accent`}>
      {words}
    </Link>
  ) : (
    <span title={snapshot.title} className={look}>
      {words}
    </span>
  );
}

function Stop({ onCommand }: NowPlayingBarProps) {
  const { t } = useTranslation('player');
  return <IconButton label={t('bar.stop')} icon={<Square />} onClick={() => onCommand('stop')} />;
}

/**
 * After a player that does not say how far it got. No answer means no, which the host sees to.
 */
function Question(props: NowPlayingBarProps) {
  const { t } = useTranslation('player');
  const { snapshot, onCommand } = props;
  return (
    <>
      <Title {...props} />
      <p className="min-w-0 grow basis-48 text-end">
        {/* Takes the focus of Stop, which was there before. Not Yes or No: a second press of the
            same key would answer a question that was not read. */}
        <span data-takes-focus="" tabIndex={-1} className="rounded-sm">
          {t('bar.mark_watched', { episode: snapshot.episode })}
        </span>
      </p>
      {/* The second click of a double click on Stop may land here. */}
      <Button {...ownPress(() => onCommand({ answer_watched: true }))}>{t('bar.yes')}</Button>
      <Button variant="ghost" {...ownPress(() => onCommand({ answer_watched: false }))}>
        {t('bar.no')}
      </Button>
    </>
  );
}

function Controls(props: NowPlayingBarProps) {
  const { t } = useTranslation('player');
  const { snapshot, onCommand } = props;
  const { capabilities, position, duration } = snapshot;

  return (
    <>
      <Title {...props} />
      {capabilities.seek && duration !== null ? (
        <Slider
          label={t('bar.seek')}
          marks={snapshot.segments.map(({ kind, start, end }) => ({
            start,
            end,
            label: t(WORDS[kind].mark, { start: spokenTime(start), end: spokenTime(end) }),
          }))}
          className="min-w-24 flex-1"
          value={Math.min(position, duration)}
          max={duration}
          buffered={snapshot.buffered_until ?? undefined}
          valueText={(value) => t('bar.position', { position: spokenTime(value), duration: spokenTime(duration) })}
          onCommit={(value) => onCommand({ seek_to: value })}
        />
      ) : (
        <span className="flex-1" />
      )}
      <div className="flex items-center">
        <IconButton
          label={t('bar.previous')}
          icon={<SkipBack />}
          disabled={!snapshot.has_previous}
          onClick={() => onCommand('previous')}
        />
        <IconButton
          data-takes-focus=""
          label={t(snapshot.paused ? 'bar.play' : 'bar.pause')}
          icon={snapshot.paused ? <Play /> : <Pause />}
          onClick={() => onCommand('toggle_pause')}
          onKeyDown={ignoreHeldEnter}
        />
        <IconButton
          label={t('bar.next')}
          icon={<SkipForward />}
          disabled={!snapshot.has_next}
          onClick={() => onCommand('next')}
        />
      </div>
      {capabilities.position && (
        <p className="shrink-0 text-numeric">
          {clockTime(position)}
          {duration !== null && (
            <span className="text-text-muted"> {t('bar.duration', { duration: clockTime(duration) })}</span>
          )}
        </p>
      )}
      {/* There before there is anything to say, or it would not be said. */}
      <p role="status" className="sr-only">
        {snapshot.skip_offer && t(WORDS[snapshot.skip_offer.kind].offered)}
      </p>
      <div className="ms-auto flex items-center">
        <SkipSlot {...props} />
        <Popover label={t('more.label')} trigger={<IconButton label={t('more.label')} icon={<Ellipsis />} />}>
          <More {...props} />
        </Popover>
        <Stop {...props} />
      </div>
    </>
  );
}

/**
 * The place of [Skip …], held for as long as the file has segments, so that neither the seek bar
 * nor the transport buttons move when an offer comes or goes, and a press that comes too late
 * meets nothing.
 */
function SkipSlot({ snapshot, onCommand }: NowPlayingBarProps) {
  const { t } = useTranslation('player');
  const { segments, skip_offer: offer } = snapshot;
  if (segments.length === 0) return null;
  const labels = new Set(segments.map(({ kind }) => WORDS[kind].skip));

  return (
    <div className="me-2 grid">
      {/* Neither seen, pressed nor said: they give the place the width of the longest. */}
      {[...labels].map((label) => (
        <Button key={label} aria-hidden="true" tabIndex={-1} className="invisible [grid-area:1/1]">
          {t(label)}
        </Button>
      ))}
      {offer && (
        <Button className="[grid-area:1/1]" onClick={() => onCommand('skip_segment')}>
          {t(WORDS[offer.kind].skip)}
        </Button>
      )}
    </div>
  );
}

/** A quality as the source writes it, such as "1080p", for those that name a height. */
const height = (quality: string) => /^\d+/.exec(quality)?.[0];

function More({ snapshot, onCommand, onEpisodes }: NowPlayingBarProps) {
  const { t } = useTranslation('player');
  const { capabilities } = snapshot;
  const qualities = snapshot.qualities.filter(height);
  const box = useRef<HTMLDivElement>(null);
  // The offer can end while the menu is open, and the menu stays open.
  const holding = useFocusAfter(() => box.current?.querySelector<HTMLElement>('button, input'));

  return (
    <div ref={box} className="contents" {...holding}>
      {snapshot.skip_offer && (
        <PopoverClose>
          <Button onClick={() => onCommand('skip_segment')}>{t(WORDS[snapshot.skip_offer.kind].skip)}</Button>
        </PopoverClose>
      )}
      {capabilities.volume && (
        <div className="flex items-center gap-2">
          <IconButton
            label={t(snapshot.muted ? 'more.unmute' : 'more.mute')}
            icon={snapshot.muted ? <VolumeX /> : <Volume2 />}
            onClick={() => onCommand({ set_muted: !snapshot.muted })}
          />
          <Slider
            label={t('more.volume')}
            className="flex-1"
            value={snapshot.volume}
            max={100}
            onCommit={(value) => onCommand({ set_volume: value })}
          />
        </div>
      )}
      {capabilities.subtitles && (
        <>
          <Checkbox
            label={t('more.subtitles')}
            checked={snapshot.subtitles_available && snapshot.subtitles_visible}
            disabled={!snapshot.subtitles_available}
            onChange={(visible) => onCommand({ set_subtitles_visible: visible })}
          />
          {!snapshot.subtitles_available && <p className="text-caption text-text-muted">{t('more.no_subtitles')}</p>}
        </>
      )}
      {capabilities.quality_switch && qualities.length > 0 && (
        <RadioGroup
          label={t('more.quality')}
          options={qualities.map((quality) => ({ value: quality, label: quality }))}
          value={snapshot.quality}
          onChange={(quality) => onCommand({ set_quality: height(quality) ?? 'best' })}
        />
      )}
      {capabilities.speed && (
        <RadioGroup
          label={t('more.speed')}
          options={SPEEDS.map((speed) => ({ value: String(speed), label: t('more.times', { speed }) }))}
          value={String(snapshot.speed)}
          onChange={(speed) => onCommand({ set_speed: Number(speed) })}
        />
      )}
      <PopoverClose>
        <Button onClick={onEpisodes}>{t('more.episodes')}</Button>
      </PopoverClose>
    </div>
  );
}

const OTHER_VERSION = {
  streamed: { sub: 'bar.play_sub', dub: 'bar.play_dub' },
  downloaded: { sub: 'bar.play_downloaded_sub', dub: 'bar.play_downloaded_dub' },
} as const;

function Failed(props: NowPlayingBarProps) {
  const { t } = useTranslation(['player', 'common', 'errors', 'a11y']);
  const { snapshot, playWith, onRetry, onOtherMode, onStream, onShowDownloads, onSearchAgain, toolsAction, onCommand } =
    props;
  if (!snapshot.error) return null;
  const { body, code } = errorText(snapshot.error);
  const { command, family, reason } = snapshot.error.params ?? {};
  // A player that is there and does not play needs no command to install it.
  const advice =
    reason === 'not_installed'
      ? t('install.not_installed')
      : reason === 'too_old'
        ? t('install.too_old')
        : reason === 'not_started'
          ? t('install.not_started')
          : reason === 'flatpak_missing'
            ? t('install.flatpak_missing')
            : undefined;

  return (
    <>
      <CircleAlert className="text-danger" />
      <Title {...props} />
      <div role="alert" className="min-w-0 grow basis-64 wrap-anywhere">
        <p>{body}</p>
        {code && <p className="text-caption text-text-muted">{code}</p>}
        {snapshot.error.code === 'player.no_backend' &&
          (command ? (
            <InstallCommand command={String(command)} family={family} />
          ) : (
            advice && <p className="text-caption text-text-secondary">{advice}</p>
          ))}
      </div>
      <div className="ms-auto flex flex-wrap items-center gap-3">
        {onOtherMode && (
          <Button onClick={onOtherMode.play}>
            {t(OTHER_VERSION[onOtherMode.downloaded ? 'downloaded' : 'streamed'][onOtherMode.mode])}
          </Button>
        )}
        {onStream && <Button onClick={onStream}>{t('bar.stream')}</Button>}
        {onShowDownloads && <Button onClick={onShowDownloads}>{t('bar.show_downloads')}</Button>}
        {onSearchAgain && <Button onClick={onSearchAgain}>{t('bar.search_again')}</Button>}
        {onRetry && <Button onClick={onRetry}>{t('common:retry')}</Button>}
        {toolsAction}
        <ReportError code={snapshot.error.code} />
        {playWith && playWith.length > 0 && (
          <Menu trigger={<Button>{t('play_with')}</Button>}>
            {playWith.map(({ backend, name, play }) => (
              <MenuItem key={backend} onClick={play}>
                {name}
              </MenuItem>
            ))}
          </Menu>
        )}
        <IconButton label={t('a11y:dismiss')} icon={<X />} onClick={() => onCommand('stop')} />
      </div>
    </>
  );
}
