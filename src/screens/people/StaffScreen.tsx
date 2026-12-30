// SPDX-License-Identifier: GPL-3.0-or-later
// Somebody who works on shows: whom they speak, and what else they did (docs/02, Studio, staff
// and character).
import { useTranslation } from 'react-i18next';
import { useParams } from 'react-router';
import { Tabs } from '../../components/ui/Tabs';
import { ON_ANILIST, useWorks, worksOf } from '../../features/catalog/people';
import { FavouriteButton } from '../../features/trackers/FavouriteButton';
import { PersonHead } from './PersonHead';
import { SortSwitch, WorksGrid, WorksPage } from './Works';
import { useChoices } from './useChoices';

export function StaffScreen() {
  const id = Number(useParams().id);
  return <Staff key={id} id={id} />;
}

function Staff({ id }: { id: number }) {
  const { t } = useTranslation('people');
  const { sort, setSort, part, setPart } = useChoices();
  const asked = useWorks('staff', id, sort);
  const pages = asked.data?.pages.map(({ staff }) => staff) ?? [];
  const voiced = worksOf(
    pages.flatMap((page) => page.voiced.map(({ anilist_id, character }) => ({ anilist_id, says: character.name }))),
    asked.shows,
  );
  const worked = worksOf(
    pages.flatMap((page) => page.worked.map(({ anilist_id, role }) => ({ anilist_id, says: role }))),
    asked.shows,
  );
  const parts = [
    { value: 'voices', label: t('voice_roles'), works: voiced },
    { value: 'work', label: t('works'), works: worked },
  ].filter(({ works }) => works.length > 0);
  const open = parts.find(({ value }) => value === part) ?? parts[0];
  const grid = (
    <WorksGrid key={open?.value} label={open?.label ?? t('shows')} works={open?.works ?? []} asked={asked} />
  );

  return (
    <WorksPage asked={asked} of={`staff-${id}`}>
      {pages[0] && (
        <PersonHead
          person={pages[0].person}
          facts={pages[0].occupations}
          page={ON_ANILIST.staff(id)}
          actions={<FavouriteButton kind="staff" id={id} />}
        />
      )}
      <div className="flex flex-col gap-4">
        <SortSwitch sort={sort} onSort={setSort} />
        {parts.length > 1 ? (
          <Tabs
            label={t('parts')}
            tabs={parts}
            value={open!.value}
            onChange={(next) => setPart(next === parts[0]!.value ? null : next)}
          >
            {grid}
          </Tabs>
        ) : (
          grid
        )}
      </div>
    </WorksPage>
  );
}
