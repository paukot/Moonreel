// SPDX-License-Identifier: GPL-3.0-or-later
import { Tabs as BaseTabs } from '@base-ui/react/tabs';
import type { ReactNode } from 'react';
import { cn } from './cn';
import { glide, segment } from './segment';

const variants = {
  underline: {
    list: 'gap-x-1 border-b border-border',
    // On the lower edge of its tab, over the line below them all.
    sign: 'h-0.5 translate-y-[calc(var(--active-tab-top)+var(--active-tab-height)-100%)] bg-accent',
    tab: '-mb-px border-b-2 border-transparent px-3 text-text-secondary hover:text-text data-active:text-text',
  },
  /** A switch between a few views of one page. */
  segment: {
    list: segment.track,
    sign: cn(segment.sign, 'h-(--active-tab-height) translate-y-(--active-tab-top)'),
    tab: cn(segment.choice, 'data-active:bg-transparent data-active:text-accent'),
  },
};

/** Tabs for parts of one page. `children` are what the current one shows. */
export function Tabs({
  label,
  tabs,
  value,
  onChange,
  variant = 'underline',
  children,
}: {
  label: string;
  /** A tab has an `id` where something else has to find it. */
  tabs: readonly { value: string; label: ReactNode; id?: string }[];
  value: string;
  onChange: (value: string) => void;
  variant?: keyof typeof variants;
  children: ReactNode;
}) {
  return (
    <BaseTabs.Root value={value} onValueChange={(next) => onChange(next as string)} className="flex flex-col gap-2">
      <BaseTabs.List aria-label={label} className={cn('relative isolate flex flex-wrap', variants[variant].list)}>
        {tabs.map((tab) => (
          <BaseTabs.Tab
            key={tab.value}
            id={tab.id}
            value={tab.value}
            className={cn('min-h-9 text-label select-none controller:min-h-12', variants[variant].tab)}
          >
            {tab.label}
          </BaseTabs.Tab>
        ))}
        <BaseTabs.Indicator
          className={cn(glide, 'w-(--active-tab-width) translate-x-(--active-tab-left)', variants[variant].sign)}
        />
      </BaseTabs.List>
      <BaseTabs.Panel value={value}>{children}</BaseTabs.Panel>
    </BaseTabs.Root>
  );
}
