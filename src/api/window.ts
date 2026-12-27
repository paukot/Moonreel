// SPDX-License-Identifier: GPL-3.0-or-later
import { getCurrentWindow } from '@tauri-apps/api/window';

export async function toggleFullscreen(): Promise<void> {
  const window = getCurrentWindow();
  await window.setFullscreen(!(await window.isFullscreen()));
}
