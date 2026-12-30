// SPDX-License-Identifier: GPL-3.0-or-later
// Home (docs/02): one show at the top, and rows of cards in the order the user has given them, each
// of which is there only when it has something.
import { useQuery } from '@tanstack/react-query';
import { FolderPlus } from 'lucide-react';
import { Fragment, useLayoutEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { RowId } from '../../api/bindings/RowId';
import { useSettings } from '../../app/queries';
import { BillboardSkeleton } from '../../components/Billboard';
import { LoadError } from '../../components/LoadError';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Button } from '../../components/ui/Button';
import { EmptyState } from '../../components/ui/EmptyState';
import { useHeldFocus } from '../../components/useHeldFocus';
import { Waiting } from '../../components/Waiting';
import { arranged, idsOf } from '../../features/home/arrange';
import { billboardShows, HomeBillboard } from '../../features/home/HomeBillboard';
import { HomeRow } from '../../features/home/HomeRow';
import { ListingsFailed } from '../../features/home/ListingsFailed';
import { useQuickView } from '../../features/home/showCards';
import { useFocusedShow } from '../../features/home/useFocusedShow';
import { useHomeRows } from '../../features/home/useHomeRows';
import { localAvailabilityQuery, localRootsQuery } from '../../features/local/queries';
import { useAddFolder } from '../../features/local/useAddFolder';

/** Rows that may be in the window at once when the page opens. */
const AT_ONCE = 2;

/** The rows of what is on this computer, for which AniList is not asked. */
const OWN: readonly RowId[] = ['continue', 'up_next', 'new_on_disk', 'ready_to_start', 'rewatch'];
const isOwn = (id: RowId) => OWN.includes(id) || id.startsWith('collection:');

export function HomeScreen() {
  const { t } = useTranslation(['home', 'local']);
  const navigate = useNavigate();
  const settings = useSettings();
  const shown = arranged(settings.data?.['home.rows'] ?? [])
    .filter((place) => place.shown)
    .map(({ row }) => row);
  const home = useHomeRows(shown);
  const { taste, tasted, unread, failed } = home;

  const continuing = home.showsOf('continue');
  const season = home.showsOf('season');
  const top = billboardShows(continuing ?? [], season ?? []);
  const rows = shown
    .flatMap((row) => {
      const ids = idsOf(row, taste);
      // Which they are of is not known yet: one stands for them.
      if (ids.length === 0 && !tasted) return [{ row, id: row as RowId, shows: undefined }];
      return ids.map((id) => ({ row, id, shows: home.showsOf(id) }));
    })
    .filter(({ shows }) => shows === undefined || shows.length > 0);
  const waiting = rows.find(({ shows }) => !shows);
  const firstOfAniList = rows.find(({ id }) => !isOwn(id));

  const availability = useQuery(localAvailabilityQuery);
  const bare = availability.data?.length === 0 && continuing?.length === 0;
  const roots = useQuery({ ...localRootsQuery, enabled: bare });
  const nothing = !top.length && !rows.length && continuing !== undefined && season !== undefined && !unread && !failed;
  const folder = useAddFolder();
  const invitation = (nothing || (bare && roots.data?.length === 0)) && (
    <EmptyState
      size={nothing ? 'lg' : 'sm'}
      message={t('invite.message')}
      action={
        <div className="flex flex-wrap justify-center gap-3">
          <Button
            // The billboard has the one gold button.
            variant={top.length ? 'secondary' : 'primary'}
            icon={<FolderPlus />}
            loading={folder.adding || folder.scanning}
            onClick={folder.add}
          >
            {t('local:add_folder')}
          </Button>
          <Button onClick={() => void navigate('/browse')}>{t('invite.browse')}</Button>
        </div>
      }
    />
  );

  const { look, quickView } = useQuickView();

  const billboard = useRef<HTMLDivElement>(null);
  const [rested, leaveRested] = useFocusedShow(billboard);
  const focused = rows.flatMap(({ shows }) => shows ?? []).find(({ show }) => show.anilist_id === rested);

  // A card or a whole row can go while it has the focus, such as after "Remove". A row gives
  // it to a neighbour itself. With the row gone, the heading has it.
  const [held, holding] = useHeldFocus();
  useLayoutEffect(() => {
    if (held.current && document.activeElement === document.body) {
      // The heading is unseen at the top, and the page stays where it was read.
      document.querySelector<HTMLElement>('h1')?.focus({ preventScroll: true });
    }
  });

  const failure = failed && <ListingsFailed error={failed.error} busy={failed.busy} onRetry={failed.retry} />;

  return (
    // Skeletons hold the place of every row. WebKit would move the page as well when it draws the rows
    // above, and Back would end up somewhere else.
    <div className="flex flex-col gap-(--rail-gap) [overflow-anchor:none]" {...holding}>
      <ScreenHeading quiet>{t('title')}</ScreenHeading>

      {top.length > 0 ? (
        <div ref={billboard}>
          <HomeBillboard cards={top} focused={focused} onLeaveFocused={leaveRested} onMore={look} />
        </div>
      ) : (
        !unread &&
        (continuing === undefined || season === undefined) && (
          // Its room from the start, so that the rows stand where they will.
          <div className="min-h-(--billboard-height)">
            <Waiting on="anilist" wordless>
              <BillboardSkeleton />
            </Waiting>
          </div>
        )
      )}

      {unread && <LoadError error={unread.error} busy={unread.busy} onAction={unread.retry} />}
      {invitation}

      {rows.map((one, index) => {
        const { row, id, shows } = one;
        const drawn = <HomeRow row={row} id={id} taste={taste} shows={shows} atOnce={index < AT_ONCE} onMore={look} />;
        return (
          <Fragment key={id}>
            {one === firstOfAniList && failure}
            {shows ? (
              drawn
            ) : (
              <Waiting on="anilist" wordless={one !== waiting}>
                {drawn}
              </Waiting>
            )}
          </Fragment>
        );
      })}
      {!firstOfAniList && failure}

      {quickView}
    </div>
  );
}
