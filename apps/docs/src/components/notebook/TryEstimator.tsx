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
import { computeLiveEstimate } from '../../lib/model-estimates';
import { MAX_TEXT_BYTES, TEXT_LIMIT, TEXT_TOO_LONG } from '../../lib/shares';
import { ModelSelect } from './ModelSelect';
import { SampleSelect } from './SampleSelect';
import { TokenComparison } from './TokenComparison';

/** `saved` is the share a page was rendered for. It must be a prop, since the Worker serves many visitors. */
export function TryEstimator({ saved }: { saved?: SavedDraft }) {
  const [renderedDraft] = useState(() => draftFrom(saved));
  const draft = useSyncExternalStore(subscribeEstimatorDraft, getEstimatorDraft, () => renderedDraft);
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  const sample = findSample(draft.text);
  const estimate = computeLiveEstimate(draft, sample);
  const validationError = validateShareText(draft.text);
  const canShare = !validationError;

  return (
    <Cell.Content data-slot="try-estimator" className="@container">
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

      <div className="grid @3xl:grid-cols-2">
        <div className="flex min-w-0 flex-col">
          <Textarea
            ref={textareaRef}
            id={ESTIMATOR_TEXT_ID}
            rows={8}
            value={draft.text}
            onChange={(event) => setEstimatorText(event.target.value)}
            aria-invalid={estimate.bytes > MAX_TEXT_BYTES}
            placeholder="Paste a prompt, code snippet, JSON, or non-ASCII text…"
            className="field-sizing-fixed grow resize-y rounded-none border-0 px-4 py-3 font-mono text-sm leading-5.5 focus-visible:ring-inset @3xl:h-[calc(15lh+1.5rem)] dark:bg-transparent"
          />
          {sample && (
            <p data-slot="try-estimator-source" className="px-4 pt-1.5 pb-3 text-xs text-muted-foreground">
              Held-out sample from{' '}
              <a
                href={sample.source.href}
                target="_blank"
                rel="noreferrer"
                className={cn('wrap-anywhere rounded-sm underline underline-offset-2 hover:text-foreground', focusRing)}
              >
                {sample.source.name}
              </a>
            </p>
          )}
        </div>
        <TokenComparison estimate={estimate} />
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border bg-card px-3.5 py-3">
        <div className="flex min-w-0 flex-col gap-1">
          <div className="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11px] text-muted-foreground tabular-nums">
            {estimate.framed && (
              <>
                <span>Includes message framing</span>
                <span aria-hidden="true">·</span>
              </>
            )}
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
