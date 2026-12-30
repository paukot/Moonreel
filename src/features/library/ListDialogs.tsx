// SPDX-License-Identifier: GPL-3.0-or-later
// The list editor and "Watch again?", over whatever page asked for them.
import { useQuery } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { toastError } from '../../app/bannerStore';
import { RemoveDialog } from '../../components/RemoveDialog';
import { Button } from '../../components/ui/Button';
import { Dialog } from '../../components/ui/Dialog';
import { titleLang } from '../show/facts';
import { useNaming } from '../show/named';
import { useShowActions } from '../show/useShowActions';
import { ListEditor } from './ListEditor';
import { closeEditor, useListStore } from './listStore';
import { entryQuery } from './queries';

function Editor({ show, open, returnFocus }: NonNullable<ReturnType<typeof useListStore.getState>['editing']>) {
  const edited = useQuery({ ...entryQuery(show), enabled: open });
  const naming = useNaming();
  const actions = useShowActions({ anilist: show });
  const [removing, setRemoving] = useState(false);
  const failed = edited.error;
  useEffect(() => {
    if (!failed) return;
    toastError(failed);
    closeEditor();
  }, [failed]);
  if (!edited.data) return null;
  return (
    <>
      <ListEditor
        edited={edited.data}
        open={open}
        onOpenChange={(next) => !next && closeEditor()}
        onRemove={() => {
          closeEditor();
          setRemoving(true);
        }}
        returnFocus={returnFocus}
      />
      <RemoveDialog
        title={naming(edited.data.show.info, edited.data.show.title)}
        open={removing}
        onOpenChange={setRemoving}
        onRemove={actions.remove}
        returnFocus={returnFocus}
      />
    </>
  );
}

/** Asked when a completed show is played. */
function WatchAgain({ show, title, go }: NonNullable<ReturnType<typeof useListStore.getState>['again']>) {
  const { t } = useTranslation('library');
  const { change } = useShowActions({ anilist: show });
  const [busy, setBusy] = useState(false);
  const over = () => useListStore.setState({ again: null });
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && over()}
      title={t('again.title')}
      busy={busy}
      focusPrimary
      actions={
        <>
          <Button
            disabled={busy}
            onClick={() => {
              useListStore.setState(({ onlyLooked }) => ({ again: null, onlyLooked: new Set(onlyLooked).add(show) }));
              go();
            }}
          >
            {t('again.only')}
          </Button>
          <Button
            variant="primary"
            loading={busy}
            onClick={async () => {
              setBusy(true);
              const failure = await change({ status: 'rewatching' });
              over();
              // The episode was asked for in any case.
              failure?.tell();
              go();
            }}
          >
            {t('again.yes')}
          </Button>
        </>
      }
    >
      <p lang={titleLang(title)}>{title}</p>
      <p className="mt-2 text-text-secondary">{t('again.body')}</p>
    </Dialog>
  );
}

export function ListDialogs() {
  const { editing, again } = useListStore();
  return (
    <>
      {editing && <Editor key={editing.openings} {...editing} />}
      {again && <WatchAgain key={again.show} {...again} />}
    </>
  );
}
