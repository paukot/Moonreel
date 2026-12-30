// SPDX-License-Identifier: GPL-3.0-or-later
// The entries of the changelog, the newest open and the older ones behind their headings
// (docs/12, Changelog). Its words are English; the headings around them are translated.
import { ChevronDown, ChevronRight, CircleArrowUp, CirclePlus, Wrench } from 'lucide-react';
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ChangelogEntry } from '../../scripts/changelog.mjs';
import { inSentences } from './changeText';
import { cn } from './ui/cn';

const KINDS = {
  new: { name: 'whats_new.new', Icon: CirclePlus },
  improved: { name: 'whats_new.improved', Icon: CircleArrowUp },
  fixed: { name: 'whats_new.fixed', Icon: Wrench },
} as const;

export function WhatsNew({ entries }: { entries: ChangelogEntry[] }) {
  const { t } = useTranslation('common');
  const [newest, ...older] = entries;

  if (!newest) return <p className="text-text-muted">{t('whats_new.none')}</p>;
  return (
    <div className="flex flex-col gap-8">
      <div className="flex flex-col gap-5">
        <h3>
          <Name entry={newest} className="text-title-lg" />
        </h3>
        <Text entry={newest} />
      </div>
      {older.length > 0 && (
        <ul aria-label={t('whats_new.earlier')} className="flex flex-col gap-1">
          {older.map((entry) => (
            <Older key={`${entry.date} ${entry.version ?? ''}`} entry={entry} />
          ))}
        </ul>
      )}
    </div>
  );
}

/** The version with its day beside it, or the day alone where it has no version. */
function Name({ entry: { version, date }, className }: { entry: ChangelogEntry; className: string }) {
  const { i18n } = useTranslation();
  // A day of the calendar, which must not become the day before in another time zone.
  const day = new Intl.DateTimeFormat(i18n.language, { dateStyle: 'long', timeZone: 'UTC' }).format(
    new Date(`${date}T00:00:00Z`),
  );
  if (version === undefined) return <span className={className}>{day}</span>;
  return (
    <span className="flex flex-wrap items-baseline gap-x-3">
      <span className={cn('tabular-nums', className)}>{version}</span>{' '}
      <span className="text-body text-text-secondary">{day}</span>
    </span>
  );
}

function Older({ entry }: { entry: ChangelogEntry }) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const Chevron = open ? ChevronDown : ChevronRight;
  return (
    <li className="flex flex-col">
      <button
        type="button"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onClick={() => setOpen(!open)}
        className="flex min-h-11 w-full items-center gap-3 rounded-sm px-3 py-1 text-start hover:bg-surface-3 controller:min-h-14"
      >
        <Chevron aria-hidden="true" className="size-4 shrink-0 text-text-secondary" />
        <Name entry={entry} className="text-heading" />
      </button>
      {open && (
        <div id={id} className="flex flex-col gap-5 px-3 pt-3 pb-6">
          <Text entry={entry} />
        </div>
      )}
    </li>
  );
}

function Text({ entry: { intro, sections } }: { entry: ChangelogEntry }) {
  const { t } = useTranslation('common');
  return (
    <>
      {intro.map((paragraph) => (
        <p key={paragraph} lang="en" className="max-w-prose text-body-lg wrap-anywhere">
          {paragraph}
        </p>
      ))}
      {sections.map(({ kind, points }) => {
        const { name, Icon } = KINDS[kind];
        return (
          <div key={kind} className="flex flex-col gap-3">
            <h4 className="flex items-center gap-2 text-heading">
              <Icon aria-hidden="true" className="size-5 shrink-0 text-accent" />
              {t(name)}
            </h4>
            <ul lang="en" className="flex max-w-prose flex-col gap-3 ps-7 wrap-anywhere">
              {points.map((point) => (
                <Point key={point} text={point} />
              ))}
            </ul>
          </div>
        );
      })}
    </>
  );
}

/** What changed, and below it what there is to say about it. */
function Point({ text }: { text: string }) {
  const [first, rest] = inSentences(text);
  return (
    <li>
      <p>{first}</p>
      {rest && <p className="text-text-secondary">{rest}</p>}
    </li>
  );
}
