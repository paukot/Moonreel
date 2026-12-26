// SPDX-License-Identifier: GPL-3.0-or-later
// The score, the dates, the rewatches and the notes of a show on a list (docs/02,
// Watchlist).
import { useLayoutEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { LibraryPatch } from '../api/bindings/LibraryPatch';
import type { LibraryState } from '../api/bindings/LibraryState';
import { toIpcError } from '../api/ipc';
import { errorText } from '../app/errorText';
import { titleLang } from '../features/show/facts';
import { Button } from './ui/Button';
import { Checkbox } from './ui/Checkbox';
import { Dialog, DialogClose, type DialogProps } from './ui/Dialog';
import { Input } from './ui/Input';
import { Slider } from './ui/Slider';

/** The slider counts in half steps of 10, and a score is kept out of 100. */
const STEP = 5;
const MIDDLE = 50;
const MOST_REWATCHES = 9999;

/** A day that there is, written year-month-day. */
function isDay(text: string) {
  const day = new Date(`${text}T00:00:00Z`);
  return /^\d{4}-\d{2}-\d{2}$/.test(text) && !Number.isNaN(day.getTime()) && day.toISOString().startsWith(text);
}

/**
 * Whether a field holds text it cannot give, such as half a date. It is asked for each field,
 * touched or not: one that was empty stays empty, and so tells of no change.
 */
const unreadable = (field: HTMLInputElement | null) => field?.validity.badInput === true;

/** What was typed into a date field: the day, null for none, or undefined for neither. */
function day(text: string): string | null | undefined {
  if (text === '') return null;
  return isDay(text) ? text : undefined;
}

function times(text: string): number | undefined {
  const count = Number(text);
  return /^\d*$/.test(text) && count <= MOST_REWATCHES ? count : undefined;
}

/** What was touched. What was not shows the entry as it is now, and is not sent. */
interface Draft {
  score?: number | null;
  started?: string;
  finished?: string;
  rewatches?: string;
  notes?: string;
}

type Errors = Partial<Record<'started' | 'finished' | 'rewatches', true>>;

export function ScoreDatesDialog({
  title,
  entry,
  open,
  onOpenChange,
  onSave,
  returnFocus,
}: {
  title: string;
  entry: LibraryState;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /**
   * Nothing once it is stored. Else why not, which is said in the dialog, or by `tell` when
   * there is no dialog any more.
   */
  onSave: (patch: LibraryPatch) => Promise<{ error: unknown; tell: () => void } | undefined>;
  returnFocus?: DialogProps['returnFocus'];
}) {
  const { t, i18n } = useTranslation(['library', 'common']);
  const [draft, setDraft] = useState<Draft>({});
  const [errors, setErrors] = useState<Errors>({});
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState<{ error: unknown }>();
  // Whether there is still a dialog to close, or to say something in.
  const shown = useRef(false);
  useLayoutEffect(() => {
    shown.current = open;
    return () => {
      shown.current = false;
    };
  }, [open]);
  const startedField = useRef<HTMLInputElement>(null);
  const finishedField = useRef<HTMLInputElement>(null);
  const rewatchesField = useRef<HTMLInputElement>(null);
  const change = (next: Draft) => {
    setDraft((before) => ({ ...before, ...next }));
    setErrors({});
  };

  const score = draft.score === undefined ? entry.score : draft.score;
  const steps = score === null ? 0 : Math.round(score / STEP);
  const points = (half: number) =>
    t('score.value', {
      score: new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 1 }).format(half / 2),
    });
  const started = draft.started ?? entry.started_on ?? '';
  const finished = draft.finished ?? entry.finished_on ?? '';
  const rewatches = draft.rewatches ?? String(entry.rewatches);

  async function save() {
    setFailed(undefined);
    const patch: LibraryPatch = {};
    const wrong: Errors = {};
    if (draft.score !== undefined) patch.score = draft.score;
    const dates = [
      ['started', 'started_on', startedField],
      ['finished', 'finished_on', finishedField],
    ] as const;
    for (const [name, key, field] of dates) {
      const drafted = draft[name];
      const typed = unreadable(field.current) ? undefined : drafted === undefined ? undefined : day(drafted);
      if (typed !== undefined) patch[key] = typed;
      else if (unreadable(field.current) || drafted !== undefined) wrong[name] = true;
    }
    const count = draft.rewatches === undefined ? undefined : times(draft.rewatches);
    if (unreadable(rewatchesField.current) || (draft.rewatches !== undefined && count === undefined)) {
      wrong.rewatches = true;
    } else if (count !== undefined) patch.rewatches = count;
    if (draft.notes !== undefined) patch.notes = draft.notes.trim() ? draft.notes : null;
    setErrors(wrong);
    if (Object.keys(wrong).length) return;
    if (!Object.keys(patch).length) return onOpenChange(false);
    setSaving(true);
    const failure = await onSave(patch);
    setSaving(false);
    if (!shown.current) failure?.tell();
    else if (failure) setFailed(failure);
    else onOpenChange(false);
  }

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={t('score.title')}
      returnFocus={returnFocus}
      actions={
        <>
          {/* With the buttons, which stay in view however far the fields are scrolled. */}
          {failed && (
            <p role="alert" className="w-full text-danger">
              {errorText(toIpcError(failed.error)).body}
            </p>
          )}
          <DialogClose render={<Button />}>{t('common:cancel')}</DialogClose>
          <Button variant="primary" loading={saving} onClick={() => void save()}>
            {t('score.save')}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        <p lang={titleLang(title)} className="text-text-secondary">
          {title}
        </p>
        <div className="flex flex-col gap-1">
          <p className="flex flex-wrap justify-between gap-2 text-label text-text-secondary">
            <span>{t('score.score')}</span>
            <span className="text-numeric text-text">{score === null ? t('score.none') : points(steps)}</span>
          </p>
          <Slider
            label={t('score.score')}
            value={steps}
            max={100 / STEP}
            valueText={score === null ? () => t('score.none') : points}
            onChange={(next) => change({ score: next * STEP })}
            onCommit={(next) => change({ score: next * STEP })}
          />
          <Checkbox
            label={t('score.none')}
            checked={score === null}
            onChange={(none) => change({ score: none ? null : (entry.score ?? MIDDLE) })}
          />
        </div>
        <div className="flex flex-wrap gap-4">
          <Input
            ref={startedField}
            type="date"
            className="min-w-40 flex-1"
            label={t('score.started')}
            value={started}
            onChange={(event) => change({ started: event.target.value })}
            error={errors.started && t('score.wrong_date')}
          />
          <Input
            ref={finishedField}
            type="date"
            className="min-w-40 flex-1"
            label={t('score.finished')}
            value={finished}
            onChange={(event) => change({ finished: event.target.value })}
            error={errors.finished && t('score.wrong_date')}
          />
        </div>
        <Input
          ref={rewatchesField}
          type="number"
          min={0}
          max={MOST_REWATCHES}
          className="w-40"
          label={t('score.rewatches')}
          value={rewatches}
          onChange={(event) => change({ rewatches: event.target.value })}
          error={errors.rewatches && t('score.wrong_count', { most: MOST_REWATCHES })}
        />
        <Input
          lines={3}
          label={t('score.notes')}
          hint={t('score.notes_hint')}
          value={draft.notes ?? entry.notes ?? ''}
          onChange={(event) => change({ notes: event.target.value })}
        />
      </div>
    </Dialog>
  );
}
