// SPDX-License-Identifier: GPL-3.0-or-later
// The screens of docs/02 that are not built yet: a heading and an empty state each. A
// screen moves into its own folder when it is built.
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import { focusSearch } from '../app/search';
import { ScreenHeading } from '../components/ScreenHeading';
import { Button } from '../components/ui/Button';
import { EmptyState } from '../components/ui/EmptyState';

function Placeholder({ title, message }: { title: ReactNode; message: string }) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  return (
    <div className="flex flex-col gap-6">
      <ScreenHeading>{title}</ScreenHeading>
      <EmptyState
        message={message}
        action={
          <Button
            variant="primary"
            // Setup and the player have no search field, so they go to the screen that has.
            onClick={() => {
              if (!focusSearch()) void navigate('/search');
            }}
          >
            {t('search_for_show')}
          </Button>
        }
      />
    </div>
  );
}

export function SearchScreen() {
  const { t } = useTranslation(['nav', 'search']);
  return <Placeholder title={t('search')} message={t('search:empty')} />;
}

export function ShowScreen() {
  const { t } = useTranslation(['nav', 'show']);
  return <Placeholder title={t('show')} message={t('show:empty')} />;
}

export function WatchlistScreen() {
  const { t } = useTranslation(['nav', 'library']);
  return <Placeholder title={t('watchlist')} message={t('library:watchlist_empty')} />;
}

export function DownloadQueueScreen() {
  const { t } = useTranslation(['nav', 'downloads']);
  return <Placeholder title={t('downloads')} message={t('downloads:queue_empty')} />;
}

export function DownloadLibraryScreen() {
  const { t } = useTranslation(['nav', 'downloads']);
  return <Placeholder title={t('downloads')} message={t('downloads:library_empty')} />;
}

export function HistoryScreen() {
  const { t } = useTranslation(['nav', 'history']);
  return <Placeholder title={t('history')} message={t('history:empty')} />;
}

export function SettingsScreen() {
  const { t } = useTranslation(['nav', 'settings']);
  return <Placeholder title={t('settings')} message={t('settings:empty')} />;
}

export function SetupScreen() {
  const { t } = useTranslation(['nav', 'setup']);
  return <Placeholder title={t('setup')} message={t('setup:empty')} />;
}

export function PlayerScreen() {
  const { t } = useTranslation(['nav', 'player']);
  return <Placeholder title={t('player')} message={t('player:empty')} />;
}
