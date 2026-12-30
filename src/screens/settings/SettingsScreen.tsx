// SPDX-License-Identifier: GPL-3.0-or-later
// The frame of the settings: a sticky sidebar with icons and quick filter on the left,
// and the active page with its header and cards on the right (docs/02, Settings). In a narrow
// window a select above the page takes the place of the sidebar.
import {
  ArrowDownToLine,
  FolderHeart,
  Info,
  MonitorPlay,
  PlayCircle,
  RefreshCw,
  Search,
  Shield,
  SlidersHorizontal,
  Wrench,
} from 'lucide-react';
import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Navigate, NavLink, useNavigate, useParams } from 'react-router';
import { useBootstrap, useSettings } from '../../app/queries';
import { LoadError } from '../../components/LoadError';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Input } from '../../components/ui/Input';
import { Select } from '../../components/ui/Select';
import { Skeleton } from '../../components/ui/Skeleton';
import { cn } from '../../components/ui/cn';
import { useFocusAfter } from '../../components/useHeldFocus';
import { useHeldError } from '../../components/useHeldError';
import { stageOf } from '../../features/updates/state';
import { AboutPage } from './AboutPage';
import { AdvancedPage } from './AdvancedPage';
import { GeneralPage } from './GeneralPage';
import { LibraryPage } from './LibraryPage';
import { PlaybackPage } from './PlaybackPage';
import { PlayersPage } from './PlayersPage';
import { PrivacyPage } from './PrivacyPage';
import { ResetPage } from './ResetPage';
import { TrackersPage } from './TrackersPage';
import { UpdatesPage } from './UpdatesPage';

/** The 8 focused settings pages, grouped into 3 categories. */
const GROUPS = [
  {
    group: 'groups.watching',
    pages: [
      {
        page: 'library',
        label: 'library.title',
        subtitle: 'library.subtitle',
        keywords: 'folders scan roots unmatched watchlist export import notifications airing',
        Icon: FolderHeart,
        Content: LibraryPage,
        resets: 'library',
      },
      {
        page: 'playback',
        label: 'playback.title',
        subtitle: 'playback.subtitle',
        keywords: 'video audio volume speed subtitles color outline hwdec hardware seek skip aniskip auto next resume',
        Icon: PlayCircle,
        Content: PlaybackPage,
        resets: 'playback',
      },
      {
        page: 'players',
        label: 'players.title',
        subtitle: 'players.subtitle',
        keywords: 'libmpv in-window mpv flatpak vlc syncplay custom command keybindings mpv.conf',
        Icon: MonitorPlay,
        Content: PlayersPage,
        resets: 'players',
      },
      {
        page: 'trackers',
        label: 'trackers.title',
        subtitle: 'trackers.subtitle',
        keywords: 'anilist myanimelist mal oauth sync scores conflicts interval',
        Icon: RefreshCw,
        Content: TrackersPage,
        resets: 'trackers',
      },
    ],
  },
  {
    group: 'groups.app',
    pages: [
      {
        page: 'general',
        label: 'general.title',
        subtitle: 'general.subtitle',
        keywords:
          'language theme dark light titles text scale motion start screen search controller gamepad steam deck glyphs',
        Icon: SlidersHorizontal,
        Content: GeneralPage,
        resets: 'general',
      },
    ],
  },
  {
    group: 'groups.system',
    pages: [
      {
        page: 'privacy',
        label: 'privacy.title',
        subtitle: 'privacy.subtitle',
        keywords: 'network hosts endpoints history clear',
        Icon: Shield,
        Content: PrivacyPage,
        resets: null,
      },
      {
        page: 'advanced',
        label: 'advanced.title',
        subtitle: 'advanced.subtitle',
        keywords: 'proxy image cache logs diagnostics reset delete data',
        Icon: Wrench,
        Content: AdvancedPage,
        resets: 'advanced',
      },
      {
        page: 'updates',
        label: 'updates.title',
        subtitle: 'updates.subtitle',
        keywords: 'updates automatic check version release channel beta stable download install',
        Icon: ArrowDownToLine,
        Content: UpdatesPage,
        resets: null,
      },
      {
        page: 'about',
        label: 'about.title',
        subtitle: 'about.subtitle',
        keywords: 'version changelog licence source report issue disclaimer',
        Icon: Info,
        Content: AboutPage,
        resets: null,
      },
    ],
  },
] as const;

const PAGES = GROUPS.flatMap((one) => [...one.pages]);

