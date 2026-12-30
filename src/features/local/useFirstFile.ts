// SPDX-License-Identifier: GPL-3.0-or-later
import { useQueryClient } from '@tanstack/react-query';
import type { LocalMediaFile } from '../../api/bindings/LocalMediaFile';
import type { WantedShow } from '../../api/bindings/WantedShow';
import { toastError } from '../../app/toastError';
import { showFilesQuery } from './queries';

/** Does something with the first file of a show or a folder, which has them in the order of their episodes. */
export function useFirstFile() {
  const client = useQueryClient();
  return async (show: WantedShow, then: (file: LocalMediaFile) => unknown) => {
    try {
      const [first] = await client.query(showFilesQuery(show));
      if (first) await then(first);
    } catch (failed) {
      toastError(failed);
    }
  };
}
