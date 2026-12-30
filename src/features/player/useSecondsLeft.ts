// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useState } from 'react';

/** Whole seconds left of an offer, counted down while there is one. */
export function useSecondsLeft(offer: { until: number; seconds: number } | null): number | undefined {
  const [now, setNow] = useState(() => Date.now());
  const until = offer?.until;
  useEffect(() => {
    if (until === undefined) return;
    const timer = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(timer);
  }, [until]);
  // Before the first tick the clock is older than the offer, which the full count bounds.
  return offer ? Math.min(offer.seconds, Math.max(Math.ceil((offer.until - now) / 1000), 0)) : undefined;
}
