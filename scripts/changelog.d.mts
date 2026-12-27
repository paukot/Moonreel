// SPDX-License-Identifier: GPL-3.0-or-later
export interface ChangelogSection {
  kind: 'new' | 'improved' | 'fixed';
  points: string[];
}

export interface ChangelogEntry {
  /** Absent until the first tagged release. */
  version?: string;
  /** As `2026-12-26`. */
  date: string;
  intro: string[];
  sections: ChangelogSection[];
}

export function parseChangelog(text: string): ChangelogEntry[];
