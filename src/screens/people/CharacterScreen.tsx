// SPDX-License-Identifier: GPL-3.0-or-later
// A character: the shows it is in and who speaks it (docs/02, Studio, staff and character).
import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import { useParams } from 'react-router';
import type { CharacterRole } from '../../api/bindings/CharacterRole';
import type { Voice } from '../../api/bindings/Voice';
import { PersonLine } from '../../components/PersonLine';
import { ON_ANILIST, staffPath, useWorks, worksOf } from '../../features/catalog/people';
import { characterRole } from '../../features/show/facts';
import { FavouriteButton } from '../../features/trackers/FavouriteButton';
import { PersonHead } from './PersonHead';
import { SortSwitch, WorksGrid, WorksPage } from './Works';
import { useChoices } from './useChoices';

export function CharacterScreen() {
  const id = Number(useParams().id);
  return <Character key={id} id={id} />;
}

function Character({ id }: { id: number }) {
  const { t } = useTranslation('people');
  const { sort, setSort } = useChoices();
  const asked = useWorks('character', id, sort);
  const pages = asked.data?.pages.map(({ character }) => character) ?? [];
  const roles = pages.flatMap((page) => page.roles);
  const heading = useId();
  return (
    <WorksPage asked={asked} of={`character-${id}`}>
      {pages[0] && (
        <PersonHead
          person={pages[0].character}
          page={ON_ANILIST.character(id)}
          actions={<FavouriteButton kind="character" id={id} />}
        />
      )}
      <Voices roles={roles} />
      <section aria-labelledby={heading} className="flex flex-col gap-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h2 id={heading} className="text-title">
            {t('shows')}
          </h2>
          <SortSwitch sort={sort} onSort={setSort} />
        </div>
        <WorksGrid
          label={t('shows')}
          works={worksOf(
            roles.map(({ anilist_id, role }) => ({ anilist_id, says: characterRole(role) })),
            asked.shows,
          )}
          asked={asked}
        />
      </section>
    </WorksPage>
  );
}

/** Each voice once, in the order of the shows. */
function voicesOf(roles: readonly CharacterRole[]): Voice[] {
  return [...new Map(roles.flatMap(({ voices }) => voices).map((voice) => [voice.person.id, voice] as const)).values()];
}

function Voices({ roles }: { roles: readonly CharacterRole[] }) {
  const { t } = useTranslation('people');
  const heading = useId();
  const voices = voicesOf(roles);
  if (voices.length === 0) return null;
  return (
    <section aria-labelledby={heading} className="flex flex-col gap-3">
      <h2 id={heading} className="text-title">
        {t('voices')}
      </h2>
      <ul className="grid grid-cols-1 gap-3 @sm:grid-cols-2 @lg:grid-cols-4">
        {voices.map(({ person, language }) => (
          <li key={person.id} className="flex rounded-md bg-surface-2">
            <PersonLine name={person.name} image={person.image_url} note={language} to={staffPath(person.id)} />
          </li>
        ))}
      </ul>
    </section>
  );
}
