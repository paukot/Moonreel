// SPDX-License-Identifier: GPL-3.0-or-later
// Live local-library scan progress pushed from the Rust host (`moonreel://library/scan-progress`).
import { useEffect } from 'react';
import { create } from 'zustand';
import type { ScanProgress } from '../../api/bindings/ScanProgress';
import { onHostEvent } from '../../api/events';

interface ScanStore {
  progress: ScanProgress | null;
  setProgress: (progress: ScanProgress | null) => void;
}

export const useScanStore = create<ScanStore>((set) => ({
  progress: null,
  setProgress: (progress) => set({ progress }),
}));

/** Subscribes once in the app shell to live local library scan progress events. */
export function useScanProgressListener() {
  useEffect(() => {
    let active = true;
    let clearTimer: ReturnType<typeof setTimeout> | undefined;

    const listening = onHostEvent('moonreel://library/scan-progress', (payload) => {
      if (!active) return;
      if (clearTimer) {
        clearTimeout(clearTimer);
        clearTimer = undefined;
      }
      if (payload.phase === 'done') {
        useScanStore.getState().setProgress(payload);
        clearTimer = setTimeout(() => {
          if (active) useScanStore.getState().setProgress(null);
        }, 1200);
      } else {
        useScanStore.getState().setProgress(payload);
      }
    });

    return () => {
      active = false;
      if (clearTimer) clearTimeout(clearTimer);
      listening.then((stop) => stop()).catch(() => undefined);
    };
  }, []);
}
