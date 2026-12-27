// SPDX-License-Identifier: GPL-3.0-or-later
import { useId } from 'react';

/** The cat on the moon of the app icon (DESIGN.md, Shapes), drawn in the text colour. */
export function Mark({ className }: { className?: string }) {
  const id = useId();
  return (
    <svg viewBox="160 160 704 704" aria-hidden="true" className={className} fill="currentColor">
      {/* As in src-tauri/icons/source/small.svg, whose larger cat stays clear in the top bar. */}
      <mask id={id}>
        <circle cx="512" cy="512" r="320" fill="white" />
        <circle cx="600" cy="370" r="290" fill="black" />
        <path
          d="M-92 40C-104 -56 -78 -112 -46 -140C-78 -162 -84 -208 -70 -290L-28 -254Q0 -261 28 -254L70 -290C84 -208 78 -162 46 -140C78 -112 104 -56 92 40Z"
          fill="white"
          transform="translate(590 690) scale(1.5)"
        />
      </mask>
      <rect width="1024" height="1024" mask={`url(#${id})`} />
    </svg>
  );
}
