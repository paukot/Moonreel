// SPDX-License-Identifier: GPL-3.0-or-later
import { create } from 'zustand';

/** Whether the top of a picture is behind the bar, which is clear over it and solid elsewhere. */
export const useBarStore = create<{ overArt: boolean }>(() => ({ overArt: false }));
