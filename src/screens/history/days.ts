// SPDX-License-Identifier: GPL-3.0-or-later
// The days the history is grouped by: those of the computer's time zone, so that a day is
// as long as the clock makes it.
import { useEffect, useState } from 'react';

/** The same for two moments of one day. */
export const dayOf = (moment: Date) => `${moment.getFullYear()}-${moment.getMonth()}-${moment.getDate()}`;

export const dayBefore = (moment: Date) => new Date(moment.getFullYear(), moment.getMonth(), moment.getDate() - 1);

// How long one timer waits at most: it does not count the time the computer slept.
const LOOK_AGAIN_MS = 60_000;

/** The current moment, told anew once the day is over. */
export function useToday(): Date {
  const [now, setNow] = useState(() => new Date());

  useEffect(() => {
    // The same value while the day lasts, so that nothing is drawn again.
    const look = () =>
      setNow((known) => {
        const current = new Date();
        return dayOf(current) === dayOf(known) ? known : current;
      });
    let timer: ReturnType<typeof setTimeout>;
    const wait = () => {
      const today = new Date();
      const midnight = new Date(today.getFullYear(), today.getMonth(), today.getDate() + 1).getTime();
      // Not less than a second: a timer may run out a little early.
      timer = setTimeout(
        () => {
          look();
          wait();
        },
        Math.min(Math.max(1000, midnight - today.getTime()), LOOK_AGAIN_MS),
      );
    };
    wait();
    // A window that was away learns of a new day at once.
    document.addEventListener('visibilitychange', look);
    window.addEventListener('focus', look);
    return () => {
      clearTimeout(timer);
      document.removeEventListener('visibilitychange', look);
      window.removeEventListener('focus', look);
    };
  }, []);

  return now;
}
