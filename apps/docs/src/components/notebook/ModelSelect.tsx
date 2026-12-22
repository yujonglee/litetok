import {
  Autocomplete,
  Select,
  SelectEmpty,
  SelectGroup,
  SelectInput,
  SelectItem,
  SelectLabel,
  SelectList,
  SelectPopover,
  SelectTrigger,
  SelectValue,
  useFilter,
} from '@stopdividingbyfour/ui/components/select';
import { cn } from '@stopdividingbyfour/ui/lib/utils';
import { useState } from 'react';
import { MODEL_GROUPS, tokenizerForModel } from '../../lib/model-estimates';

const LISTED_MODELS = new Set(MODEL_GROUPS.flatMap((group) => group.models));

export function ModelSelect({
  value,
  onChange,
  onBlur,
  className,
}: {
  value: string;
  onChange: (model: string) => void;
  onBlur?: () => void;
  className?: string;
}) {
  const { contains } = useFilter({ sensitivity: 'base' });
  const [query, setQuery] = useState('');
  const typed = query.trim();
  // Versioned IDs such as gpt-4o-mini resolve by prefix and are not listed individually.
  const unlisted = [...new Set([typed, value])].filter(
    (model) => !LISTED_MODELS.has(model) && tokenizerForModel(model) !== undefined,
  );

  return (
    <Select
      aria-label="Model"
      value={value}
      onChange={(key) => {
        if (typeof key === 'string') onChange(key);
      }}
      onOpenChange={(open) => {
        if (!open) setQuery('');
      }}
      onBlur={onBlur}
      className={cn('w-56 max-w-full min-w-0', className)}
    >
      <SelectTrigger size="sm" className="bg-card px-3 font-mono text-xs">
        <SelectValue className="min-w-0">{() => <span className="truncate">{value}</span>}</SelectValue>
      </SelectTrigger>
      <Autocomplete filter={(text, input) => contains(text, input.trim())} inputValue={query} onInputChange={setQuery}>
        <SelectPopover placement="bottom end" className="flex max-h-80 w-80 max-w-[calc(100vw-2rem)] flex-col">
          <SelectInput aria-label="Search models" placeholder="Search models…" />
          <SelectList
            className="min-h-0 flex-1"
            renderEmptyState={() => <SelectEmpty>No supported model found.</SelectEmpty>}
          >
            {unlisted.length > 0 && (
              <SelectGroup id="unlisted">
                <SelectLabel>Model ID</SelectLabel>
                {unlisted.map((model) => (
                  <ModelItem key={model} model={model} />
                ))}
              </SelectGroup>
            )}
            {MODEL_GROUPS.map((group) => (
              <SelectGroup key={group.label} id={group.label}>
                <SelectLabel>{group.label}</SelectLabel>
                {group.models.map((model) => (
                  <ModelItem key={model} model={model} />
                ))}
              </SelectGroup>
            ))}
          </SelectList>
        </SelectPopover>
      </Autocomplete>
    </Select>
  );
}

function ModelItem({ model }: { model: string }) {
  return (
    <SelectItem id={model} textValue={model} className="font-mono text-xs">
      <span className="min-w-0 whitespace-normal break-all">{model}</span>
    </SelectItem>
  );
}
