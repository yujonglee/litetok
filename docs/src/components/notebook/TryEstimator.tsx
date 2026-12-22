import { Button } from '@stopdividingbyfour/ui/components/button';
import { focusRing } from '@stopdividingbyfour/ui/lib/styles';
import { cn } from '@stopdividingbyfour/ui/lib/utils';
import { Share2 } from 'lucide-react';
import { useId, useRef, useSyncExternalStore } from 'react';
import {
  computeNaiveErrorPercent,
  findSample,
  formatNaiveDelta,
  getEstimatorDraft,
  getServerEstimatorDraft,
  setEstimatorModel,
  setEstimatorText,
  setShareDialogOpen,
  subscribeEstimatorDraft,
  validateShareText,
} from '../../lib/estimator-draft';
import { estimateTokens, includesMessageFraming, tokenizerForModel } from '../../lib/model-estimates';
import { MAX_TEXT_BYTES } from '../../lib/shares';
import { ModelSelect } from './ModelSelect';
import { SampleSelect } from './SampleSelect';

const ENCODER = new TextEncoder();

function computeLiveEstimate(text: string, model: string) {
  const bytes = ENCODER.encode(text).byteLength;
  const chars = Array.from(text).length;
  const naive = Math.ceil(chars / 4);
  const nonEmpty = text.trim().length > 0;

  const tokenizer = tokenizerForModel(model);
  const tokens = nonEmpty && tokenizer ? estimateTokens(tokenizer, text) : 0;
  const framed = tokenizer !== undefined && includesMessageFraming(tokenizer);
  const sample = findSample(text);
  const exact = tokenizer === undefined ? undefined : sample?.exact[tokenizer];
  const deltaPercent = nonEmpty ? computeNaiveErrorPercent(exact ?? tokens, naive) : 0;

  return { bytes, chars, naive, tokens, framed, sample, exact, deltaPercent, nonEmpty };
}

export function TryEstimator() {
  const draft = useSyncExternalStore(subscribeEstimatorDraft, getEstimatorDraft, getServerEstimatorDraft);
  const textareaId = useId();
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  const estimate = computeLiveEstimate(draft.text, draft.model);
  const { sample, exact } = estimate;
  const validationError = validateShareText(draft.text);
  const canShare = !validationError;
  const significantDrift = estimate.nonEmpty && Math.abs(estimate.deltaPercent) >= 15;

  return (
    <div data-slot="try-estimator" className="flex min-w-0 flex-col">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-divider bg-toolbar/55 px-3.5 py-2.5 dark:bg-toolbar/85">
        <div className="flex flex-wrap items-center gap-1.5">
          <label htmlFor={textareaId} className="mr-1 text-xs font-medium text-foreground">
            Try your own text
          </label>
          <SampleSelect value={sample} onChange={(text) => setEstimatorText(text, true)} />
          {draft.text.length > 0 && (
            <button
              type="button"
              onClick={() => {
                setEstimatorText('', true);
                textareaRef.current?.focus();
              }}
              className={cn(
                'cursor-pointer rounded-full border border-transparent px-2 py-0.5 text-xs text-muted-foreground transition-colors hover:text-foreground',
                focusRing,
              )}
            >
              Clear
            </button>
          )}
        </div>

        <ModelSelect value={draft.model} onChange={setEstimatorModel} />
      </div>

      <div className="bg-surface/40 dark:bg-surface/30">
        <textarea
          ref={textareaRef}
          id={textareaId}
          rows={4}
          value={draft.text}
          onChange={(event) => setEstimatorText(event.target.value, true)}
          aria-invalid={estimate.bytes > MAX_TEXT_BYTES}
          placeholder="Paste a prompt, code snippet, JSON, or non-ASCII text…"
          className="block w-full resize-y bg-transparent px-3.5 py-3 font-mono text-xs leading-5.5 text-foreground placeholder:text-muted-foreground/70 focus:outline-none sm:text-[13px]"
        />
        {sample && (
          <p data-slot="try-estimator-source" className="px-3.5 pt-1.5 pb-2.5 text-[11px] text-muted-foreground">
            From our held-out test set, not used for training. Source:{' '}
            <a
              href={sample.source.href}
              target="_blank"
              rel="noreferrer"
              className={cn('break-words rounded-sm underline underline-offset-2 hover:text-foreground', focusRing)}
            >
              {sample.source.name}
            </a>
          </p>
        )}
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3 border-t border-divider bg-card px-3.5 py-3">
        <div className="flex min-w-0 flex-col gap-1">
          <div className="flex flex-wrap items-baseline gap-x-2.5 gap-y-1 tabular-nums">
            <span
              data-slot="try-estimator-tokens"
              className="font-heading text-xl font-semibold tracking-tight text-primary sm:text-2xl"
            >
              ~{estimate.tokens.toLocaleString('en-US')}{' '}
              <span className="text-sm font-medium sm:text-base">{estimate.tokens === 1 ? 'token' : 'tokens'}</span>
            </span>
            {exact !== undefined && (
              <span data-slot="try-estimator-exact" className="text-xs text-muted-foreground">
                exact: <span className="font-mono font-medium text-foreground">{exact.toLocaleString('en-US')}</span>
              </span>
            )}
            <span className="text-xs text-muted-foreground">
              vs <code className="font-mono text-[11px] text-foreground">len/4</code>:{' '}
              <span className="font-mono font-medium text-foreground">{estimate.naive.toLocaleString('en-US')}</span>
            </span>
            {estimate.nonEmpty && (
              <span
                className={cn(
                  'rounded-full px-2 py-0.5 text-[11px] font-medium',
                  significantDrift ? 'bg-warning/15 text-warning' : 'bg-muted text-muted-foreground',
                )}
              >
                {formatNaiveDelta(estimate.deltaPercent)}
              </span>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11px] text-muted-foreground tabular-nums">
            {estimate.framed && (
              <>
                <span>Includes message framing</span>
                <span aria-hidden="true">·</span>
              </>
            )}
            <span>{estimate.chars.toLocaleString('en-US')} chars</span>
            <span aria-hidden="true">·</span>
            <span className={cn('font-mono', estimate.bytes > MAX_TEXT_BYTES && 'font-medium text-destructive')}>
              {estimate.bytes.toLocaleString('en-US')} B / 32 KiB
            </span>
          </div>

          {estimate.bytes > MAX_TEXT_BYTES && (
            <p role="alert" className="text-xs text-destructive">
              Keep shared text under 32 KiB.
            </p>
          )}
        </div>

        <Button
          type="button"
          data-slot="try-estimator-share-button"
          variant={draft.touched ? 'default' : 'outline'}
          disabled={!canShare}
          onClick={() => setShareDialogOpen(true)}
          className={cn(
            'h-9 shrink-0 gap-1.5 rounded-full px-4 text-xs font-medium sm:text-sm',
            !draft.touched && 'border-border-strong text-foreground hover:border-primary/60 hover:text-primary',
          )}
        >
          <Share2 aria-hidden="true" className="size-3.5" />
          <span>{draft.touched ? 'Share your estimate' : 'Share estimate'}</span>
        </Button>
      </div>
    </div>
  );
}
