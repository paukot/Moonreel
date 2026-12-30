// SPDX-License-Identifier: GPL-3.0-or-later
import { useQuery } from '@tanstack/react-query';
import { useMemo, type ReactNode } from 'react';
import { AvailabilityMap, localAvailabilityQuery } from './queries';

/** Reads once what is on this computer, for every card within. */
export function LocalAvailability({ children }: { children: ReactNode }) {
  const { data } = useQuery(localAvailabilityQuery);
  const map = useMemo(() => new Map(data?.map((entry) => [entry.anilist_id, entry])), [data]);
  return <AvailabilityMap value={map}>{children}</AvailabilityMap>;
}
