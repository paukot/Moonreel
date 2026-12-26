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

/** Drawn while something of the source is loading. `children` are the shapes of what comes. */
export function Waiting({ children }: { children: ReactNode }) {
  const { t } = useTranslation();
  const shapes = useAfter(SKELETON_AFTER_MS);
  const words = useAfter(WORDS_AFTER_MS);

  return (
    <div aria-busy="true" className="flex flex-col gap-4">
      {shapes && children}
      {words && <p className="text-text-muted">{t('asking_source')}</p>}
    </div>
  );
}
