// SPDX-License-Identifier: GPL-3.0-or-later
// The days the history is grouped by: those of the computer's time zone, so that a day is
// as long as the clock makes it.
import { useEffect, useState } from 'react';

/** The same for two moments of one day. */
export const dayOf = (moment: Date) => `${moment.getFullYear()}-${moment.getMonth()}-${moment.getDate()}`;

export const dayBefore = (moment: Date) => new Date(moment.getFullYear(), moment.getMonth(), moment.getDate() - 1);

/** The current moment, told anew once the day is over. */
export function useToday(): Date {
  const [now, setNow] = useState(() => new Date());

  useEffect(() => {
    const tell = () => setNow(new Date());
    const midnight = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1).getTime();
    // Not less than a second: a timer may run out a little early.
    const timer = setTimeout(tell, Math.max(1000, midnight - Date.now()));
    // A computer that slept past midnight runs its timers late.
    document.addEventListener('visibilitychange', tell);
    window.addEventListener('focus', tell);
    return () => {
      clearTimeout(timer);
      document.removeEventListener('visibilitychange', tell);
      window.removeEventListener('focus', tell);
    };
  }, [now]);

  return now;
}
