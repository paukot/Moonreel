// SPDX-License-Identifier: GPL-3.0-or-later
import { useTranslation } from 'react-i18next';
import { Picture } from '../../components/Picture';
import { STATUS_ICONS } from '../../components/statusIcons';
import { Badge } from '../../components/ui/Badge';
import { ListRow } from '../../components/ui/ListRow';
import { Facts } from '../../components/Facts';
import { usePoster, type ShowCardProps } from '../../features/home/showCards';
import { LIST_STATUSES } from '../../features/show/facts';

/** A guess for the height of a row, in pixels. */
export const ROW_HEIGHT = 64;

/** A show in the list view: what its card says, in one line. */
export function ResultRow(props: ShowCardProps) {
  const { t } = useTranslation(['common']);
  const { title, lang, facts, score, status, badge, image, color, show, onClick } = usePoster(props);
  const StatusIcon = status && STATUS_ICONS[status];
  return (
    <ListRow show={show} onClick={onClick}>
      <span className="flex w-full items-center gap-3">
        <span className="h-12 w-8 shrink-0 overflow-hidden rounded-sm bg-surface-3" style={{ backgroundColor: color }}>
          {image && <Picture image={image} width={8} lazy className="size-full" />}
        </span>
        <span className="flex min-w-0 flex-1 flex-col">
          <span lang={lang} className="truncate text-label">
            {title}
          </span>
          <span className="truncate text-caption text-text-secondary">
            <Facts facts={[...facts, ...(score ? [score] : [])]} />
          </span>
        </span>
        {status && StatusIcon && (
          <span className="flex shrink-0 items-center gap-1 text-caption text-text-secondary">
            <StatusIcon className="size-4" />
            {t(LIST_STATUSES[status])}
          </span>
        )}
        {badge && (
          <span className="flex shrink-0">
            <Badge icon={badge.icon}>{badge.label}</Badge>
          </span>
        )}
      </span>
    </ListRow>
  );
}
