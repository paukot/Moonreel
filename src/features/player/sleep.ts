// SPDX-License-Identifier: GPL-3.0-or-later
// The choices of the sleep timer (docs/05, The sleep timer).
import { useTranslation } from 'react-i18next';
import type { SleepTimer } from '../../api/bindings/SleepTimer';

const MINUTES = [15, 30, 45, 60, 90] as const;
/** The value of a timer that runs: the minutes left of it are no choice of the list. */
const RUNS = 'runs';

export function useSleepChoices(sleep: SleepTimer | null) {
  const { t } = useTranslation('player');
  const left = sleep !== null && typeof sleep === 'object' ? sleep.minutes : undefined;
  return {
    /** Nothing while it is off. */
    says: sleep === null ? undefined : left === undefined ? t('sleep.episode') : t('sleep.left', { minutes: left }),
    value: sleep === null ? 'off' : left === undefined ? 'episode' : RUNS,
    options: [
      { value: 'off', label: t('sleep.off') },
      ...(left === undefined ? [] : [{ value: RUNS, label: t('sleep.left', { minutes: left }) }]),
      { value: 'episode', label: t('sleep.episode') },
      ...MINUTES.map((minutes) => ({ value: String(minutes), label: t('sleep.minutes', { minutes }) })),
    ],
  };
}

/** The command of a choice. None for the one that runs already. */
export function sleepCommand(value: string): { set_sleep_timer: SleepTimer | null } | undefined {
  if (value === RUNS) return undefined;
  if (value === 'off') return { set_sleep_timer: null };
  return { set_sleep_timer: value === 'episode' ? 'episode' : { minutes: Number(value) } };
}
