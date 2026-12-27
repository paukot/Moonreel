// SPDX-License-Identifier: GPL-3.0-or-later
import { Fragment } from 'react';

/** Facts about one thing in one line, apart by room and not by a character (docs/17, G68). */
export function Facts({ facts }: { facts: readonly string[] }) {
  return facts.map((fact, at) => (
    <Fragment key={fact}>
      {/* The space is for whoever hears or copies the line. */}
      {at > 0 && ' '}
      <span className="not-last:me-2">{fact}</span>
    </Fragment>
  ));
}
