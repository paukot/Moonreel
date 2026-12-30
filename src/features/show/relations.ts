// SPDX-License-Identifier: GPL-3.0-or-later
// What another show is to one, in AniList's words and in ours. Named in full, so that the check
// of the translation files finds them.
import type { Relation } from '../../api/bindings/Relation';

export const RELATIONS = {
  PREQUEL: 'show:relation.prequel',
  SEQUEL: 'show:relation.sequel',
  SIDE_STORY: 'show:relation.side_story',
  PARENT: 'show:relation.parent',
  SPIN_OFF: 'show:relation.spin_off',
  ALTERNATIVE: 'show:relation.alternative',
  SUMMARY: 'show:relation.summary',
  CHARACTER: 'show:relation.character',
  COMPILATION: 'show:relation.compilation',
  CONTAINS: 'show:relation.contains',
  OTHER: 'show:relation.other',
} as const;

/** Those that tell the same story, in the order they are watched as far as AniList says. */
const SAME_STORY = ['PARENT', 'PREQUEL', 'SEQUEL', 'SIDE_STORY'];

export const sameStory = (relations: readonly Relation[]): Relation[] =>
  relations
    .filter(({ relation }) => SAME_STORY.includes(relation))
    .sort((one, other) => SAME_STORY.indexOf(one.relation) - SAME_STORY.indexOf(other.relation));
