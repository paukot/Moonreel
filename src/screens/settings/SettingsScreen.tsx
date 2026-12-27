// SPDX-License-Identifier: GPL-3.0-or-later
// The frame of the settings: the pages on the left, one of them on the right (docs/02,
// Settings).
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Navigate, NavLink, useParams } from 'react-router';
import { useSettings } from '../../app/queries';
import { LoadError } from '../../components/LoadError';
import { ScreenHeading } from '../../components/ScreenHeading';
import { cn } from '../../components/ui/cn';
import { useFocusAfter } from '../../components/useHeldFocus';
import { useHeldError } from '../../components/useHeldError';
import { Skeleton } from '../../components/ui/Skeleton';
import { AboutPage } from './AboutPage';
import { AdvancedPage } from './AdvancedPage';
import { DownloadsPage } from './DownloadsPage';
import { EnginePage } from './EnginePage';
import { GeneralPage } from './GeneralPage';
import { LibraryPage } from './LibraryPage';
import { NotificationsPage } from './NotificationsPage';
import { PlaybackPage } from './PlaybackPage';
import { PlayersPage } from './PlayersPage';
import { PrivacyPage } from './PrivacyPage';
import { ResetPage } from './ResetPage';
import { ToolsPage } from './ToolsPage';

/** The pages that have something to show, grouped as the list beside them shows them. */
const GROUPS = [
  {
    group: 'groups.app',
    pages: [
      { page: 'general', label: 'general.title', Content: GeneralPage, resets: 'general' },
      { page: 'notifications', label: 'notifications.title', Content: NotificationsPage, resets: 'notifications' },
    ],
  },
  {
    group: 'groups.watching',
    pages: [
      { page: 'playback', label: 'playback.title', Content: PlaybackPage, resets: 'playback' },
      { page: 'players', label: 'players.title', Content: PlayersPage, resets: 'players' },
    ],
  },
  {
    group: 'groups.library',
    pages: [
      { page: 'library', label: 'library.title', Content: LibraryPage, resets: 'library' },
      { page: 'downloads', label: 'downloads.title', Content: DownloadsPage, resets: 'downloads' },
    ],
  },
  {
    group: 'groups.system',
    pages: [
      { page: 'engine', label: 'engine:title', Content: EnginePage, resets: 'engine' },
      // Their switch is reset with the engine's settings.
      { page: 'tools', label: 'tools.title', Content: ToolsPage, resets: null },
      // Holds no setting of its own.
      { page: 'privacy', label: 'privacy.title', Content: PrivacyPage, resets: null },
      { page: 'advanced', label: 'advanced.title', Content: AdvancedPage, resets: 'advanced' },
      { page: 'about', label: 'about.title', Content: AboutPage, resets: null },
    ],
  },
] as const;

const PAGES = GROUPS.flatMap((one) => [...one.pages]);

export function SettingsScreen() {
  const { t } = useTranslation(['settings', 'nav', 'engine']);
  const { page } = useParams();
  const settings = useSettings();
  const [resets, setResets] = useState(0);
  const error = useHeldError(settings);
  // The box with Retry goes once the settings are read, and the page's title has the focus then.
  const holding = useFocusAfter(() => document.getElementById('settings-page'));
  const open = PAGES.find((one) => one.page === page);
  // Also the address without a page, and that of a page that does not exist.
  if (!open) return <Navigate to={`/settings/${PAGES[0].page}`} replace />;

  return (
    <div className="flex flex-col gap-6">
      <ScreenHeading>{t('nav:settings')}</ScreenHeading>
      <div className="flex items-start gap-8">
        <nav aria-label={t('pages')} className="flex w-44 shrink-0 flex-col gap-4">
          {GROUPS.map(({ group, pages }) => (
            <div key={group} className="flex flex-col gap-1">
              <p id={`settings-${group}`} className="px-3 text-caption wrap-anywhere text-text-muted">
                {t(group)}
              </p>
              <ul aria-labelledby={`settings-${group}`} className="flex flex-col gap-1">
                {pages.map((one) => (
                  <li key={one.page}>
                    <NavLink
                      to={`/settings/${one.page}`}
                      // The pages take each other's place: Back leaves the settings.
                      replace
                      // The screen stays, so the focus goes to the heading of the page.
                      state={{ heading: 'settings-page' }}
                      className={({ isActive }) =>
                        cn(
                          'flex min-h-9 items-center rounded-full px-3 py-1.5 text-label wrap-anywhere controller:min-h-12',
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
            </div>
          ))}
        </nav>
        <section aria-labelledby="settings-page" className="flex max-w-3xl min-w-0 flex-1 flex-col gap-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 id="settings-page" tabIndex={-1} className="rounded-sm text-title wrap-anywhere">
              {t(open.label)}
            </h2>
            {open.resets && settings.data && (
              <ResetPage page={open.resets} onReset={() => setResets((count) => count + 1)} />
            )}
          </div>
          {settings.data ? (
            // Further apart than a heading is from its card (DESIGN.md, Layout).
            <div className="flex flex-col gap-8">
              <open.Content key={resets} />
            </div>
          ) : error ? (
            <div {...holding}>
              <LoadError error={error} busy={settings.isFetching} onAction={() => void settings.refetch()} />
            </div>
          ) : (
            <Skeleton className="h-64 w-full rounded-lg" />
          )}
        </section>
      </div>
    </div>
  );
}
