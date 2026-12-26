// SPDX-License-Identifier: GPL-3.0-or-later
// The queries more than one part of the app reads. Keys mirror command names.
import { useQuery } from '@tanstack/react-query';
import { commands } from '../api/commands';

export const useBootstrap = () => useQuery({ queryKey: ['app_bootstrap'], queryFn: commands.app_bootstrap });

export const useSettings = () => useQuery({ queryKey: ['settings_get_all'], queryFn: commands.settings_get_all });
