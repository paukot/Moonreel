// SPDX-License-Identifier: GPL-3.0-or-later
// The now-playing bar and the resume question, wired to the session.
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { useNavigate } from 'react-router';
import type { PlayerSnapshot } from '../../api/bindings/PlayerSnapshot';
import { useBackends, useSettings } from '../../app/queries';
import { OpenTools } from '../setup/OpenTools';
import { NowPlayingBar } from '../../components/NowPlayingBar';
import { ResumePrompt } from '../../components/ResumePrompt';
import { downloadedFilesQuery } from '../downloads/queries';
import { showPath, wantedShow } from '../show/show';
import { playerName } from './names';
import { sendPlayer, start } from './play';
import { usePlayerStore, type Wish } from './store';

/** Errors after which another player may do better. */
const OTHER_PLAYER = new Set(['player.no_backend', 'player.load_failed', 'player.stream_failed', 'player.file_failed']);

/** Errors after which playing the same again would only fail again. */
const NO_RETRY = new Set([
  'engine.no_sources',
  'engine.no_episodes',
  'engine.episode_not_released',
  'engine.invalid_episode',
  'engine.result_shifted',
]);

/** Whole seconds left of an offer, counted down while there is one. */
function useSecondsLeft(offer: { until: number; seconds: number } | null): number | undefined {
  const [now, setNow] = useState(() => Date.now());
  const until = offer?.until;
  useEffect(() => {
    if (until === undefined) return;
    const timer = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(timer);
  }, [until]);
  // Before the first tick the clock is older than the offer, which the full count bounds.
  return offer ? Math.min(offer.seconds, Math.max(Math.ceil((offer.until - now) / 1000), 0)) : undefined;
}

export function PlayerBar() {
  const snapshot = usePlayerStore((state) => state.snapshot);
  return snapshot && snapshot.state !== 'idle' ? <Session snapshot={snapshot} /> : null;
}

function Session({ snapshot }: { snapshot: PlayerSnapshot }) {
  const client = useQueryClient();
  const navigate = useNavigate();
  const offer = usePlayerStore((state) => state.offer);
  const asked = usePlayerStore((state) => state.asked);
  const seconds = useSecondsLeft(offer);
  const custom = useSettings().data?.['players.custom_name'];
  const backends = useBackends().data;

  // The session keeps the show, but goes on to other episodes and may learn the show's ID.
  const show =
    wantedShow(snapshot.anilist_id, null) ?? (asked?.session === snapshot.session_id ? asked.wish.show : null);
  // What the play asked for beyond the episode goes along when it is played again.
  const how = asked?.session === snapshot.session_id ? asked.wish : undefined;
  const wish: Wish | undefined = show
    ? {
        show,
        title: snapshot.title,
        episode: snapshot.episode,
        mode: snapshot.mode,
        backend: how?.backend,
        queue: snapshot.range ? how?.queue : undefined,
      }
    : undefined;
  const code = snapshot.error?.code;
  const canRetry = wish && code && !NO_RETRY.has(code) && (snapshot.error?.retryable || code === 'player.no_backend');
  const otherMode = snapshot.mode === 'sub' ? 'dub' : 'sub';
  const path = show ? showPath(show) : undefined;
  // Where the source cannot give it and the other version is on this computer, that one is
  // offered. It is never played without being asked for.
  const unreachable = code?.startsWith('engine.') === true && snapshot.anilist_id !== null;
  const downloaded =
    useQuery({
      ...downloadedFilesQuery(snapshot.anilist_id ?? undefined),
      enabled: unreachable,
      select: (files) =>
        files.some((file) => file.episode === snapshot.episode && file.mode === otherMode && !file.missing),
    }).data === true && unreachable;
  const playOther = wish && (() => void start(client, { ...wish, mode: otherMode }, snapshot.start));

  return (
    <NowPlayingBar
      snapshot={snapshot}
      offer={offer && seconds !== undefined ? { episode: offer.episode, seconds } : undefined}
      showPath={path}
      playerName={playerName(snapshot.backend, custom)}
      playWith={
        wish && code && OTHER_PLAYER.has(code)
          ? backends
              ?.filter((one) => one.available && one.backend !== snapshot.backend)
              .map(({ backend }) => ({
                backend,
                name: playerName(backend, custom),
                play: () => void start(client, { ...wish, backend }, snapshot.start),
              }))
          : undefined
      }
      toolsAction={snapshot.error && <OpenTools error={snapshot.error} />}
      onCommand={(command) => void sendPlayer(command)}
      onEpisodes={() => {
        if (path) void navigate(path, { state: { toEpisodes: true } });
      }}
      // The host says where it would go on: a new play repeats the start that was asked for, or
      // takes up where this one got to.
      onRetry={canRetry ? () => void start(client, wish, snapshot.start) : undefined}
      onOtherMode={
        playOther && (downloaded || code === 'engine.no_sources')
          ? { mode: otherMode, downloaded, play: playOther }
          : undefined
      }
      // The same is asked for again: the host finds the file gone and streams.
      onStream={wish && code === 'player.file_missing' ? () => void start(client, wish, snapshot.start) : undefined}
      onShowDownloads={code === 'player.file_failed' ? () => void navigate('/downloads/library') : undefined}
      onSearchAgain={
        code === 'engine.result_shifted'
          ? () => {
              void sendPlayer('stop');
              void navigate(`/search?${new URLSearchParams({ q: snapshot.title })}`);
            }
          : undefined
      }
    />
  );
}

export function ResumeQuestion() {
  const client = useQueryClient();
  const question = usePlayerStore((state) => state.question);
  if (!question) return null;
  const { position, ...wish } = question;

  return (
    <ResumePrompt
      // A new question counts from the start.
      key={`${wish.title}/${wish.episode}`}
      title={wish.title}
      episode={wish.episode}
      position={position}
      onResume={() => void start(client, wish, 'resume')}
      onStartOver={() => void start(client, wish, 'beginning')}
      onCancel={() => usePlayerStore.setState({ question: null })}
    />
  );
}
