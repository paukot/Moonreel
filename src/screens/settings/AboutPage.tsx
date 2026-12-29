// SPDX-License-Identifier: GPL-3.0-or-later
// Redesigned About page: Moonreel identity card, changelog, source & licence, disclaimer,
// and issue reporting. Updates live in their own Settings tab (/settings/updates).
import { BookOpen, Bug, Sparkles, Tag } from 'lucide-react';
import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import changelog from 'virtual:changelog';
import type { InstallKind } from '../../api/bindings/InstallKind';
import { useBootstrap } from '../../app/queries';
import { PageButton } from '../../components/PageButton';
import { WhatsNew } from '../../components/WhatsNew';
import { Badge } from '../../components/ui/Badge';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { Mark } from '../../components/ui/Mark';
import { OwnLicence } from './Licences';

const KINDS = {
  appimage: 'about.kind.appimage',
  system: 'about.kind.system',
} as const satisfies Record<InstallKind, string>;

/** The changelog, in a dialog so it never pushes the page out of sight. */
function Changes() {
  const { t } = useTranslation(['settings', 'common']);
  return (
    <Dialog
      long
      trigger={<Button icon={<Sparkles />}>{t('about.whats_new')}</Button>}
      title={t('about.whats_new')}
      actions={<DialogClose render={<Button />}>{t('common:close')}</DialogClose>}
    >
      <WhatsNew entries={changelog} />
    </Dialog>
  );
}

export function AboutPage() {
  const { t } = useTranslation(['settings', 'setup']);
  const appHeadingId = useId();
  const reportHeadingId = useId();
  const disclaimerHeadingId = useId();
  const { data } = useBootstrap();
  if (!data) return null;
  const { version, repository, install_kind: kind, published } = data;

  return (
    <div className="flex flex-col gap-5">
      {/* Hero identity card */}
      <section
        aria-labelledby={appHeadingId}
        className="rounded-2xl flex flex-col gap-5 border border-border/70 bg-surface-2 p-6"
      >
        <div className="flex flex-wrap items-start gap-4">
          <div className="rounded-2xl flex size-14 shrink-0 items-center justify-center bg-accent-subtle text-accent">
            <Mark className="size-9" />
          </div>
          <div className="flex min-w-0 flex-1 flex-col gap-1.5">
            <div className="flex flex-wrap items-center gap-2.5">
              <h2 id={appHeadingId} className="text-title-lg text-text">
                {t('about.app.title')}
              </h2>
              <Badge tone="accent" icon={<Tag />}>
                {t('about.app.version', { version })}
              </Badge>
            </div>
            <p className="text-body text-text-secondary">{t('about.app.tagline')}</p>
            <div className="mt-1 flex flex-wrap items-center gap-x-4 gap-y-1 text-caption text-text-muted">
              <span>{t(KINDS[kind])}</span>
              <span>{t('about.licence.name')}</span>
            </div>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2 border-t border-border/60 pt-4">
          <Changes />
          {/* Only a published version has a tag to lead to. */}
          <PageButton address={published ? `${repository}/tree/v${version}` : repository}>
            {t(published ? 'about.source' : 'about.source_code')}
          </PageButton>
          <OwnLicence />
        </div>
      </section>

      {/* Secondary info cards */}
      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        <section
          aria-labelledby={reportHeadingId}
          className="rounded-2xl flex flex-col justify-between gap-4 border border-border/70 bg-surface-2 p-5"
        >
          <div className="flex flex-col gap-2">
            <div className="flex items-center gap-2 text-text">
              <Bug aria-hidden="true" className="size-4 text-accent" />
              <h2 id={reportHeadingId} className="text-heading">
                {t('about.report.title')}
              </h2>
            </div>
            <p className="text-body text-text-secondary">{t('about.report.body')}</p>
          </div>
          <div className="flex flex-wrap gap-2">
            <PageButton address={`${repository}/issues/new/choose`}>{t('about.report.open')}</PageButton>
            <PageButton address={`${repository}/blob/main/docs/13-legal-and-distribution.md#the-projects-public-face`}>
              {t('about.report.rules')}
            </PageButton>
          </div>
        </section>

        <section
          aria-labelledby={disclaimerHeadingId}
          className="rounded-2xl flex flex-col gap-2 border border-border/70 bg-surface-2 p-5"
        >
          <div className="flex items-center gap-2 text-text">
            <BookOpen aria-hidden="true" className="size-4 text-accent" />
            <h2 id={disclaimerHeadingId} className="text-heading">
              {t('about.disclaimer')}
            </h2>
          </div>
          <p className="text-body text-text-secondary">{t('setup:notice.disclaimer')}</p>
        </section>
      </div>
    </div>
  );
}
