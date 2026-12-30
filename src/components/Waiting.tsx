// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

/** A quick answer shows nothing first, and a slow one says what is waited for (docs/02). */
const SKELETON_AFTER_MS = 400;
const WORDS_AFTER_MS = 8000;

function useAfter(ms: number): boolean {
  const [passed, setPassed] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setPassed(true), ms);
    return () => clearTimeout(timer);
  }, [ms]);
  return passed;
}

// Named in full, so that the check of the translation files finds them.
const WAITING = { source: 'asking_source', anilist: 'asking_anilist', mal: 'asking_mal', computer: 'loading' } as const;

/**
 * Drawn while something is loading. `children` are the shapes of what comes, `on` what is
 * waited for.
 */
export function Waiting({
  on = 'source',
  wordless,
  children,
}: {
  on?: keyof typeof WAITING;
  /** For one of several that wait for the same, another of which says so. */
  wordless?: boolean;
  children: ReactNode;
}) {
  const { t } = useTranslation();
  const shapes = useAfter(SKELETON_AFTER_MS);
  const words = useAfter(WORDS_AFTER_MS);

  return (
    <div aria-busy="true" className="flex flex-col gap-4">
      {shapes && children}
      {words && !wordless && <p className="text-text-muted">{t(WAITING[on])}</p>}
    </div>
  );
}
