import * as Cell from '@stopdividingbyfour/notebook-react/cell';
import { useState } from 'react';
import type { framing } from '../../data/framing';
import { NumberChoice, TokenBar, TokenLegend } from './TokenBar';

const text = 61;
const counts = [1, 3, 5] as const;
const roles = ['User', 'Assistant', 'User', 'Assistant', 'User'];

export function FramingComparison({ models }: { models: typeof framing }) {
  const [count, setCount] = useState<(typeof counts)[number]>(1);
  const maximum = text + Math.max(...models.flatMap(({ overhead }) => Object.values(overhead)));

  return (
    <Cell.Content data-slot="framing-comparison" className="@container text-xs tabular-nums">
      <Cell.Header>
        <NumberChoice label="Messages" options={counts} value={count} onChange={setCount} />
        <TokenLegend primary="Text" extra="Framing" />
      </Cell.Header>

      <div aria-live="polite" className="space-y-4 p-3.5 sm:p-5">
        <p className="font-medium">{roles.slice(0, count).join(' → ')}</p>
        {models.map(({ model, rule, overhead }) => {
          const cost = overhead[count];
          if (cost === undefined) return null;
          return (
            <TokenBar key={model} maximum={maximum} primary={text} extra={cost}>
              <div className="font-mono font-medium">{model}</div>
              <div className="text-pretty text-muted-foreground">{rule}</div>
            </TokenBar>
          );
        })}
      </div>
      <p className="border-t border-border px-3.5 py-2.5 text-muted-foreground">
        {count === 1
          ? 'The Claude estimate above already includes framing.'
          : 'The registry only measures gpt-6.3-astra for a single user message.'}
      </p>
    </Cell.Content>
  );
}
