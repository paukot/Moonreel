// SPDX-License-Identifier: GPL-3.0-or-later
// The log viewer: the newest entries of the log at a level or graver (docs/10, Logs).
import { useQuery } from '@tanstack/react-query';
import { useRef, useState, type ReactElement } from 'react';
import { useTranslation } from 'react-i18next';
import type { LogEntry } from '../../api/bindings/LogEntry';
import type { LogLevel } from '../../api/bindings/LogLevel';
import { commands } from '../../api/commands';
import { LoadError } from '../../components/LoadError';
import { useFocusAfter } from '../../components/useHeldFocus';
import { useHeldError } from '../../components/useHeldError';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { Select } from '../../components/ui/Select';
import { Skeleton } from '../../components/ui/Skeleton';
import { showToast } from '../../components/ui/toasts';

/** The words of the levels, the gravest first. */
export const LEVEL_NAMES = {
  error: 'advanced.level.error',
  warn: 'advanced.level.warn',
  info: 'advanced.level.info',
  debug: 'advanced.level.debug',
} as const satisfies Record<LogLevel, string>;
export const LEVELS = Object.keys(LEVEL_NAMES) as LogLevel[];

/** As the file has it, the oldest first. */
const asText = (entries: readonly LogEntry[]) =>
  entries
    .toReversed()
    .map(
      ({ at, level, module, text }) => `${new Date(at * 1000).toISOString()} ${level.toUpperCase()} ${module}: ${text}`,
    )
    .join('\n');

export function LogDialog({ trigger }: { trigger: ReactElement }) {
  const { t, i18n } = useTranslation(['settings', 'common', 'errors']);
  const [open, setOpen] = useState(false);
  const [level, setLevel] = useState<LogLevel>('info');
  const [opening, setOpening] = useState(0);
  const log = useQuery({
    queryKey: ['app_read_log', level],
    queryFn: () => commands.app_read_log(level),
    enabled: open,
    // Read anew each time, and not kept.
    gcTime: 0,
  });
  // What failed at another level, or before the dialog was last opened, says nothing about this.
  const error = useHeldError(log, `${opening} ${level}`);
  const closing = useRef<HTMLButtonElement>(null);
  // Retry goes away with its box once the log could be read.
  const holding = useFocusAfter(() => closing.current);
  const times = new Intl.DateTimeFormat(i18n.language, { dateStyle: 'short', timeStyle: 'medium' });
  const copy = (entries: readonly LogEntry[]) =>
    navigator.clipboard.writeText(asText(entries)).then(
      () => showToast({ level: 'success', message: t('advanced.log.copied') }),
      () => showToast({ level: 'danger', message: t('advanced.log.copy_failed') }),
    );

  return (
    <Dialog
      long
      trigger={trigger}
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        if (next) setOpening(opening + 1);
      }}
      title={t('advanced.log.title')}
      actions={
        <>
          <DialogClose render={<Button ref={closing} />}>{t('common:close')}</DialogClose>
          <Button disabled={!log.data?.length} onClick={() => void copy(log.data ?? [])}>
            {t('advanced.log.copy')}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3">
        <p>{t('advanced.log.private')}</p>
        <div className="flex flex-wrap items-center gap-3">
          <span id="log-level">{t('advanced.log.level')}</span>
          <Select
            aria-labelledby="log-level"
            value={level}
            options={LEVELS.map((value) => ({ value, label: t(LEVEL_NAMES[value]) }))}
            onChange={setLevel}
          />
        </div>
        {log.data ? (
          log.data.length === 0 ? (
            <p role="status" className="text-text-secondary">
              {t('advanced.log.empty')}
            </p>
          ) : (
            <ul aria-label={t('advanced.log.entries')} className="flex flex-col gap-2">
              {log.data.map((entry, at) => (
                // Read at one time, and drawn as read: the place is what tells two apart.
                <li key={at} className="border-t border-border pt-2">
                  <p className="flex flex-wrap gap-x-3 text-caption text-text-muted">
                    <span>{times.format(entry.at * 1000)}</span>
                    <span>{t(LEVEL_NAMES[entry.level])}</span>
                    <span>{entry.module}</span>
                  </p>
                  <p className="whitespace-pre-wrap select-text">{entry.text}</p>
                </li>
              ))}
            </ul>
          )
        ) : error ? (
          <div {...holding}>
            <LoadError error={error} busy={log.isFetching} onAction={() => void log.refetch()} />
          </div>
        ) : (
          <Skeleton className="h-64 w-full" />
        )}
      </div>
    </Dialog>
  );
}
