// SPDX-License-Identifier: GPL-3.0-or-later
import { createContext } from 'react';

/** jsdom has no layout: a test says how much room there is (docs/15, Frontend). */
export const ListSize = createContext<{ width: number; height: number } | undefined>(undefined);
