import * as Cell from '@stopdividingbyfour/notebook-react/cell';
import { Button } from '@stopdividingbyfour/ui/components/button';
import { Textarea } from '@stopdividingbyfour/ui/components/textarea';
import { focusRing } from '@stopdividingbyfour/ui/lib/styles';
import { cn } from '@stopdividingbyfour/ui/lib/utils';
import { Share2 } from 'lucide-react';
import { useRef, useState, useSyncExternalStore } from 'react';
import type { SavedDraft } from '../../lib/draft-url';
import {
  draftFrom,
  ESTIMATOR_TEXT_ID,
  findSample,
  getEstimatorDraft,
  setEstimatorModel,
  setEstimatorText,
  setShareDialogOpen,
  subscribeEstimatorDraft,
  validateShareText,
} from '../../lib/estimator-draft';
import { estimateTokens, includesMessageFraming, tokenizerForModel } from '../../lib/model-estimates';
import { computeNaiveErrorPercent, formatNaiveDelta, naiveTokens } from '../../lib/naive';
import { MAX_TEXT_BYTES, TEXT_LIMIT, TEXT_TOO_LONG } from '../../lib/shares';
import { ModelSelect } from './ModelSelect';
import { SampleSelect } from './SampleSelect';

const ENCODER = new TextEncoder();

function computeLiveEstimate(text: string, model: string, savedCount?: number | null) {
  const bytes = ENCODER.encode(text).byteLength;
  const chars = Array.from(text).length;
  const naive = naiveTokens(chars);
  const nonEmpty = text.trim().length > 0;

  const tokenizer = tokenizerForModel(model);
  const tokens = nonEmpty && tokenizer ? estimateTokens(model, tokenizer, text) : 0;
  const framed = tokenizer !== undefined && includesMessageFraming(tokenizer);
  const sample = findSample(text);
  const exact = savedCount ?? (tokenizer === undefined ? undefined : sample?.exact[tokenizer]);
  const deltaPercent = nonEmpty ? computeNaiveErrorPercent(tokens, naive, exact) : 0;

  return { bytes, chars, naive, tokens, framed, sample, exact, deltaPercent, nonEmpty };
}

/** `saved` is the share a page was rendered for. It must be a prop, since the Worker serves many visitors. */
export function TryEstimator({ saved }: { saved?: SavedDraft }) {
  const [renderedDraft] = useState(() => draftFrom(saved));
  const draft = useSyncExternalStore(subscribeEstimatorDraft, getEstimatorDraft, () => renderedDraft);
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  const estimate = computeLiveEstimate(draft.text, draft.model, draft.exactTokens);
  const { sample, exact } = estimate;
  const validationError = validateShareText(draft.text);
  const canShare = !validationError;
  const significantDrift = estimate.nonEmpty && Math.round(Math.abs(estimate.deltaPercent)) >= 15;

  return (
    <Cell.Content data-slot="try-estimator" className="flex flex-col">
      <Cell.Header>
        <div className="flex flex-wrap items-center gap-1.5">
          <label htmlFor={ESTIMATOR_TEXT_ID} className="mr-1 text-xs font-medium text-foreground">
            Try your own text
          </label>
          <SampleSelect value={sample} onChange={setEstimatorText} />
          {draft.text.length > 0 && (
            <Button
              type="button"
              variant="ghost"
              size="xs"
              onClick={() => {
                setEstimatorText('');
                textareaRef.current?.focus();
              }}
              className="rounded-full font-normal focus-visible:outline-hidden text-muted-foreground"
            >
              Clear
            </Button>
          )}
        </div>

        <ModelSelect value={draft.model} onChange={setEstimatorModel} />
      </Cell.Header>

      <Textarea
        ref={textareaRef}
        id={ESTIMATOR_TEXT_ID}
        rows={4}
        value={draft.text}
        onChange={(event) => setEstimatorText(event.target.value)}
        aria-invalid={estimate.bytes > MAX_TEXT_BYTES}
        placeholder="Paste a prompt, code snippet, JSON, or non-ASCII text…"
        className="field-sizing-fixed resize-y rounded-none border-0 px-3.5 py-3 font-mono text-xs leading-5.5 focus-visible:ring-inset sm:text-[13px] md:text-[13px] dark:bg-transparent"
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

      <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border bg-card px-3.5 py-3">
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
              {estimate.bytes.toLocaleString('en-US')} B / {TEXT_LIMIT}
            </span>
          </div>

          {estimate.bytes > MAX_TEXT_BYTES && (
            <p role="alert" className="text-xs text-destructive">
              {TEXT_TOO_LONG}
            </p>
          )}
          {draft.exceedsUrlLimit && canShare && (
            <p role="status" className="text-xs text-muted-foreground">
              This draft is too long for the address bar. Use Share to copy a link.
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
            !draft.touched && 'border-input text-foreground hover:border-primary/60 hover:text-primary',
          )}
        >
          <Share2 aria-hidden="true" className="size-3.5" />
          <span>{draft.touched ? 'Share your estimate' : 'Share estimate'}</span>
        </Button>
      </div>
    </Cell.Content>
  );
}
