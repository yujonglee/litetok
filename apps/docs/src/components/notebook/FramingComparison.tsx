import * as Cell from '@stopdividingbyfour/notebook-react/cell';
import { useState } from 'react';
import type { framing } from '../../data/framing';

export function FramingComparison({ models }: { models: typeof framing }) {
  const [text, setText] = useState(8);
  const largest = text + Math.max(...models.map(({ overhead }) => overhead));

  return (
    <Cell.Content data-slot="framing-comparison" className="text-xs tabular-nums">
      <Cell.Header>
        <label className="flex grow items-center gap-3 sm:max-w-xs">
          <span className="shrink-0 font-medium">Text tokens</span>
          <input
            type="range"
            min={1}
            max={128}
            value={text}
            onChange={(event) => setText(event.currentTarget.valueAsNumber)}
            className="h-6 min-w-20 flex-1 cursor-pointer accent-primary focus-visible:ring-2 focus-visible:ring-ring"
          />
          <span aria-hidden="true" className="w-7 text-right font-mono text-sm font-semibold text-primary">
            {text}
          </span>
        </label>
        <div className="flex items-center gap-2 font-medium">
          <span className="flex items-center gap-1.5">
            <span className="size-2.5 rounded-sm bg-primary" /> Text
          </span>
          +
          <span className="flex items-center gap-1.5">
            <span className="size-2.5 rounded-sm bg-chart-3" /> Framing
          </span>
          = Input tokens
        </div>
      </Cell.Header>

      <ul aria-live="polite" className="space-y-4 p-3.5 sm:p-5">
        {models.map(({ model, provider, overhead }) => (
          <li
            key={model}
            className="grid grid-cols-[1fr_auto] items-center gap-x-3 gap-y-1.5 sm:grid-cols-[10rem_1fr_8rem]"
          >
            <div>
              <div className="font-medium">{provider}</div>
              <div className="font-mono text-muted-foreground">{model}</div>
            </div>
            <div
              aria-hidden="true"
              className="col-span-2 row-start-2 flex h-4 overflow-hidden rounded-sm bg-muted/60 sm:col-span-1 sm:row-auto"
            >
              <span className="bg-primary" style={{ width: `${(100 * text) / largest}%` }} />
              <span className="bg-chart-3" style={{ width: `${(100 * overhead) / largest}%` }} />
            </div>
            <div className="text-right font-mono">
              <span className="text-primary">
                {text}
                <span className="sr-only"> text tokens</span>
              </span>
              {' + '}
              <span className="text-chart-3">
                {overhead}
                <span className="sr-only"> framing tokens</span>
              </span>
              {' = '}
              <strong className="inline-block min-w-[3ch] text-sm">{text + overhead}</strong>
              <span className="sr-only"> input tokens</span>
            </div>
          </li>
        ))}
      </ul>
      <p className="border-t border-border px-3.5 py-2.5 text-muted-foreground">
        The registry supplies the framing for one user message. Claude’s request estimate above already includes it.
      </p>
    </Cell.Content>
  );
}
