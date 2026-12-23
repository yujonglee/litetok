import type { computeLiveEstimate } from '../../lib/model-estimates';
import { tokenCount, tokenError } from '../../lib/naive';
import { ComparisonBar } from './ComparisonBar';
import { LiveSummary } from './LiveSummary';

export function TokenComparison({ estimate }: { estimate: ReturnType<typeof computeLiveEstimate> }) {
  const { chars, exact, naive, tokens, nonEmpty } = estimate;
  const maximum = Math.max(1, naive, tokens, exact ?? 0);
  const reference = exact === undefined ? undefined : exact / maximum;

  const summary = [
    `stopdividingbyfour: ${tokenCount(tokens)}`,
    `Characters ÷ 4: ${tokenCount(naive)}`,
    exact === undefined ? 'No exact count available' : `Exact count: ${tokenCount(exact)}`,
  ].join('. ');

  return (
    <div className="flex min-w-0 flex-col justify-center gap-5 border-t border-border bg-card p-4 @3xl:gap-7 @3xl:border-t-0 @3xl:border-l @3xl:p-7">
      <LiveSummary>{summary}</LiveSummary>
      {exact !== undefined && (
        <div data-slot="try-estimator-exact">
          <ComparisonBar label="Exact count" value={tokenCount(exact)} fraction={exact / maximum} tone="exact" />
        </div>
      )}
      <ComparisonBar
        label={`${chars.toLocaleString('en-US')} ${chars === 1 ? 'character' : 'characters'} ÷ 4`}
        value={tokenCount(naive)}
        fraction={naive / maximum}
        tone="baseline"
        reference={reference}
        detail={exact === undefined ? undefined : tokenError(naive, exact)}
      />
      <div data-slot="try-estimator-tokens">
        <ComparisonBar
          label="stopdividingbyfour"
          value={tokenCount(tokens)}
          fraction={tokens / maximum}
          tone="estimate"
          reference={reference}
          detail={exact === undefined ? undefined : tokenError(tokens, exact)}
        />
      </div>
      {nonEmpty && exact === undefined && (
        <p className="text-sm text-muted-foreground">
          {tokens === naive
            ? 'Both estimates agree.'
            : `The estimates differ by ${tokenCount(Math.abs(tokens - naive))}.`}{' '}
          No exact count available for this input and model.
        </p>
      )}
    </div>
  );
}
