// SPDX-License-Identifier: GPL-3.0-or-later
import { useMutation } from '@tanstack/react-query';
import { commands } from '../../api/commands';
import { toastError } from '../../app/bannerStore';

/** Tells nothing more of a version. The About page still offers it. */
export const useSkip = () => useMutation({ mutationFn: commands.updates_skip_app, onError: toastError }).mutate;
