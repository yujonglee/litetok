import { Tabs, TabsList, TabsTrigger } from '@litetok/ui/components/tabs';
import { FileCode2, Table2 } from 'lucide-react';
import { notebookFiles, type NotebookId } from './templates';

const tabIcons: Record<NotebookId, typeof FileCode2> = {
  readme: FileCode2,
  data: Table2,
};

export type NotebookTabsProps = {
  active: NotebookId;
  firstSection?: string;
};

export function NotebookTabs({ active, firstSection = '' }: NotebookTabsProps) {
  return (
    <Tabs value={active} className="shrink-0 gap-0 border-b border-border px-2 pt-1 sm:px-4">
      <TabsList
        variant="line"
        aria-label="Open notebooks"
        className="max-w-full justify-start gap-1 overflow-x-auto p-0 [scrollbar-width:none]"
      >
        {notebookFiles.map((file) => {
          const Icon = tabIcons[file.id];
          const isActive = file.id === active;
          const href = isActive && firstSection ? firstSection : file.href;
          return (
            <TabsTrigger
              key={file.id}
              value={file.id}
              nativeButton={false}
              render={<a href={href} aria-current={isActive ? 'page' : undefined} />}
              className="h-full flex-none gap-1 rounded-none px-1.5 py-1.5 font-mono text-xs font-medium group-data-horizontal/tabs:after:bottom-0 after:bg-primary sm:gap-1.5 sm:px-3"
            >
              <Icon aria-hidden="true" className="size-3.5" />
              <span>{file.filename}</span>
            </TabsTrigger>
          );
        })}
      </TabsList>
    </Tabs>
  );
}
