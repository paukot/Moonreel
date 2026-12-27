// SPDX-License-Identifier: GPL-3.0-or-later
import { createContext } from 'react';

/** The ID of what a group says of all its settings, which each of them is described by. */
export const GroupNote = createContext<string | undefined>(undefined);
