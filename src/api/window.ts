// SPDX-License-Identifier: GPL-3.0-or-later
import { getCurrentWindow } from '@tauri-apps/api/window';

/** The window starts hidden (tauri.conf.json), so that no blank frame is seen. */
export const showWindow = () => getCurrentWindow().show();
