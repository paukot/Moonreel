// SPDX-License-Identifier: GPL-3.0-or-later
// Live local-library scan progress pushed from the Rust host (`moonreel://library/scan-progress`).
import { useEffect } from 'react';
import { create } from 'zustand';
import type { ScanProgress } from '../../api/bindings/ScanProgress';
import { onHostEvent } from '../../api/events';

/** Most scans are over before they could be read of. */
const LASTING_MS = 1000;

interface ScanStore {
  progress: ScanProgress | null;
  /** Whether a scan runs for so long that it is shown. */
  lasting: boolean;
  setProgress: (progress: ScanProgress | null) => void;
}

export const useScanStore = create<ScanStore>((set) => ({
  progress: null,
  lasting: false,
  setProgress: (progress) => set({ progress }),
}));

/** For the whole app: the end of a scan has to be heard on the watch page too, which has no shell. */
export function useScanProgressListener() {
  useEffect(() => {
    let active = true;
    let clearTimer: ReturnType<typeof setTimeout> | undefined;
    let lastingTimer: ReturnType<typeof setTimeout> | undefined;

    const listening = onHostEvent('moonreel://library/scan-progress', (payload) => {
      if (!active) return;
      if (clearTimer) {
        clearTimeout(clearTimer);
        clearTimer = undefined;
      }
      if (payload.phase === 'done') {
        clearTimeout(lastingTimer);
        lastingTimer = undefined;
        useScanStore.setState({ progress: payload, lasting: false });
        clearTimer = setTimeout(() => {
          if (active) useScanStore.getState().setProgress(null);
        }, 1200);
      } else {
        lastingTimer ??= setTimeout(() => useScanStore.setState({ lasting: true }), LASTING_MS);
        useScanStore.getState().setProgress(payload);
      }
    });

    // Without it only the indicator is missing.
    listening.catch(() => undefined);

    return () => {
      active = false;
      if (clearTimer) clearTimeout(clearTimer);
      clearTimeout(lastingTimer);
      useScanStore.setState({ lasting: false });
      listening.then((stop) => stop()).catch(() => undefined);
    };
  }, []);
}
