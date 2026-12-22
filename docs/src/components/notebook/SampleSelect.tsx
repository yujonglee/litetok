import {
  Select,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectList,
  SelectPopover,
  SelectTrigger,
  SelectValue,
} from '@stopdividingbyfour/ui/components/select';
import type { CorpusSample } from '../../lib/corpus-samples';
import samples from '../../lib/corpus-samples.ts?samples';

export function SampleSelect({
  value,
  onChange,
}: {
  value: CorpusSample | undefined;
  onChange: (text: string) => void;
}) {
  return (
    <Select
      aria-label="Test set sample"
      value={value?.id ?? null}
      onChange={(key) => {
        const sample = samples.find(({ id }) => id === key);
        if (sample) onChange(sample.text);
      }}
      className="min-w-0"
    >
      <SelectTrigger size="sm" className="bg-card px-3 text-xs">
        <SelectValue>
          {() => (
            <span>
              Test set{value ? ': ' : ' samples'}
              {value && <span className="font-medium">{value.label}</span>}
            </span>
          )}
        </SelectValue>
      </SelectTrigger>
      <SelectPopover className="w-60 max-w-[calc(100vw-2rem)]">
        <SelectList>
          <SelectGroup>
            <SelectLabel>Test set, not used for training</SelectLabel>
            {samples.map(({ id, label }) => (
              <SelectItem key={id} id={id} textValue={label} className="text-xs">
                {label}
              </SelectItem>
            ))}
          </SelectGroup>
        </SelectList>
      </SelectPopover>
    </Select>
  );
}
