// SPDX-License-Identifier: GPL-3.0-or-later

/** The first sentence of a point of the changelog, and what follows it. */
export function inSentences(point: string): [first: string, rest?: string] {
  const [, first, rest] = /^(.+?[.!?])\s+(\p{Lu}.*)$/u.exec(point) ?? [];
  return first === undefined ? [point] : [first, rest];
}
