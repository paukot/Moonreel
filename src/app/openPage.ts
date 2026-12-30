// SPDX-License-Identifier: GPL-3.0-or-later
// Pages outside Moonreel, which the host opens in the user's browser.
import type { AnilistId } from '../api/bindings/AnilistId';
import { commands } from '../api/commands';
import { toIpcError } from '../api/ipc';
import { showToast } from '../components/ui/toasts';
import { errorText } from './errorText';

const orSayWhy = (opening: Promise<unknown>) =>
  void opening.catch((error: unknown) => {
    const { title, body } = errorText(toIpcError(error));
    showToast({ level: 'danger', title, message: body });
  });

/** A page of one of the few sites the host has on its list. */
export const openPage = (address: string) => orSayWhy(commands.app_open_external(address));

/** A page that AniList names for the show, on whatever site it is. */
export const openLinkOf = (show: AnilistId, address: string) => orSayWhy(commands.catalog_open_link(show, address));
