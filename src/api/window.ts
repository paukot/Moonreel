// SPDX-License-Identifier: GPL-3.0-or-later
import { getCurrentWindow } from '@tauri-apps/api/window';

export async function isFullscreen(): Promise<boolean> {
  try {
    return await getCurrentWindow().isFullscreen();
  } catch {
    return false;
  }
}

export async function setFullscreen(fullscreen: boolean): Promise<void> {
  try {
    await getCurrentWindow().setFullscreen(fullscreen);
  } catch {
    // Non-Tauri browser/test environments have no native window.
  }
}

export async function toggleFullscreen(): Promise<boolean> {
  try {
    const window = getCurrentWindow();
    const next = !(await window.isFullscreen());
    await window.setFullscreen(next);
    return next;
  } catch {
    return false;
  }
}
