// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useEffectEvent, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { clockTime } from '../features/time';
import { Button } from './ui/Button';
import { Dialog } from './ui/Dialog';

/** Resume is chosen by itself after this (docs/02, Resume prompt). */
const ANSWERS_ITSELF_S = 10;

export function ResumePrompt({
  title,
  episode,
  position,
  onResume,
  onStartOver,
  onCancel,
}: {
  title: string;
  episode: string;
  /** Seconds. */
  position: number;
  onResume: () => void;
  onStartOver: () => void;
  /** Nothing is played. */
  onCancel: () => void;
}) {
  const { t } = useTranslation('player');
  const [left, setLeft] = useState(ANSWERS_ITSELF_S);
  const resume = useEffectEvent(onResume);

  useEffect(() => {
    if (left === 0) return resume();
    const timer = setTimeout(() => setLeft(left - 1), 1000);
    return () => clearTimeout(timer);
  }, [left]);

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onCancel();
      }}
      title={t('resume.title', { show: title, episode })}
      // Resume keeps the saved position, so the focus lands on it.
      focusPrimary
      actions={
        <>
          <Button onClick={onStartOver}>{t('resume.start_over')}</Button>
          <Button variant="primary" onClick={onResume}>
            {t('resume.resume')}
          </Button>
        </>
      }
    >
      <p>{t('resume.question', { time: clockTime(position) })}</p>
      <p className="text-text-muted tabular-nums">{t('resume.countdown', { seconds: left })}</p>
    </Dialog>
  );
}
