// SPDX-License-Identifier: GPL-3.0-or-later
import { create } from 'zustand';
import { toIpcError } from '../api/ipc';
import { showToast } from '../components/ui/toasts';
import type { Topic } from '../features/updates/state';
import { errorText } from './errorText';

interface BannerState {
  messages: string[];
  update: Topic | null;
}

export const useBannerStore = create<BannerState>(() => ({
  messages: [],
  update: null,
}));

export function toastError(error: unknown): void {
  const { title, body } = errorText(toIpcError(error));
  showToast({ level: 'danger', title, message: body });
}
