// SPDX-License-Identifier: GPL-3.0-or-later
import { useCallback, useEffect, useRef, useState, type RefObject } from 'react';

/** After the last move of the pointer over the video. */
const POINTER_MS = 200;
/** After a key, which often changes what only the controls show. */
const KEY_MS = 1500;

/** What keeps the controls: the pointer on one of the bars, a pressed slider, an open menu. */
const IN_USE = ':is(:hover, :active, :has(:active, [aria-expanded="true"]))';

/** Whether the controls over the video are on screen, which a playing video soon has to itself. */
export function useControlsShown(stage: RefObject<HTMLElement | null>, playing: boolean) {
  const [shown, setShown] = useState(true);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const until = useRef(0);

  const hideAfter = useCallback(
    (wait: number) => {
      // A pointer that trembles does not cut short what a key has shown.
      until.current = Math.max(until.current, Date.now() + wait);
      const look = () => {
        // Asked of the page, as neither a menu that closes nor a slider that is let go moves the pointer.
        if (stage.current?.querySelector(`[data-player-bar]${IN_USE}`)) timer.current = setTimeout(look, POINTER_MS);
        else setShown(false);
      };
      clearTimeout(timer.current);
      timer.current = setTimeout(look, until.current - Date.now());
    },
    [stage],
  );

  const reveal = useCallback(
    (wait: number) => {
      setShown(true);
      if (playing) hideAfter(wait);
    },
    [playing, hideAfter],
  );

  const [wasPlaying, setWasPlaying] = useState(playing);
  if (wasPlaying !== playing) {
    setWasPlaying(playing);
    if (playing) setShown(true);
  }
  useEffect(() => {
    if (!playing) return;
    hideAfter(POINTER_MS);
    return () => clearTimeout(timer.current);
  }, [playing, hideAfter]);

  return {
    shown: shown || !playing,
    byPointer: useCallback(() => reveal(POINTER_MS), [reveal]),
    byKey: useCallback(() => reveal(KEY_MS), [reveal]),
  };
}
