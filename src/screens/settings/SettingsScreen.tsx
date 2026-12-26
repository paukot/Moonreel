// SPDX-License-Identifier: GPL-3.0-or-later
// The frame of the settings: the pages on the left, one of them on the right (docs/02,
// Settings).
import { useTranslation } from 'react-i18next';
import { Navigate, NavLink, useParams } from 'react-router';
import { ScreenHeading } from '../../components/ScreenHeading';
import { cn } from '../../components/ui/cn';
import { LibraryPage } from './LibraryPage';

/** The pages that have something to show, in the order of docs/02. */
const PAGES = [{ page: 'library', label: 'library.title', Content: LibraryPage }] as const;

export function SettingsScreen() {
  const { t } = useTranslation(['settings', 'nav']);
  const { page } = useParams();
  const open = PAGES.find((one) => one.page === page);
  // Also the address without a page, and that of a page that does not exist.
  if (!open) return <Navigate to={`/settings/${PAGES[0].page}`} replace />;

  return (
    <div className="flex flex-col gap-6">
      <ScreenHeading>{t('nav:settings')}</ScreenHeading>
      <div className="flex items-start gap-8">
        <nav aria-label={t('pages')} className="w-44 shrink-0">
          <ul className="flex flex-col gap-1">
            {PAGES.map((one) => (
              <li key={one.page}>
                <NavLink
                  to={`/settings/${one.page}`}
                  // The pages take each other's place: Back leaves the settings.
                  replace
                  className={({ isActive }) =>
                    cn(
                      'flex min-h-9 items-center rounded-md px-3 py-1.5 text-label wrap-anywhere controller:min-h-12',
                      isActive
                        ? 'bg-accent-subtle text-accent'
                        : 'text-text-secondary hover:bg-surface-3 hover:text-text',
                    )
                  }
                >
                  {t(one.label)}
                </NavLink>
              </li>
            ))}
          </ul>
        </nav>
        <section aria-labelledby="settings-page" className="flex max-w-3xl min-w-0 flex-1 flex-col gap-4">
          <h2 id="settings-page" className="text-title wrap-anywhere">
            {t(open.label)}
          </h2>
          <open.Content />
        </section>
      </div>
    </div>
  );
}
