// SPDX-License-Identifier: GPL-3.0-or-later
// Everything that is kept of a show on a list, in one form (docs/02, List editor).
import { useQuery } from '@tanstack/react-query';
import { Trash2 } from 'lucide-react';
import { useId, useLayoutEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { EditedEntry } from '../../api/bindings/EditedEntry';
import type { LibraryPatch } from '../../api/bindings/LibraryPatch';
import type { LibraryStatus } from '../../api/bindings/LibraryStatus';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { useSettings } from '../../app/queries';
import { Facts } from '../../components/Facts';
import { Button } from '../../components/ui/Button';
import { Checkbox } from '../../components/ui/Checkbox';
import { Dialog, DialogClose, type DialogProps } from '../../components/ui/Dialog';
import { Input } from '../../components/ui/Input';
import { Select } from '../../components/ui/Select';
import { LIST_STATUSES, titleLang } from '../show/facts';
import { useNaming } from '../show/named';
import { useShowActions } from '../show/useShowActions';
import { TRACKER_NAMES } from '../trackers/names';
import { trackerAccountsQuery } from '../trackers/queries';
import { collectionsQuery } from './queries';
import { primaryOf } from './score';
import { ScoreField } from './ScoreField';

const MOST_REWATCHES = 9999;
const MOST_EPISODES = 100_000;
/** What AniList takes. */
const LONGEST_NOTES = 6000;

// Named in full, so that the check of the translation files finds them.
const PRIORITIES = [
  'library:editor.priority_low',
  'library:editor.priority_medium',
  'library:editor.priority_high',
] as const;

/** A day that there is, written year-month-day. */
function isDay(text: string) {
  const day = new Date(`${text}T00:00:00Z`);
  return /^\d{4}-\d{2}-\d{2}$/.test(text) && !Number.isNaN(day.getTime()) && day.toISOString().startsWith(text);
}

/** Today where the user is, written year-month-day. */
function today() {
  const now = new Date();
  return new Date(Date.UTC(now.getFullYear(), now.getMonth(), now.getDate())).toISOString().slice(0, 10);
}

/**
 * Whether a field holds text it cannot give, such as half a date. It is asked for each field,
 * touched or not: one that was empty stays empty, and so tells of no change.
 */
const unreadable = (field: HTMLElement | null) => field instanceof HTMLInputElement && field.validity.badInput;

function count(text: string, most: number): number | undefined {
  const number = Number(text);
  return /^\d*$/.test(text) && number <= most ? number : undefined;
}

const names = (text: string) => [...new Set(text.split(',').map((name) => name.trim()))].filter(Boolean).sort();

const same = (one: readonly string[], other: readonly string[]) =>
  one.length === other.length && one.every((name) => other.includes(name));

/** What was touched. What was not shows the entry as it is now, and is not sent. */
interface Draft {
  status?: LibraryStatus;
  progress?: string | undefined;
  score?: number | null;
  started?: string;
  finished?: string;
  rewatches?: string;
  notes?: string;
  collections?: string[];
  private?: boolean;
  hidden?: boolean;
  priority?: number;
  tags?: string;
}

type Counted = 'progress' | 'rewatches';
type Dated = 'started' | 'finished';
type Errors = Partial<Record<Counted | Dated, true>>;

export function ListEditor({
  edited: { show, entry, advanced_scores },
  open,
  onOpenChange,
  onRemove,
  returnFocus,
}: {
  edited: EditedEntry;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Asks whether to take the show off the list. */
  onRemove: () => void;
  returnFocus?: DialogProps['returnFocus'];
}) {
  const { t, i18n } = useTranslation(['library', 'common', 'nav', 'show']);
  const id = useId();
  const title = useNaming()(show.info, show.title);
  const { change: keep } = useShowActions({ anilist: show.anilist_id });
  const settings = useSettings().data;
  const accounts = useQuery(trackerAccountsQuery).data ?? [];
  const collections = useQuery(collectionsQuery).data ?? [];
  const has = (tracker: string) => accounts.some((account) => account.tracker === tracker);
  const sent = settings?.['trackers.sync_notes'] === true && accounts.length > 0;
  const total = show.info?.episodes_total ?? null;
  const most: Record<Counted, number> = { progress: total ?? MOST_EPISODES, rewatches: MOST_REWATCHES };

  const [draft, setDraft] = useState<Draft>({});
  const [errors, setErrors] = useState<Errors>({});
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState<{ error: unknown }>();
  const [another, setAnother] = useState('');
  // Whether there is still a dialog to close, or to say something in.
  const shown = useRef(false);
  useLayoutEffect(() => {
    shown.current = open;
    return () => {
      shown.current = false;
    };
  }, [open]);
  const fields = useRef<Partial<Record<Counted | Dated, HTMLElement | null>>>({});
  const change = (next: Draft) => {
    setDraft((before) => ({ ...before, ...next }));
    setErrors({});
  };

  const status = draft.status ?? entry?.status ?? 'planning';
  const now = {
    progress: draft.progress ?? String(entry?.progress ?? 0),
    rewatches: draft.rewatches ?? String(entry?.rewatches ?? 0),
    started: draft.started ?? entry?.started_on ?? '',
    finished: draft.finished ?? entry?.finished_on ?? '',
  };
  const score = draft.score === undefined ? (entry?.score ?? null) : draft.score;
  const chosen = draft.collections ?? entry?.collections ?? [];
  const known = [...new Set([...collections.map(({ name }) => name), ...chosen])];

  const startsAgain = (next: LibraryStatus) => next === 'rewatching' && !!entry && entry.status !== 'rewatching';

  function setStatus(next: LibraryStatus) {
    // Watching again begins at the first episode, and a change of mind brings back where it was.
    if (startsAgain(next)) change({ status: next, progress: '0' });
    else change({ status: next, ...(startsAgain(status) && draft.progress === '0' && { progress: undefined }) });
  }

  /** One more episode, with what the app does by itself when it is watched here. */
  function plusOne() {
    const before = count(now.progress, most.progress) ?? 0;
    const next: Draft = { progress: String(before + 1) };
    if (before === 0 && !now.started) next.started = today();
    if (total !== null && before + 1 >= total) {
      next.status = 'completed';
      if (!now.finished) next.finished = today();
      if (status === 'rewatching') next.rewatches = String((count(now.rewatches, MOST_REWATCHES) ?? 0) + 1);
    } else if (status === 'planning' || status === 'paused') next.status = 'watching';
    change(next);
  }

  function add() {
    const name = another.trim();
    setAnother('');
    if (name && !chosen.includes(name)) change({ collections: [...chosen, name] });
  }

  async function save() {
    setFailed(undefined);
    const patch: LibraryPatch = {};
    const wrong: Errors = {};
    if (!entry || (draft.status !== undefined && draft.status !== entry.status)) patch.status = status;
    if (draft.score !== undefined) patch.score = draft.score;
    for (const [name, key] of [
      ['started', 'started_on'],
      ['finished', 'finished_on'],
    ] as const) {
      const typed = draft[name];
      if (unreadable(fields.current[name] ?? null) || (typed && !isDay(typed))) wrong[name] = true;
      else if (typed !== undefined) patch[key] = typed || null;
    }
    for (const name of ['progress', 'rewatches'] as const) {
      const typed = draft[name] === undefined ? undefined : count(draft[name], most[name]);
      if (unreadable(fields.current[name] ?? null) || (draft[name] !== undefined && typed === undefined)) {
        wrong[name] = true;
      } else if (typed !== undefined) patch[name] = typed;
    }
    if (draft.notes !== undefined) patch.notes = draft.notes.trim() ? draft.notes : null;
    if (draft.collections && !same(draft.collections, entry?.collections ?? [])) patch.collections = draft.collections;
    if (draft.private !== undefined) patch.private = draft.private;
    if (draft.hidden !== undefined) patch.hidden_from_status_lists = draft.hidden;
    if (draft.priority !== undefined) patch.priority = draft.priority;
    if (draft.tags !== undefined) patch.tags = names(draft.tags);
    setErrors(wrong);
    if (Object.keys(wrong).length) return;
    if (!Object.keys(patch).length) return onOpenChange(false);
    setSaving(true);
    const failure = await keep(patch);
    setSaving(false);
    if (!shown.current) failure?.tell();
    else if (failure) setFailed(failure);
    else onOpenChange(false);
  }

  const date = (name: Dated, label: string) => (
    <Input
      ref={(field) => {
        fields.current[name] = field;
      }}
      type="date"
      className="min-w-40 flex-1"
      label={label}
      value={now[name]}
      onChange={(event) => change({ [name]: event.target.value })}
      error={errors[name] && t('score.wrong_date')}
    />
  );
  const number = (name: Counted, label: string, hint?: string) => (
    <Input
      ref={(field) => {
        fields.current[name] = field;
      }}
      type="number"
      min={0}
      max={most[name]}
      className="w-40"
      label={label}
      hint={hint}
      value={now[name]}
      onChange={(event) => change({ [name]: event.target.value })}
      error={errors[name] && t('score.wrong_count', { most: most[name] })}
    />
  );
  const services = new Intl.ListFormat(i18n.language).format(accounts.map(({ tracker }) => t(TRACKER_NAMES[tracker])));
  const parts = Object.entries(advanced_scores).flatMap(([name, value]) => (value ? [[name, value] as const] : []));

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={entry ? t('editor.title') : t('show:watchlist.add')}
      long
      staysOnOutsideClick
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
      <div className="flex flex-col gap-5">
        <p lang={titleLang(title)} className="text-text-secondary">
          {title}
        </p>

        <div className="flex flex-wrap items-start gap-4">
          <div className="flex flex-col gap-1">
            <span id={`${id}status`} className="text-label text-text-secondary">
              {t('editor.status')}
            </span>
            <Select
              aria-labelledby={`${id}status`}
              value={status}
              options={(Object.keys(LIST_STATUSES) as LibraryStatus[]).map((value) => ({
                value,
                label: t(LIST_STATUSES[value]),
              }))}
              onChange={setStatus}
            />
          </div>
          <div className="flex items-start gap-2">
            {number('progress', t('editor.progress'), total === null ? undefined : t('editor.of', { count: total }))}
            <Button
              className="mt-6"
              aria-label={t('editor.one_more')}
              disabled={(count(now.progress, most.progress) ?? 0) >= most.progress}
              onClick={plusOne}
            >
              {t('plus')}
            </Button>
          </div>
        </div>

        <div className="flex flex-col gap-2">
          <ScoreField
            scale={primaryOf(accounts, settings?.['trackers.primary'])?.score_format ?? 'half_steps'}
            value={score}
            onChange={(next) => change({ score: next })}
          />
          {parts.length > 0 && (
            <p className="text-caption text-text-secondary">
              {t('editor.advanced')} <Facts facts={parts.map(([name, value]) => t('editor.part', { name, value }))} />
            </p>
          )}
        </div>

        <div className="flex flex-wrap gap-4">
          {date('started', t('score.started'))}
          {date('finished', t('score.finished'))}
          {number('rewatches', t('score.rewatches'))}
        </div>

        <Input
          lines={3}
          label={t('score.notes')}
          hint={sent ? t('editor.notes_sent', { services }) : t('score.notes_hint')}
          maxLength={sent ? LONGEST_NOTES : undefined}
          value={draft.notes ?? entry?.notes ?? ''}
          onChange={(event) => change({ notes: event.target.value })}
        />

        <fieldset className="flex flex-col gap-1">
          <legend className="text-label text-text-secondary">{t('editor.collections')}</legend>
          <div className="flex flex-wrap gap-x-5">
            {known.map((name) => (
              <Checkbox
                key={name}
                label={name}
                checked={chosen.includes(name)}
                onChange={(on) =>
                  change({ collections: on ? [...chosen, name] : chosen.filter((other) => other !== name) })
                }
              />
            ))}
          </div>
          <form
            className="flex flex-wrap items-end gap-2"
            onSubmit={(event) => {
              event.preventDefault();
              add();
            }}
          >
            <Input
              label={t('editor.new_collection')}
              className="min-w-40 flex-1"
              value={another}
              maxLength={100}
              onChange={(event) => setAnother(event.target.value)}
            />
            <Button type="submit" disabled={!another.trim()}>
              {t('editor.add')}
            </Button>
          </form>
        </fieldset>

        {has('anilist') && (
          <fieldset className="flex flex-col">
            <legend className="text-label text-text-secondary">{t('nav:notifications.anilist')}</legend>
            <Checkbox
              label={t('editor.private')}
              checked={draft.private ?? entry?.private ?? false}
              onChange={(next) => change({ private: next })}
            />
            <Checkbox
              label={t('editor.hidden')}
              checked={draft.hidden ?? entry?.hidden_from_status_lists ?? false}
              onChange={(next) => change({ hidden: next })}
            />
          </fieldset>
        )}

        {has('mal') && (
          <fieldset className="flex flex-col gap-3">
            <legend className="mb-1 text-label text-text-secondary">{t('nav:notifications.mal')}</legend>
            <div className="flex flex-wrap items-start gap-4">
              <div className="flex flex-col gap-1">
                <span id={`${id}priority`} className="text-label text-text-secondary">
                  {t('editor.priority')}
                </span>
                <Select
                  aria-labelledby={`${id}priority`}
                  value={draft.priority ?? entry?.priority ?? 0}
                  options={PRIORITIES.map((key, value) => ({ value, label: t(key) }))}
                  onChange={(next) => change({ priority: next })}
                />
              </div>
              <Input
                className="min-w-40 flex-1"
                label={t('editor.tags')}
                hint={t('editor.tags_hint')}
                value={draft.tags ?? entry?.tags.join(', ') ?? ''}
                onChange={(event) => change({ tags: event.target.value })}
              />
            </div>
          </fieldset>
        )}

        {entry && (
          <Button variant="ghost" className="self-start" icon={<Trash2 />} onClick={onRemove}>
            {t('show:watchlist.remove')}
          </Button>
        )}
      </div>
    </Dialog>
  );
}
