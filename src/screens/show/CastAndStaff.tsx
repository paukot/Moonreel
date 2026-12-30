// SPDX-License-Identifier: GPL-3.0-or-later
// Who is in a show, who speaks them and who made it (docs/02, Show page).
import { useQuery } from '@tanstack/react-query';
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ShowInfo } from '../../api/bindings/ShowInfo';
import { commands } from '../../api/commands';
import { GENRES_AND_TAGS } from '../../app/lifetimes';
import { PersonLine } from '../../components/PersonLine';
import { Select } from '../../components/ui/Select';
import { characterPath, staffPath } from '../../features/catalog/people';
import { characterRole } from '../../features/show/facts';

/** What AniList calls the language that is shown first. */
const FIRST = 'Japanese';

export function CastAndStaff({ info }: { info: ShowInfo }) {
  return (
    <div className="flex flex-col gap-8">
      {info.characters.length > 0 && <Cast info={info} />}
      {info.staff.length > 0 && <Staff staff={info.staff} />}
    </div>
  );
}

function Cast({ info }: { info: ShowInfo }) {
  const { t } = useTranslation('show');
  const heading = useId();
  const label = useId();
  // The page itself knows one voice of each. Without an answer it stays at that.
  const cast = useQuery({
    queryKey: ['catalog_cast', info.anilist_id],
    queryFn: () => commands.catalog_cast(info.anilist_id),
    staleTime: GENRES_AND_TAGS,
  });
  const [chosen, setChosen] = useState<string>();
  const languages = [
    ...new Set(cast.data?.flatMap(({ voices }) => voices.flatMap(({ language }) => language ?? []))),
  ].sort((one, other) => Number(other === FIRST) - Number(one === FIRST) || one.localeCompare(other));
  const language = chosen ?? languages[0];

  return (
    <section aria-labelledby={heading} className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 id={heading} className="text-title">
          {t('characters')}
        </h2>
        {language !== undefined && languages.length > 1 && (
          <div className="flex flex-wrap items-center gap-2">
            <span id={label} className="text-label text-text-secondary">
              {t('voices_in')}
            </span>
            <Select
              aria-labelledby={label}
              value={language}
              onChange={setChosen}
              options={languages.map((name) => ({ value: name, label: name }))}
            />
          </div>
        )}
      </div>
      <ul className="grid grid-cols-1 gap-3 @sm:grid-cols-2 @lg:grid-cols-3">
        {info.characters.map((character, at) => {
          const voices = cast.data?.find((one) => one.character.id === character.id)?.voices;
          const voice = voices
            ? voices.find((one) => one.language === language)?.person
            : character.va_name && { id: character.va_id, name: character.va_name, image_url: character.va_image_url };
          return (
            <li key={at} className="flex rounded-lg bg-surface-2">
              <PersonLine
                name={character.name}
                image={character.image_url}
                note={characterRole(character.role)}
                to={character.id === null ? undefined : characterPath(character.id)}
              />
              {voice && (
                <PersonLine
                  name={voice.name}
                  image={voice.image_url}
                  note={t('voice')}
                  to={voice.id === null ? undefined : staffPath(voice.id)}
                  atEnd
                />
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}

function Staff({ staff }: { staff: ShowInfo['staff'] }) {
  const { t } = useTranslation('show');
  const heading = useId();
  return (
    <section aria-labelledby={heading} className="flex flex-col gap-3">
      <h2 id={heading} className="text-title">
        {t('staff')}
      </h2>
      <ul className="grid grid-cols-1 gap-3 @sm:grid-cols-2 @lg:grid-cols-3">
        {staff.map((person, at) => (
          <li key={at} className="flex rounded-lg bg-surface-2">
            {/* AniList writes what somebody did in English. */}
            <PersonLine
              name={person.name}
              image={person.image_url}
              note={person.role && <span lang="en">{person.role}</span>}
              to={person.id === null ? undefined : staffPath(person.id)}
            />
          </li>
        ))}
      </ul>
    </section>
  );
}
