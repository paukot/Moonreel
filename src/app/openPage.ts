// SPDX-License-Identifier: GPL-3.0-or-later
// Pages and folders outside Moonreel, which the host opens in the programs of the user.
import type { AnilistId } from '../api/bindings/AnilistId';
import { commands } from '../api/commands';
import { toastError } from './toastError';

const orSayWhy = (opening: Promise<unknown>) => void opening.catch(toastError);

/** A page of one of the few sites the host has on its list. */
export const openPage = (address: string) => orSayWhy(commands.app_open_external(address));

/** A page that AniList names for the show, on whatever site it is. */
export const openLinkOf = (show: AnilistId, address: string) => orSayWhy(commands.catalog_open_link(show, address));

/** Shows a file of the library in its folder. */
export const revealFile = (id: number) => orSayWhy(commands.local_reveal_file(id));
