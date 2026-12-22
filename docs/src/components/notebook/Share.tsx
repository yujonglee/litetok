import { Button, buttonVariants } from '@stopdividingbyfour/ui/components/button';
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@stopdividingbyfour/ui/components/dialog';
import { Textarea } from '@stopdividingbyfour/ui/components/textarea';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@stopdividingbyfour/ui/components/tooltip';
import { cn } from '@stopdividingbyfour/ui/lib/utils';
import { useForm } from '@tanstack/react-form';
import { QueryClient, QueryClientProvider, useMutation, useQuery } from '@tanstack/react-query';
import { ArrowUpRight, Check, Copy, Link2, Pencil, Share2, X } from 'lucide-react';
import { useEffect, useId, useMemo, useState, useSyncExternalStore } from 'react';
import { z } from 'zod';
import {
  getEstimatorDraft,
  getServerEstimatorDraft,
  setEstimatorModel,
  setEstimatorText,
  setShareDialogOpen,
  subscribeEstimatorDraft,
  validateShareText,
} from '../../lib/estimator-draft';
import { estimateTokens, tokenizerForModel } from '../../lib/model-estimates';
import { shareQueries, type ShareDraft } from '../../lib/share-queries';
import { MAX_TEXT_BYTES } from '../../lib/shares';
import { ModelSelect } from './ModelSelect';
import { ShareCounts } from './ShareCounts';

const ENCODER = new TextEncoder();

// Draft previews only use the bundled Latin fonts. See `socialImage`.
const NEEDS_FALLBACK_FONT = /[^\p{Script=Latin}\p{Script=Common}\p{Script=Inherited}]|\p{Emoji_Presentation}/u;

const shareFormSchema = z.object({
  text: z
    .string()
    .refine((value) => value.trim().length > 0, 'Enter text to share.')
    .refine((value) => ENCODER.encode(value).byteLength <= MAX_TEXT_BYTES, 'Keep shared text under 32 KiB.'),
  model: z.string().refine((value) => tokenizerForModel(value) !== undefined, 'Select a supported model.'),
});

const queryClient = new QueryClient();

function sameDraft(a: ShareDraft | undefined, b: ShareDraft): boolean {
  return a?.text === b.text && a.model === b.model;
}

export function Share(props: { worker: string; className?: string }) {
  return (
    <QueryClientProvider client={queryClient}>
      <ShareDialog {...props} />
    </QueryClientProvider>
  );
}

/** Traces the card layout: header, excerpt, then error bars. */
function CardSkeleton() {
  return (
    <div
      role="status"
      aria-label="Rendering preview card"
      className="flex size-full animate-pulse flex-col justify-between p-[6%] motion-reduce:animate-none"
    >
      <div className="flex justify-between">
        <div className="h-4 w-2/5 rounded bg-muted" />
        <div className="h-4 w-1/5 rounded bg-muted" />
      </div>
      <div className="flex flex-col gap-2.5">
        <div className="h-5 w-full rounded bg-muted" />
        <div className="h-5 w-3/4 rounded bg-muted" />
      </div>
      <div className="flex flex-col gap-2.5">
        <div className="h-6 w-3/5 rounded bg-muted" />
        <div className="h-6 w-1/4 rounded bg-muted" />
      </div>
    </div>
  );
}

