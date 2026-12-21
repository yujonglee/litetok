import { Button } from '@stopdividingbyfour/ui/components/button';
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@stopdividingbyfour/ui/components/dialog';
import { RadioGroup, RadioGroupItem } from '@stopdividingbyfour/ui/components/radio-group';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@stopdividingbyfour/ui/components/tooltip';
import { focusRing } from '@stopdividingbyfour/ui/lib/styles';
import { cn } from '@stopdividingbyfour/ui/lib/utils';
import { useForm } from '@tanstack/react-form';
import { ArrowUpRight, Check, Copy, Link2, Pencil, Share2, X } from 'lucide-react';
import { useEffect, useId, useRef, useState, useSyncExternalStore } from 'react';
import { tokenizers } from 'stopdividingbyfour/wasm';
import { z } from 'zod';
import {
  createShareLink,
  fetchShareOgBlob,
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

const shareFormSchema = z.object({
  text: z
    .string()
    .refine((value) => value.trim().length > 0, 'Enter text to share.')
    .refine((value) => ENCODER.encode(value).byteLength <= MAX_TEXT_BYTES, 'Keep shared text under 32 KiB.'),
  tokenizer: z.string().refine((value) => TOKENIZER_LIST.includes(value), 'Select a supported tokenizer.'),
});

function draftKey(text: string, tokenizer: string): string {
  return `${tokenizer}\0${text}`;
}

export function Share({ worker, className }: { worker: string; className?: string }) {
  const draft = useSyncExternalStore(subscribeEstimatorDraft, getEstimatorDraft, getServerEstimatorDraft);
  const open = draft.shareDialogOpen;

  const [copied, setCopied] = useState(false);
  const [editingText, setEditingText] = useState(false);
  const [shareLink, setShareLink] = useState<{ key: string; url: string }>();
  const [submitError, setSubmitError] = useState<string>();
  const [ogPreview, setOgPreview] = useState<{ key: string; url: string }>();
  const [ogLoading, setOgLoading] = useState(false);
  const [ogError, setOgError] = useState<string>();
  const ogUrlRef = useRef<string | undefined>(undefined);
  const textId = useId();
  const errorId = useId();
  const tokenizerLabelId = useId();

  const form = useForm({
    defaultValues: {
      text: draft.text,
      tokenizer: draft.tokenizer,
    },
    validators: {
      onChange: shareFormSchema,
      onSubmit: shareFormSchema,
    },
    listeners: {
      onChange: ({ formApi }) => {
        setSubmitError(undefined);
        const { text, tokenizer } = formApi.state.values;
        if (text !== getEstimatorDraft().text) setEstimatorText(text, true);
        if (tokenizer !== getEstimatorDraft().tokenizer) setEstimatorTokenizer(tokenizer);
      },
    },
    onSubmit: async ({ value, formApi }) => {
      setSubmitError(undefined);
      try {
        const url = await createShareLink(worker, value.text, value.tokenizer);
        if (formApi.state.values.text !== value.text || formApi.state.values.tokenizer !== value.tokenizer) {
          return;
        }
        setShareLink({ key: draftKey(value.text, value.tokenizer), url });
        navigator.clipboard?.writeText(url).then(
          () => setCopied(true),
          () => {},
        );
      } catch (cause) {
        if (formApi.state.values.text !== value.text || formApi.state.values.tokenizer !== value.tokenizer) {
          return;
        }
        setSubmitError(cause instanceof Error ? cause.message : 'Could not create share link.');
      }
    },
  });

  // Keep form in sync whenever the draft changes from the inline playground.
  useEffect(() => {
    if (form.state.values.text !== draft.text) {
      form.setFieldValue('text', draft.text);
    }
    if (form.state.values.tokenizer !== draft.tokenizer) {
      form.setFieldValue('tokenizer', draft.tokenizer);
    }
  }, [draft.text, draft.tokenizer, form]);

  // Revoke object URL on unmount.
  useEffect(() => {
    return () => {
      if (ogUrlRef.current) URL.revokeObjectURL(ogUrlRef.current);
    };
  }, []);

  // Fetch the OG social card image on demand only while the Share dialog is open.
  const currentKey = draftKey(draft.text, draft.tokenizer);
  const textValidationError = validateShareText(draft.text);

  useEffect(() => {
    if (!open) return;
    if (textValidationError) {
      setOgLoading(false);
      setOgError(undefined);
      return;
    }
    if (ogPreview?.key === currentKey) {
      setOgLoading(false);
      setOgError(undefined);
      return;
    }

    const controller = new AbortController();
    setOgLoading(true);
    setOgError(undefined);

    const delayMs = editingText ? 250 : 0;
    const timer = window.setTimeout(() => {
      fetchShareOgBlob(worker, draft.text, draft.tokenizer, controller.signal)
        .then((blob) => {
          if (controller.signal.aborted) return;
          const nextUrl = URL.createObjectURL(blob);
          const prevUrl = ogUrlRef.current;
          ogUrlRef.current = nextUrl;
          setOgPreview({ key: currentKey, url: nextUrl });
          setOgLoading(false);
          if (prevUrl) URL.revokeObjectURL(prevUrl);
        })
        .catch((cause) => {
          if (controller.signal.aborted) return;
          setOgLoading(false);
          setOgError(cause instanceof Error ? cause.message : 'Could not render preview image.');
        });
    }, delayMs);

    return () => {
      window.clearTimeout(timer);
      controller.abort();
    };
  }, [open, currentKey, draft.text, draft.tokenizer, editingText, ogPreview?.key, textValidationError, worker]);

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

  const activeShareUrl = shareLink?.key === currentKey ? shareLink.url : undefined;
  const activeOgUrl = !textValidationError ? ogPreview?.url : undefined;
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
        className="max-h-[calc(100dvh-2rem)] gap-4 overflow-x-hidden overflow-y-auto rounded-2xl border border-border-strong bg-card p-5 shadow-xl ring-0 sm:max-w-[520px] sm:p-6"
      >
        <div className="flex items-start justify-between gap-3">
          <DialogHeader className="gap-1">
            <DialogTitle className="font-heading text-lg leading-snug font-medium text-foreground">
              Share token estimate
            </DialogTitle>
            <DialogDescription className="text-xs leading-relaxed text-muted-foreground">
              Creates a public link with your text and estimates across tokenizers.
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
              <span id={tokenizerLabelId} className="text-xs font-medium text-muted-foreground">
                Tokenizer
              </span>
              <form.Field name="tokenizer">
                {(field) => (
                  <RadioGroup
                    aria-labelledby={tokenizerLabelId}
                    value={field.state.value}
                    onValueChange={(value) => {
                      if (typeof value === 'string') field.handleChange(value);
                    }}
                    onBlur={field.handleBlur}
                    className="inline-flex w-auto flex-wrap items-center gap-1 rounded-full bg-toolbar p-1"
                  >
                    {TOKENIZER_LIST.map((name) => (
                      <RadioGroupItem
                        key={name}
                        value={name}
                        className="aspect-auto size-auto cursor-pointer rounded-full border-transparent bg-transparent px-2.5 py-1 font-mono text-xs text-muted-foreground after:hidden hover:text-foreground data-checked:border-transparent data-checked:bg-card data-checked:font-medium data-checked:text-foreground data-checked:shadow-xs dark:bg-transparent dark:data-checked:bg-card"
                      >
                        {name}
                      </RadioGroupItem>
                    ))}
                  </RadioGroup>
                )}
              </form.Field>
            </div>

            <div
              data-slot="notebook-share-og-preview"
              className="relative aspect-[1200/630] w-full overflow-hidden rounded-xl border border-border-strong bg-surface"
            >
              {activeOgUrl ? (
                <img
                  src={activeOgUrl}
                  alt={`Open Graph preview for ${draft.tokenizer} token estimate`}
                  className={cn(
                    'block size-full object-cover transition-opacity duration-150',
                    ogLoading && 'opacity-60',
                  )}
                />
              ) : (
                <div className="flex size-full items-center justify-center px-4 text-center text-xs text-muted-foreground">
                  {ogError ?? (ogLoading ? 'Rendering preview card…' : 'Enter text to preview the share card.')}
                </div>
              )}
              {ogLoading && activeOgUrl && (
                <span className="pointer-events-none absolute right-2.5 bottom-2.5 rounded-full bg-card/90 px-2.5 py-0.5 text-[11px] font-medium text-muted-foreground shadow-xs">
                  Updating…
                </span>
              )}
            </div>

            <div className="flex flex-col gap-2">
              <div className="flex items-center justify-between gap-2 rounded-xl border border-border bg-surface/60 px-3 py-2">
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
                  className="shrink-0 text-muted-foreground hover:bg-card hover:text-foreground"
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
                        <textarea
                          id={textId}
                          name={field.name}
                          rows={4}
                          value={field.state.value}
                          onBlur={field.handleBlur}
                          onChange={(event) => field.handleChange(event.target.value)}
                          aria-invalid={Boolean(fieldError)}
                          aria-describedby={fieldError ? errorId : undefined}
                          placeholder="Paste text or code to estimate and share…"
                          className={cn(
                            'w-full resize-y rounded-xl border border-border-strong bg-surface px-3.5 py-2.5 font-mono text-xs leading-5 text-foreground placeholder:text-muted-foreground/70 focus:border-primary aria-invalid:border-destructive',
                            focusRing,
                          )}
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

          {submitError && (
            <p role="alert" className="text-xs text-destructive">
              {submitError}
            </p>
          )}

          {activeShareUrl ? (
            <div className="flex min-w-0 items-center gap-1.5 overflow-hidden rounded-xl border border-border-strong bg-surface p-1.5 pl-3">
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
              <Button
                render={<a href={activeShareUrl} onClick={() => setShareDialogOpen(false)} />}
                nativeButton={false}
                size="sm"
                className="h-8 shrink-0 gap-1 rounded-lg px-3 text-xs"
              >
                Open
                <ArrowUpRight aria-hidden="true" className="size-3.5" />
              </Button>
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
