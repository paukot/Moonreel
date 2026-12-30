// SPDX-License-Identifier: GPL-3.0-or-later
// A studio and its shows (docs/02, Studio, staff and character).
import { ListFilter } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useNavigate, useParams } from 'react-router';
import { Button } from '../../components/ui/Button';
import { browsePath } from '../../features/browse/filters';
import { ON_ANILIST, useWorks } from '../../features/catalog/people';
import { FavouriteButton } from '../../features/trackers/FavouriteButton';
import { Head } from './PersonHead';
import { SortSwitch, WorksGrid, WorksPage } from './Works';
import { useChoices } from './useChoices';

export function StudioScreen() {
  const id = Number(useParams().id);
  return <Studio key={id} id={id} />;
}

function Studio({ id }: { id: number }) {
  const { t } = useTranslation('people');
  const navigate = useNavigate();
  const { sort, setSort } = useChoices();
  const asked = useWorks('studio', id, sort);
  const studio = asked.data?.pages[0]?.studio;
  return (
    <WorksPage asked={asked} of={`studio-${id}`}>
      {studio && (
        <Head
          name={studio.name}
          page={ON_ANILIST.studio(id)}
          actions={
            <>
              <Button
                icon={<ListFilter />}
                onClick={() => void navigate(browsePath({ studio: { id, name: studio.name } }))}
              >
                {t('filter')}
              </Button>
              <FavouriteButton kind="studio" id={id} />
            </>
          }
        >
          <p className="text-text-secondary">{studio.animation ? t('studio') : t('producer')}</p>
        </Head>
      )}
      <div className="flex flex-col gap-4">
        <SortSwitch sort={sort} onSort={setSort} />
        <WorksGrid label={t('shows')} works={[...asked.shows.values()].map((card) => ({ card }))} asked={asked} />
      </div>
    </WorksPage>
  );
}