function ShareDialog({ worker, className }: { worker: string; className?: string }) {
  const draft = useSyncExternalStore(subscribeEstimatorDraft, getEstimatorDraft, getServerEstimatorDraft);
  const open = draft.shareDialogOpen;

  const [copied, setCopied] = useState(false);
  const [editingText, setEditingText] = useState(false);
  const textId = useId();
  const errorId = useId();

  const queries = useMemo(() => shareQueries(worker), [worker]);
  const textValidationError = validateShareText(draft.text);
  const previewing = open && !textValidationError;
  const exact = useQuery({ ...queries.exactCount(draft), enabled: previewing });
  // The card shows the exact count, so it renders once that settles, with or without a number.
  const card = useQuery({ ...queries.card(draft, exact.data ?? null), enabled: previewing && !exact.isPending });
  const create = useMutation(queries.create());

  const form = useForm({
    defaultValues: {
      text: draft.text,
      model: draft.model,
    },
    validators: {
      onChange: shareFormSchema,
      onSubmit: shareFormSchema,
    },
    listeners: {
      onChange: ({ formApi }) => {
        const { text, model } = formApi.state.values;
        if (text !== getEstimatorDraft().text) setEstimatorText(text, true);
        if (model !== getEstimatorDraft().model) setEstimatorModel(model);
      },
    },
    onSubmit: async ({ value, formApi }) => {
      const url = await create.mutateAsync(value).catch(() => undefined);
      if (url === undefined || !sameDraft(value, formApi.state.values)) return;
      navigator.clipboard?.writeText(url).then(
        () => setCopied(true),
        () => {},
      );
    },
  });

  // Keep form in sync whenever the draft changes from the inline playground.
  useEffect(() => {
    if (form.state.values.text !== draft.text) {
      form.setFieldValue('text', draft.text);
    }
    if (form.state.values.model !== draft.model) {
      form.setFieldValue('model', draft.model);
    }
  }, [draft.text, draft.model, form]);

  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), 1800);
    return () => window.clearTimeout(timer);
  }, [copied]);

  const handleCopy = async (url: string) => {
    try {
      await navigator.clipboard.writeText(url);
      setCopied(true);
    } catch {
      setCopied(false);
    }
  };

  const isCurrent = sameDraft(create.variables, draft);
  const activeShareUrl = isCurrent ? create.data : undefined;
  const cardUrl = textValidationError ? undefined : activeShareUrl ? `${activeShareUrl}/og.png` : card.data;
  const cardLoading = previewing && !activeShareUrl && (exact.isPending || card.isFetching);
  const tokenizer = tokenizerForModel(draft.model);
  const showEditor = editingText || Boolean(textValidationError);
  const bytes = ENCODER.encode(draft.text).byteLength;
  const chars = Array.from(draft.text).length;

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setShareDialogOpen(next);
        if (!next) {
          setCopied(false);
          setEditingText(false);
        }
      }}
    >
      <TooltipProvider delay={200}>
        <Tooltip>
          <DialogTrigger
            render={
              <TooltipTrigger
                render={
                  <Button
                    type="button"
                    data-slot="notebook-share-button"
                    aria-label="Share token estimate"
                    className={cn(
                      'h-7 shrink-0 gap-1.5 whitespace-nowrap rounded-full px-3 text-xs font-medium max-[480px]:size-7 max-[480px]:px-0 sm:h-10 sm:gap-2 sm:px-4 sm:text-sm',
                      className,
                    )}
                  />
                }
              />
            }
          >
            <Share2 aria-hidden="true" className="size-3.5 sm:size-4" />
            <span className="max-[480px]:sr-only">Share</span>
          </DialogTrigger>
          <TooltipContent side="bottom" sideOffset={6}>
            Share token estimate
          </TooltipContent>
        </Tooltip>
      </TooltipProvider>

      <DialogContent
        data-slot="notebook-share-modal"
        showCloseButton={false}
        className="gap-4 overflow-x-hidden p-5 sm:max-w-[520px] sm:p-6"
      >
        <div className="flex items-start justify-between gap-3">
          <DialogHeader className="gap-1">
            <DialogTitle className="font-heading text-lg leading-snug font-medium text-foreground">
              Share token estimate
            </DialogTitle>
            <DialogDescription className="text-xs leading-relaxed text-muted-foreground">
              Creates a public link with your text and token estimate.
            </DialogDescription>
          </DialogHeader>
          <DialogClose
            render={
              <Button
                type="button"
                variant="ghost"
                size="icon"
                aria-label="Close"
                className="-mt-1 -mr-1 size-8 shrink-0 rounded-full text-muted-foreground hover:text-foreground"
              />
            }
          >
            <X aria-hidden="true" className="size-4" />
          </DialogClose>
        </div>

        <form
          onSubmit={(event) => {
            event.preventDefault();
            event.stopPropagation();
            void form.handleSubmit();
          }}
          className="flex min-w-0 flex-col gap-4"
        >
          <div className="flex flex-col gap-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span aria-hidden="true" className="text-xs font-medium text-muted-foreground">
                Model
              </span>
              <form.Field name="model">
                {(field) => (
                  <ModelSelect value={field.state.value} onChange={field.handleChange} onBlur={field.handleBlur} />
                )}
              </form.Field>
            </div>

            <div
              data-slot="notebook-share-og-preview"
              className="relative aspect-[1200/630] w-full overflow-hidden rounded-xl border border-border bg-card"
            >
              {cardUrl ? (
                <img
                  src={cardUrl}
                  alt={`Open Graph preview for ${draft.model} token estimate`}
                  className={cn(
                    'block size-full object-cover transition-opacity duration-150',
                    cardLoading && 'opacity-60',
                  )}
                />
              ) : cardLoading ? (
                <CardSkeleton />
              ) : (
                <div className="flex size-full items-center justify-center px-4 text-center text-xs text-muted-foreground">
                  {card.error?.message ?? 'Enter text to preview the share card.'}
                </div>
              )}
              {cardLoading && cardUrl && (
                <span className="pointer-events-none absolute right-2.5 bottom-2.5 rounded-full bg-popover/90 px-2.5 py-0.5 text-[11px] font-medium text-muted-foreground shadow-xs">
                  Updating…
                </span>
              )}
            </div>

            {previewing && tokenizer && <ShareCounts estimate={estimateTokens(tokenizer, draft.text)} exact={exact} />}

            {!activeShareUrl && NEEDS_FALLBACK_FONT.test(draft.text) && (
              <p className="text-xs text-muted-foreground">
                Emoji and non-Latin characters may show as boxes until you create the link.
              </p>
            )}

            <div className="flex flex-col gap-2">
              <div className="flex items-center justify-between gap-2 rounded-xl border border-border bg-card px-3 py-2">
                <div className="flex min-w-0 flex-1 items-center gap-2 text-xs">
                  <span className="min-w-0 flex-1 truncate font-mono text-foreground">
                    {draft.text.trim() ? draft.text.replace(/\s+/g, ' ').trim() : 'No text entered'}
                  </span>
                  <span className="shrink-0 font-mono text-[11px] text-muted-foreground tabular-nums">
                    {chars.toLocaleString('en-US')} chars · {bytes.toLocaleString('en-US')} B
                  </span>
                </div>
                <Button
                  type="button"
                  variant="ghost"
                  size="xs"
                  aria-expanded={showEditor}
                  aria-controls={textId}
                  onClick={() => setEditingText((prev) => !prev)}
                  className="shrink-0 text-muted-foreground hover:text-foreground"
                >
                  <Pencil aria-hidden="true" className="size-3" />
                  <span>{showEditor ? 'Done' : 'Edit'}</span>
                </Button>
              </div>

              {showEditor && (
                <form.Field name="text">
                  {(field) => {
                    const fieldError = !field.state.meta.isValid
                      ? field.state.meta.errors
                          .map((error) => (typeof error === 'string' ? error : error?.message))
                          .filter(Boolean)
                          .join(' ')
                      : undefined;
                    return (
                      <div className="flex flex-col gap-1.5">
                        <label htmlFor={textId} className="sr-only">
                          Text to estimate and share
                        </label>
                        <Textarea
                          id={textId}
                          name={field.name}
                          rows={4}
                          value={field.state.value}
                          onBlur={field.handleBlur}
                          onChange={(event) => field.handleChange(event.target.value)}
                          aria-invalid={Boolean(fieldError)}
                          aria-describedby={fieldError ? errorId : undefined}
                          placeholder="Paste text or code to estimate and share…"
                          className="field-sizing-fixed resize-y rounded-xl px-3.5 py-2.5 font-mono text-xs leading-5 md:text-xs"
                        />
                        {fieldError && (
                          <p id={errorId} role="alert" className="text-xs text-destructive">
                            {fieldError}
                          </p>
                        )}
                      </div>
                    );
                  }}
                </form.Field>
              )}
            </div>
          </div>

          {isCurrent && create.error && (
            <p role="alert" className="text-xs text-destructive">
              {create.error.message}
            </p>
          )}

          {activeShareUrl ? (
            <div className="flex min-w-0 items-center gap-1.5 overflow-hidden rounded-xl border border-border bg-card p-1.5 pl-3">
              <span className="min-w-0 flex-1 truncate font-mono text-xs text-foreground">{activeShareUrl}</span>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={() => handleCopy(activeShareUrl)}
                className="h-8 shrink-0 gap-1.5 rounded-lg px-2.5 text-xs"
              >
                {copied ? (
                  <Check aria-hidden="true" className="size-3.5 text-success" />
                ) : (
                  <Copy aria-hidden="true" className="size-3.5" />
                )}
                {copied ? 'Copied' : 'Copy'}
              </Button>
              <a
                href={activeShareUrl}
                onClick={() => setShareDialogOpen(false)}
                className={cn(buttonVariants({ size: 'sm' }), 'h-8 shrink-0 gap-1 rounded-lg px-3 text-xs')}
              >
                Open
                <ArrowUpRight aria-hidden="true" className="size-3.5" />
              </a>
            </div>
          ) : (
            <form.Subscribe selector={(state) => [state.canSubmit, state.isSubmitting] as const}>
              {([canSubmit, isSubmitting]) => (
                <div className="flex items-center justify-end gap-2 pt-1">
                  <Button
                    type="submit"
                    disabled={!canSubmit || isSubmitting}
                    className="h-9 gap-2 rounded-full px-4 text-sm font-medium"
                  >
                    <Link2 aria-hidden="true" className="size-4" />
                    {isSubmitting ? 'Creating link…' : 'Create & copy link'}
                  </Button>
                </div>
              )}
            </form.Subscribe>
          )}
        </form>
      </DialogContent>
    </Dialog>
  );
}
