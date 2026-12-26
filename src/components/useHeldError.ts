// SPDX-License-Identifier: GPL-3.0-or-later
import { useState } from 'react';

/**
 * Why a query with nothing to show failed, held while it asks again. TanStack Query drops the
 * error of such a query as soon as it fetches, and with it the message and the button that was
 * just pressed. `of` names what is asked for, where one component asks for several things: once
 * another is asked for, the failure says nothing any more, also when the first is come back to.
 */
export function useHeldError(
  { error, data, isFetching }: { error: Error | null; data: unknown; isFetching: boolean },
  of = '',
) {
  const [last, setLast] = useState<{ error: Error; of: string }>();
  if (error && (last?.error !== error || last.of !== of)) setLast({ error, of });
  else if (last && last.of !== of) setLast(undefined);
  const asking = data === undefined && isFetching && last?.of === of;
  return error ?? (asking ? last.error : null);
}
