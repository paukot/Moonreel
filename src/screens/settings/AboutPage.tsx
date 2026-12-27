// SPDX-License-Identifier: GPL-3.0-or-later
// What this copy is, what changed, whose work is in it, and where to report a problem
// (docs/02, Settings). Opening it asks nobody outside the computer anything.
import { useId, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import changelog from 'virtual:changelog';
import type { InstallKind } from '../../api/bindings/InstallKind';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { useBootstrap } from '../../app/queries';
import { WhatsNew } from '../../components/WhatsNew';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { showToast } from '../../components/ui/toasts';
import { OwnLicence, ThirdParty } from './Licences';

const KINDS = {
  appimage: 'about.kind.appimage',
  nsis: 'about.kind.nsis',
  portable: 'about.kind.portable',
  dmg: 'about.kind.dmg',
  system: 'about.kind.system',
} as const satisfies Record<InstallKind, string>;

/** A page of the project, in the user's browser. */
function Page({ address, children }: { address: string; children: ReactNode }) {
  const open = () =>
    void commands.app_open_external(address).catch((error: unknown) => {
      const { title, body } = errorText(toIpcError(error));
      showToast({ level: 'danger', title, message: body });
    });
  return <Button onClick={open}>{children}</Button>;
}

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
  const { version, repository, install_kind: kind, published } = data;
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
          <Page address={published ? `${repository}/tree/v${version}` : repository}>
            {t(published ? 'about.source' : 'about.source_code')}
          </Page>
          <Changes />
        </div>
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
          <Page address={`${repository}/issues/new/choose`}>{t('about.report.open')}</Page>
          <Page address={`${repository}/blob/main/docs/13-legal-and-distribution.md#the-projects-public-face`}>
            {t('about.report.rules')}
          </Page>
        </div>
      </Part>
    </div>
  );
}
