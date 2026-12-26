// SPDX-License-Identifier: GPL-3.0-or-later
// The now-playing bar and the resume question, wired to the session.
import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { useNavigate } from 'react-router';
import type { PlayerSnapshot } from '../../api/bindings/PlayerSnapshot';
import { NowPlayingBar } from '../../components/NowPlayingBar';
import { ResumePrompt } from '../../components/ResumePrompt';
import { showPath, wantedShow } from '../show/show';
import { sendPlayer, start } from './play';
import { usePlayerStore, type Wish } from './store';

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

  // The session keeps the show, but goes on to other episodes and may learn the show's ID.
  const show =
    wantedShow(snapshot.anilist_id, null) ?? (asked?.session === snapshot.session_id ? asked.wish.show : null);
  const wish: Wish | undefined = show
    ? { show, title: snapshot.title, episode: snapshot.episode, mode: snapshot.mode }
    : undefined;
  const code = snapshot.error?.code;
  const canRetry = wish && code && !NO_RETRY.has(code) && (snapshot.error?.retryable || code === 'player.no_backend');
  const otherMode = snapshot.mode === 'sub' ? 'dub' : 'sub';
  const path = show ? showPath(show) : undefined;

  return (
    <NowPlayingBar
      snapshot={snapshot}
      offer={offer && seconds !== undefined ? { episode: offer.episode, seconds } : undefined}
      showPath={path}
      playerName={snapshot.backend}
      onCommand={(command) => void sendPlayer(command)}
      onEpisodes={() => {
        if (path) void navigate(path, { state: { toEpisodes: true } });
      }}
      onRetry={
        canRetry
          ? // Nothing is saved for a show without an ID, so it goes on where it was.
            () => void start(client, wish, snapshot.anilist_id === null ? { seconds: snapshot.position } : 'resume')
          : undefined
      }
      onOtherMode={
        wish && code === 'engine.no_sources'
          ? { mode: otherMode, play: () => void start(client, { ...wish, mode: otherMode }, 'resume') }
          : undefined
      }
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