export function SettingsScreen() {
  const { t } = useTranslation(['settings', 'nav']);
  const { page } = useParams();
  const navigate = useNavigate();
  const settings = useSettings();
  const bootstrap = useBootstrap();
  const appUpdate = bootstrap.data?.app_update;
  const hasNewUpdate =
    Boolean(appUpdate) &&
    appUpdate !== null &&
    appUpdate !== undefined &&
    ((stageOf(appUpdate) === 'offer' && !appUpdate.offer?.skipped) || stageOf(appUpdate) === 'installed');
  const [resets, setResets] = useState(0);
  const [filter, setFilter] = useState('');
  const error = useHeldError(settings);
  const holding = useFocusAfter(() => document.getElementById('settings-page'));

  const filteredGroups = useMemo(() => {
    const q = filter.trim().toLowerCase();
    if (!q) return GROUPS;
    return GROUPS.map((group) => ({
      ...group,
      pages: group.pages.filter(
        (one) =>
          t(one.label).toLowerCase().includes(q) ||
          t(one.subtitle).toLowerCase().includes(q) ||
          one.keywords.includes(q),
      ),
    })).filter((group) => group.pages.length > 0);
  }, [filter, t]);

  const open = PAGES.find((one) => one.page === page);
  if (!open) return <Navigate to={`/settings/${PAGES[0].page}`} replace />;

  const PageIcon = open.Icon;

  return (
    <div className="flex flex-col gap-6">
      <ScreenHeading>{t('nav:settings')}</ScreenHeading>
      {/* Where the list has no room beside the page. */}
      <div className="@md:hidden">
        <span id="settings-pages" className="sr-only">
          {t('pages')}
        </span>
        <Select
          aria-labelledby="settings-pages"
          value={open.page}
          options={PAGES.map((one) => ({ value: one.page, label: t(one.label) }))}
          onChange={(next) =>
            void navigate(`/settings/${next}`, { replace: true, state: { heading: 'settings-page' } })
          }
        />
      </div>
      <div className="flex items-start gap-8">
        <aside
          data-nav-group="pages"
          className="sticky top-0 -m-1 hidden max-h-[calc(100dvh-var(--page-top))] w-58 shrink-0 flex-col gap-4 overflow-y-auto p-1 @md:flex"
        >
          <Input
            label={t('filter_placeholder')}
            hideLabel
            icon={<Search className="size-4" />}
            placeholder={t('filter_placeholder')}
            value={filter}
            onValueChange={setFilter}
            className="w-full"
          />
          <nav aria-label={t('pages')} className="flex flex-col gap-5">
            {filteredGroups.map(({ group, pages }) => (
              <div key={group} className="flex flex-col gap-1">
                <p
                  id={`settings-${group}`}
                  className="px-3 text-caption font-semibold tracking-wider text-text-muted uppercase"
                >
                  {t(group)}
                </p>
                <ul aria-labelledby={`settings-${group}`} className="flex flex-col gap-0.5">
                  {pages.map((one) => {
                    const Icon = one.Icon;
                    return (
                      <li key={one.page}>
                        <NavLink
                          to={`/settings/${one.page}`}
                          replace
                          state={{ heading: 'settings-page' }}
                          className={({ isActive }) =>
                            cn(
                              'flex min-h-9 items-center gap-2.5 rounded-lg px-3 py-1.5 text-label wrap-anywhere transition-colors controller:min-h-12',
                              isActive
                                ? 'bg-accent-subtle font-medium text-accent'
                                : 'text-text-secondary hover:bg-surface-3 hover:text-text',
                            )
                          }
                        >
                          <Icon aria-hidden="true" className="size-4 shrink-0" />
                          <span className="flex-1">{t(one.label)}</span>
                          {one.page === 'updates' && hasNewUpdate && (
                            <span
                              aria-label={t('updates.badge_available')}
                              className="size-2 shrink-0 rounded-full bg-accent"
                            />
                          )}
                        </NavLink>
                      </li>
                    );
                  })}
                </ul>
              </div>
            ))}
            {filteredGroups.length === 0 && <p className="px-3 text-caption text-text-muted">{t('filter_empty')}</p>}
          </nav>
        </aside>
        <section
          data-nav-group="page"
          aria-labelledby="settings-page"
          className="flex max-w-192 min-w-0 flex-1 flex-col gap-6 wrap-anywhere"
        >
          <header className="flex flex-wrap items-start justify-between gap-4 border-b border-border/70 pb-4">
            <div className="flex min-w-0 items-start gap-3">
              <div className="flex size-10 shrink-0 items-center justify-center rounded-xl bg-accent-subtle text-accent">
                <PageIcon aria-hidden="true" className="size-5" />
              </div>
              <div className="flex min-w-0 flex-col gap-0.5">
                <h2 id="settings-page" tabIndex={-1} className="rounded-sm text-title wrap-anywhere">
                  {t(open.label)}
                </h2>
                <p className="text-body text-text-secondary">{t(open.subtitle)}</p>
              </div>
            </div>
            {open.resets && settings.data && (
              <ResetPage page={open.resets} onReset={() => setResets((count) => count + 1)} />
            )}
          </header>
          {settings.data ? (
            <div className="flex flex-col gap-7">
              <open.Content key={resets} />
            </div>
          ) : error ? (
            <div {...holding}>
              <LoadError error={error} busy={settings.isFetching} onAction={() => void settings.refetch()} />
            </div>
          ) : (
            <Skeleton className="h-64 w-full rounded-xl" />
          )}
        </section>
      </div>
    </div>
  );
}
