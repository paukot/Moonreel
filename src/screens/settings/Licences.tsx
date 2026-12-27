// SPDX-License-Identifier: GPL-3.0-or-later
// Moonreel's own licence and those of what it carries, which the build collected (docs/13,
// Third-party components).
import { queryOptions, useQuery } from '@tanstack/react-query';
import { ChevronDown, ChevronRight } from 'lucide-react';
import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { Licences as All } from '../../api/bindings/Licences';
import type { LicensedPackage } from '../../api/bindings/LicensedPackage';
import { commands } from '../../api/commands';
import { LoadError } from '../../components/LoadError';
import { useFocusAfter } from '../../components/useHeldFocus';
import { useHeldError } from '../../components/useHeldError';
import { VirtualRows } from '../../components/VirtualRows';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { Skeleton } from '../../components/ui/Skeleton';

/** A guess at the height of a row, until one has been drawn. */
const ROW = 56;

// The list is fixed for a run of the app.
const licencesQuery = queryOptions({
  queryKey: ['app_licences'],
  queryFn: () => commands.app_licences(),
  staleTime: Infinity,
});

/** A licence text as it was written, in a dialog. */
function TextDialog({
  title,
  button,
  label,
  texts,
}: {
  title: string;
  button: string;
  /** The button's name where its words do not say enough. They have to be a part of it. */
  label?: string;
  texts: string[];
}) {
  const { t } = useTranslation('common');
  return (
    <Dialog
      long
      trigger={
        <Button variant="ghost" aria-label={label}>
          {button}
        </Button>
      }
      title={title}
      actions={<DialogClose render={<Button />}>{t('close')}</DialogClose>}
    >
      <div lang="en" className="flex flex-col gap-6">
        {texts.map((text) => (
          <pre key={text} className="font-sans whitespace-pre-wrap">
            {text}
          </pre>
        ))}
      </div>
    </Dialog>
  );
}

/** The button that shows Moonreel's licence. */
export function OwnLicence() {
  const { t } = useTranslation('settings');
  const { data } = useQuery(licencesQuery);
  if (!data?.licence) return null;
  return <TextDialog title={t('about.licence.title')} button={t('about.licence.read')} texts={[data.licence]} />;
}

export function ThirdParty() {
  const { t } = useTranslation('settings');
  const licences = useQuery(licencesQuery);
  const { data, refetch, isFetching } = licences;
  const error = useHeldError(licences);
  const [open, setOpen] = useState(false);
  const shows = useRef<HTMLButtonElement>(null);
  // The box with Retry goes once the list is read. Its button has the focus then, or, with
  // nothing to show, the page's title.
  const holding = useFocusAfter(() => shows.current ?? document.getElementById('settings-page'));

  if (error)
    return (
      <div {...holding}>
        <LoadError error={error} busy={isFetching} onAction={() => void refetch()} />
      </div>
    );
  if (!data) return <Skeleton className="h-9 w-64 rounded-full controller:h-12" />;
  if (data.packages.length === 0) return <p className="text-text-muted">{t('about.third_party.none')}</p>;
  return (
    <div className="flex flex-col items-start gap-2">
      <Button
        ref={shows}
        aria-expanded={open}
        icon={open ? <ChevronDown /> : <ChevronRight />}
        onClick={() => setOpen(!open)}
      >
        {t('about.third_party.show', { count: data.packages.length })}
      </Button>
      {open && <Packages licences={data} />}
    </div>
  );
}

function Packages({ licences: { packages, texts } }: { licences: All }) {
  const { t } = useTranslation('settings');
  const nameOf = ({ name, version }: LicensedPackage) => t('about.third_party.package', { name, version });
  return (
    <div className="w-full">
      <VirtualRows
        label={t('about.third_party.title')}
        items={packages}
        keyOf={(one) => `${one.name} ${one.version}`}
        rowHeight={ROW}
      >
        {(one) => (
          <div className="flex min-h-14 flex-wrap items-center justify-between gap-x-4 border-t border-border px-2 wrap-anywhere">
            <span lang="en">{nameOf(one)}</span>
            <TextDialog
              title={t('about.third_party.text_of', { name: nameOf(one) })}
              button={one.licence}
              label={t('about.third_party.button', { licence: one.licence, name: nameOf(one) })}
              texts={one.texts.map((at) => texts[at] ?? '')}
            />
          </div>
        )}
      </VirtualRows>
    </div>
  );
}
