// SPDX-License-Identifier: GPL-3.0-or-later
import { House, Search } from 'lucide-react';

/** The screens of the rail that exist, in the order of docs/02. */
export const RAIL = [
  { path: '/', label: 'home', Icon: House },
  { path: '/search', label: 'search', Icon: Search },
] as const;
