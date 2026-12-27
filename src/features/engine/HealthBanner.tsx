// SPDX-License-Identifier: GPL-3.0-or-later
// Plays fail on several shows (docs/04, Health): what there is to do about it now.
import { useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { Link, useLocation, useNavigate } from 'react-router';
import { commands } from '../../api/commands';
import { Banner } from '../../components/ui/Banner';
import { Button } from '../../components/ui/Button';
import { enginePacksQuery, usePackChange } from './queries';
import type { Advice } from './state';
import { useBannerStore } from './store';
import { openUntested } from './untested';
import { ENGINE_PAGE } from './useEngineMirror';

export function HealthBanner({ advice }: { advice: Advice }) {
  const { t } = useTranslation('notices');
  const client = useQueryClient();
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const onPage = pathname === ENGINE_PAGE;
  const openPage = () => void navigate(ENGINE_PAGE, { replace: pathname.startsWith('/settings/') });

  // Why it failed becomes the text of the banner.
  const check = usePackChange(commands.engine_check_updates, {
    onError: () => void client.invalidateQueries({ queryKey: enginePacksQuery.queryKey }),
  });
  const install = usePackChange(commands.engine_install_pack);
  const remove = usePackChange(commands.engine_remove_pack);

  // Written out, so that the check of the strings finds them.
  const { text, label, act } = {
    leave_untested: () => ({
      text: t('health.untested'),
      label: t('health.leave_untested'),
      act: () => advice.kind === 'leave_untested' && remove.mutate(advice.pack),
    }),
    // Installing the newest one takes the pin away.
    unpin: () => ({
      text: t('health.pinned'),
      label: t('health.unpin'),
      act: () => advice.kind === 'unpin' && install.mutate(advice.pack),
    }),
    update: () => ({
      text: t('health.update'),
      label: t('health.install'),
      act: () => advice.kind === 'update' && install.mutate(advice.pack),
    }),
    needs_app: () => ({ text: t('health.needs_app'), label: t('health.open'), act: openPage }),
    check: () => ({ text: t('health.changed'), label: t('health.check'), act: () => check.mutate() }),
    check_failed: () => ({
      text: t('health.check_failed'),
      label: t('health.check_again'),
      act: () => check.mutate(),
    }),
    nothing_works: () => ({ text: t('health.nothing_works'), label: t('health.open'), act: openPage }),
    try_newest: () => ({ text: t('health.nothing_newer'), label: t('health.try_newest'), act: openUntested }),
  }[advice.kind]();
  const leadsToPage = advice.kind === 'needs_app' || advice.kind === 'nothing_works';

  return (
    <Banner
      level="warning"
      action={
        <>
          {!onPage && !leadsToPage && (
            <Link
              to={ENGINE_PAGE}
              className="rounded-sm text-label text-text-secondary underline underline-offset-4 hover:text-text"
            >
              {t('health.page')}
            </Link>
          )}
          {!(onPage && leadsToPage) && (
            <Button loading={check.isPending || install.isPending || remove.isPending} onClick={act}>
              {label}
            </Button>
          )}
        </>
      }
      onDismiss={() => useBannerStore.setState({ health: advice.kind })}
    >
      {text}
    </Banner>
  );
}
