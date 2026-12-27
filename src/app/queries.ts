// SPDX-License-Identifier: GPL-3.0-or-later
// The queries more than one part of the app reads. Keys mirror command names.
import { queryOptions, useQuery } from '@tanstack/react-query';
import { commands } from '../api/commands';

export const useBootstrap = () => useQuery({ queryKey: ['app_bootstrap'], queryFn: commands.app_bootstrap });

export const settingsQuery = queryOptions({ queryKey: ['settings_get_all'], queryFn: commands.settings_get_all });

export const useSettings = () => useQuery(settingsQuery);

/** What could play here, and which of them a play would use now. */
export const backendsQuery = queryOptions({
  queryKey: ['player_list_backends'],
  queryFn: commands.player_list_backends,
});

export const useBackends = () => useQuery(backendsQuery);

/** Kept current by `moonreel://engine/status`. */
export const useEngineStatus = () => useQuery({ queryKey: ['engine_status'], queryFn: commands.engine_status });
