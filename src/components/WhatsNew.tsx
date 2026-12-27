// SPDX-License-Identifier: GPL-3.0-or-later
// The entries of the changelog, the newest open and the older ones behind their headings
// (docs/12, Changelog). Its words are English; the headings around them are translated.
import { ChevronDown, ChevronRight } from 'lucide-react';
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ChangelogEntry } from '../../scripts/changelog.mjs';
import { Button } from './ui/Button';

const KINDS = {
  new: 'whats_new.new',
  improved: 'whats_new.improved',
  fixed: 'whats_new.fixed',
} as const;

export function WhatsNew({ entries }: { entries: ChangelogEntry[] }) {
  const { t, i18n } = useTranslation('common');
  const [newest, ...older] = entries;
  const name = ({ version, date }: ChangelogEntry) => {
    // A day of the calendar, which must not become the day before in another time zone.
    const day = new Intl.DateTimeFormat(i18n.language, { dateStyle: 'long', timeZone: 'UTC' }).format(
      new Date(`${date}T00:00:00Z`),
    );
    return version === undefined ? day : t('whats_new.release', { version, date: day });
  };

  if (!newest) return <p className="text-text-muted">{t('whats_new.none')}</p>;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-2">
        <h3 className="text-heading">{name(newest)}</h3>
        <Text entry={newest} />
      </div>
      {older.length > 0 && (
        <ul aria-label={t('whats_new.earlier')} className="flex flex-col items-start gap-2">
          {older.map((entry) => (
            <Older key={`${entry.date} ${entry.version ?? ''}`} name={name(entry)} entry={entry} />
          ))}
        </ul>
      )}
    </div>
  );
}

function Older({ name, entry }: { name: string; entry: ChangelogEntry }) {
  const id = useId();
  const [open, setOpen] = useState(false);
  return (
    <li className="flex flex-col items-start gap-2">
      <Button
        variant="ghost"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        icon={open ? <ChevronDown /> : <ChevronRight />}
        onClick={() => setOpen(!open)}
      >
        {name}
      </Button>
      {open && (
        <div id={id} className="flex flex-col gap-2 ps-3">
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
        <p key={paragraph} lang="en" className="max-w-prose wrap-anywhere">
          {paragraph}
        </p>
      ))}
      {sections.map((section) => (
        <div key={section.kind} className="flex flex-col gap-1">
          <h4 className="text-label text-text-secondary">{t(KINDS[section.kind])}</h4>
          <ul lang="en" className="flex max-w-prose list-disc flex-col gap-1 ps-5 wrap-anywhere">
            {section.points.map((point) => (
              <li key={point}>{point}</li>
            ))}
          </ul>
        </div>
      ))}
    </>
  );
}
