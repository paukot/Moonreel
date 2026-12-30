// SPDX-License-Identifier: GPL-3.0-or-later
import { create } from 'zustand';
import type { Topic } from '../features/updates/state';

interface BannerState {
  update: Topic | null;
}

export const useBannerStore = create<BannerState>(() => ({
  update: null,
}));
