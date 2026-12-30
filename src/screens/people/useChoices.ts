// SPDX-License-Identifier: GPL-3.0-or-later
import { useSearchParams } from 'react-router';
import type { WorksSort } from '../../api/bindings/WorksSort';

/** The order of the shows, and the part of the page, are in the address: Back finds them again. */
export function useChoices() {
  const [address, setAddress] = useSearchParams();
  const set = (name: string, value: string | null) => {
    const next = new URLSearchParams(address);
    if (value === null) next.delete(name);
    else next.set(name, value);
    setAddress(next, { replace: true });
  };
  const sort: WorksSort = address.get('sort') === 'newest' ? 'newest' : 'popularity';
  return {
    sort,
    setSort: (next: WorksSort) => set('sort', next === 'newest' ? next : null),
    part: address.get('part'),
    setPart: (next: string | null) => set('part', next),
  };
}
