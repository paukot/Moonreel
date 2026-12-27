// SPDX-License-Identifier: GPL-3.0-or-later
// What the setup asks the host for. Each is asked once: a step that is entered again shows
// the answer it had.
import { queryOptions } from '@tanstack/react-query';
import type { SelfTest } from '../../api/bindings/SelfTest';
import { commands } from '../../api/commands';

export const setupTestQuery = queryOptions({
  queryKey: ['engine_self_test'],
  queryFn: commands.engine_self_test,
  staleTime: Infinity,
  refetchOnMount: false,
  retryOnMount: false,
});

export const passed = (test: SelfTest | undefined) => Boolean(test && !test.steps.some((step) => step.error));

export const historyPreviewQuery = queryOptions({
  queryKey: ['history_import_anicli', 'setup'],
  queryFn: () => commands.history_import_anicli(true),
  staleTime: Infinity,
  refetchOnMount: false,
  retryOnMount: false,
});
