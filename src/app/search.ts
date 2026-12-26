// SPDX-License-Identifier: GPL-3.0-or-later
export const SEARCH_FIELD = 'search-field';

/** Returns whether there is a search field to focus: setup and the player have none. */
export function focusSearch(): boolean {
  const field = document.getElementById(SEARCH_FIELD);
  field?.focus();
  return field !== null;
}
