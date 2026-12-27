// SPDX-License-Identifier: GPL-3.0-or-later
// What this copy is, whether there is a newer one, what changed, whose work is in it, and where to report a problem
// (docs/02, Settings). Opening it asks nobody outside the computer anything.
import { useId, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import changelog from 'virtual:changelog';
import type { InstallKind } from '../../api/bindings/InstallKind';
import { useBootstrap } from '../../app/queries';
import { PageButton } from '../../components/PageButton';
import { WhatsNew } from '../../components/WhatsNew';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { AppUpdates } from './AppUpdates';
import { OwnLicence, ThirdParty } from './Licences';

const KINDS = {
  appimage: 'about.kind.appimage',
  nsis: 'about.kind.nsis',
  portable: 'about.kind.portable',
  dmg: 'about.kind.dmg',
  system: 'about.kind.system',
} as const satisfies Record<InstallKind, string>;

/** The changelog, in a dialog: on the page it would push everything else out of sight. */
function Changes() {
  const { t } = useTranslation(['settings', 'common']);
  return (
    <Dialog
      long
      trigger={<Button>{t('about.whats_new')}</Button>}
      title={t('about.whats_new')}
      actions={<DialogClose render={<Button />}>{t('common:close')}</DialogClose>}
    >
      <WhatsNew entries={changelog} />
    </Dialog>
  );
}

function Part({ title, children }: { title: string; children: ReactNode }) {
  const id = useId();
  return (
    <section aria-labelledby={id} className="flex flex-col items-start gap-3">
      <h2 id={id} className="text-title">
        {title}
      </h2>
      {children}
    </section>
  );
}

export function AboutPage() {
  const { t } = useTranslation(['settings', 'setup']);
  // The shell has it before any page is drawn.
  const { data } = useBootstrap();
  if (!data) return null;
  const { version, repository, install_kind: kind, published, app_update: update } = data;
  return (
    <div className="flex flex-col gap-8">
      <Part title={t('about.app.title')}>
        <div className="flex flex-col">
          <p>{t('about.app.version', { version })}</p>
          <p className="text-text-secondary">{t(KINDS[kind])}</p>
          <p className="text-text-secondary">{t('about.licence.name')}</p>
        </div>
        <div className="flex flex-wrap gap-2">
          <OwnLicence />
          {/* Only a published version has a tag to lead to. */}
          <PageButton address={published ? `${repository}/tree/v${version}` : repository}>
            {t(published ? 'about.source' : 'about.source_code')}
          </PageButton>
          <Changes />
        </div>
      </Part>
      <Part title={t('about.updates.title')}>
        <AppUpdates update={update} kind={kind} repository={repository} />
      </Part>
      <Part title={t('about.third_party.title')}>
        <ThirdParty />
      </Part>
      <Part title={t('about.disclaimer')}>
        <p className="max-w-prose text-text-secondary">{t('setup:notice.disclaimer')}</p>
      </Part>
      <Part title={t('about.report.title')}>
        <p className="max-w-prose text-text-secondary">{t('about.report.body')}</p>
        <div className="flex flex-wrap gap-2">
          <PageButton address={`${repository}/issues/new/choose`}>{t('about.report.open')}</PageButton>
          <PageButton address={`${repository}/blob/main/docs/13-legal-and-distribution.md#the-projects-public-face`}>
            {t('about.report.rules')}
          </PageButton>
        </div>
      </Part>
    </div>
  );
}
