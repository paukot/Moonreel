// SPDX-License-Identifier: GPL-3.0-or-later
// Whether the video has the whole screen, which the window manager may change as well.
import { useCallback, useEffect, useRef, useState } from 'react';
import { isFullscreen, setFullscreen, toggleFullscreen } from '../../api/window';

export function useFullWindow() {
  const [fullWindow, setFullWindow] = useState(false);
  const now = useRef(false);
  useEffect(() => {
    now.current = fullWindow;
  }, [fullWindow]);

  useEffect(() => {
    let alive = true;
    // Whoever had the app on the whole screen before keeps it after.
    let before = false;
    const read = async () => {
      const full = await isFullscreen();
      if (alive) setFullWindow(full);
      return full;
    };
    void read().then((full) => {
      before = full;
    });
    const onResize = () => void read();
    window.addEventListener('resize', onResize);
    return () => {
      alive = false;
      window.removeEventListener('resize', onResize);
      if (now.current && !before) void setFullscreen(false);
    };
  }, []);

  const toggle = useCallback(() => {
    setFullWindow((full) => !full);
    void toggleFullscreen();
  }, []);
  const leave = useCallback(() => {
    setFullWindow(false);
    void setFullscreen(false);
  }, []);

  return { fullWindow, toggle, leave };
}
