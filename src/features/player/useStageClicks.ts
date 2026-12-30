// SPDX-License-Identifier: GPL-3.0-or-later
// A click on the picture pauses, two do something else: the first waits for the second.
import { useCallback, useEffect, useRef, type MouseEvent } from 'react';
import { sendPlayer } from './play';

const SECOND_CLICK_MS = 220;

export function useStageClicks(onDouble: () => void) {
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);

  const onClick = useCallback((event: MouseEvent) => {
    clearTimeout(timer.current);
    if (event.detail > 1) return;
    timer.current = setTimeout(() => void sendPlayer('toggle_pause'), SECOND_CLICK_MS);
  }, []);
  const onDoubleClick = useCallback(() => {
    clearTimeout(timer.current);
    onDouble();
  }, [onDouble]);

  return { onClick, onDoubleClick };
}
