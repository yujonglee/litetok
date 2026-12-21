import { Button } from '@stopdividingbyfour/ui/components/button';
import { RadioGroup, RadioGroupItem } from '@stopdividingbyfour/ui/components/radio-group';
import { focusRing } from '@stopdividingbyfour/ui/lib/styles';
import { cn } from '@stopdividingbyfour/ui/lib/utils';
import { Share2 } from 'lucide-react';
import { useId, useRef, useSyncExternalStore } from 'react';
import { Tokenizer, tokenizers } from 'stopdividingbyfour/wasm';
import {
  computeNaiveErrorPercent,
  ESTIMATOR_PRESETS,
  formatNaiveDelta,
  getEstimatorDraft,
  getServerEstimatorDraft,
  setEstimatorText,
  setEstimatorTokenizer,
  setShareDialogOpen,
  subscribeEstimatorDraft,
  validateShareText,
} from '../../lib/estimator-draft';
import { MAX_TEXT_BYTES } from '../../lib/shares';

const TOKENIZER_LIST = tokenizers();
const ENCODER = new TextEncoder();

function computeLiveEstimate(text: string, primaryName: string) {
  const bytes = ENCODER.encode(text).byteLength;
  const chars = Array.from(text).length;
  const naive = Math.ceil(chars / 4);
  const nonEmpty = text.trim().length > 0;

  const all = TOKENIZER_LIST.map((name) => ({
    name,
    tokens: nonEmpty ? new Tokenizer(name).countEstimate(text) : 0,
  }));

  const primary = all.find((item) => item.name === primaryName) ?? all[0]!;
  const others = all.filter((item) => item.name !== primary.name);
  const deltaPercent = nonEmpty ? computeNaiveErrorPercent(primary.tokens, naive) : 0;

  return { bytes, chars, naive, primary, others, deltaPercent, nonEmpty };
}

export function TryEstimator() {
  const draft = useSyncExternalStore(subscribeEstimatorDraft, getEstimatorDraft, getServerEstimatorDraft);
  const textareaId = useId();
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  const estimate = computeLiveEstimate(draft.text, draft.tokenizer);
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
          {ESTIMATOR_PRESETS.map((preset) => {
            const active = draft.text === preset.text;
            return (
              <button
                key={preset.id}
                type="button"
                onClick={() => setEstimatorText(preset.text, true)}
                className={cn(
                  'cursor-pointer rounded-full border border-transparent px-2.5 py-0.5 text-xs transition-colors',
                  focusRing,
                  active
                    ? 'bg-card font-medium text-foreground shadow-xs'
                    : 'text-muted-foreground hover:bg-card/60 hover:text-foreground',
                )}
              >
                {preset.label}
              </button>
            );
          })}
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

        <RadioGroup
          aria-label="Primary tokenizer"
          value={draft.tokenizer}
          onValueChange={(value) => {
            if (typeof value === 'string') setEstimatorTokenizer(value);
          }}
          className="inline-flex w-auto flex-wrap items-center gap-1 rounded-full bg-surface/80 p-0.5 dark:bg-surface/60"
        >
          {TOKENIZER_LIST.map((name) => (
            <RadioGroupItem
              key={name}
              value={name}
              className="aspect-auto size-auto cursor-pointer rounded-full border-transparent bg-transparent px-2.5 py-0.5 font-mono text-xs text-muted-foreground after:hidden hover:text-foreground data-checked:border-transparent data-checked:bg-card data-checked:font-medium data-checked:text-foreground data-checked:shadow-xs dark:bg-transparent dark:data-checked:bg-card"
            >
              {name}
            </RadioGroupItem>
          ))}
        </RadioGroup>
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
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3 border-t border-divider bg-card px-3.5 py-3">
        <div className="flex min-w-0 flex-col gap-1">
          <div className="flex flex-wrap items-baseline gap-x-2.5 gap-y-1 tabular-nums">
            <span
              data-slot="try-estimator-tokens"
              className="font-heading text-xl font-semibold tracking-tight text-primary sm:text-2xl"
            >
              ~{estimate.primary.tokens.toLocaleString('en-US')}{' '}
              <span className="text-sm font-medium sm:text-base">
                {estimate.primary.tokens === 1 ? 'token' : 'tokens'}
              </span>
            </span>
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
            {estimate.others.map((item) => (
              <span key={item.name} className="font-mono">
                {item.name}: {item.tokens.toLocaleString('en-US')}
              </span>
            ))}
            <span aria-hidden="true">·</span>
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
