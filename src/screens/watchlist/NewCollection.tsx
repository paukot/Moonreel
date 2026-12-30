// SPDX-License-Identifier: GPL-3.0-or-later
// Makes a collection, which is empty at first (docs/02, My List).
import { FolderPlus } from 'lucide-react';
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { commands } from '../../api/commands';
import { toastError } from '../../app/bannerStore';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { IconButton } from '../../components/ui/IconButton';
import { Input } from '../../components/ui/Input';
import { collectionTab, useLibraryStore } from '../../features/library/store';

export function NewCollection() {
  const { t } = useTranslation(['library', 'common']);
  const form = useId();
  const [open, setOpen] = useState(false);
  const [name, setName] = useState('');
  const made = name.trim();

  async function create() {
    if (!made) return;
    try {
      await commands.library_add_collection(made);
      setOpen(false);
      useLibraryStore.setState({ tab: collectionTab(made) });
    } catch (error) {
      toastError(error);
    }
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        if (next) setName('');
      }}
      trigger={<IconButton label={t('collections.new')} icon={<FolderPlus />} />}
      title={t('collections.new')}
      actions={
        <>
          <DialogClose render={<Button />}>{t('common:cancel')}</DialogClose>
          <Button variant="primary" type="submit" form={form} disabled={!made}>
            {t('collections.create')}
          </Button>
        </>
      }
    >
      <form
        id={form}
        onSubmit={(event) => {
          event.preventDefault();
          void create();
        }}
      >
        <Input
          label={t('collections.name')}
          maxLength={100}
          value={name}
          onChange={(event) => setName(event.target.value)}
        />
      </form>
    </Dialog>
  );
}
