import { Button } from '@stopdividingbyfour/ui/components/button';
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
} from '@stopdividingbyfour/ui/components/dialog';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@stopdividingbyfour/ui/components/tooltip';
import { cn } from '@stopdividingbyfour/ui/lib/utils';
import { useForm } from '@tanstack/react-form';
import { ArrowUpRight, Check, Copy, Link2, Share2, X } from 'lucide-react';
import { useEffect, useId, useState } from 'react';
import { Tokenizer, tokenizers } from 'stopdividingbyfour/wasm';
import { z } from 'zod';
import { DEFAULT_TOKENIZER, MAX_TEXT_BYTES } from '../../lib/shares';

const SAMPLE_TEXT = `function estimateBudget(prompt: string, maxTokens = 4096) {
  return prompt.length / 4 <= maxTokens; // drifts on code & non-ASCII
}`;

const TOKENIZER_LIST = tokenizers();

const shareFormSchema = z.object({
  text: z
    .string()
    .refine((value) => value.trim().length > 0, 'Enter text to share.')
    .refine((value) => new TextEncoder().encode(value).byteLength <= MAX_TEXT_BYTES, 'Keep shared text under 32 KiB.'),
  tokenizer: z.string().refine((value) => TOKENIZER_LIST.includes(value), 'Select a supported tokenizer.'),
});

function computePreview(text: string, tokenizer: string) {
  const bytes = new TextEncoder().encode(text).byteLength;
  const chars = Array.from(text).length;
  const naive = Math.ceil(chars / 4);
  const tokens = text.trim().length > 0 ? new Tokenizer(tokenizer).countEstimate(text) : 0;
  return { bytes, chars, naive, tokens };
}

async function createShare(worker: string, text: string, tokenizer: string): Promise<string> {
  const base = new URL(worker, window.location.href);
  const response = await fetch(new URL('api/shares', base), {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ text, tokenizer, locale: navigator.language }),
  });
  if (response.status === 413) throw new Error('Keep shared text under 32 KiB.');
  if (response.status === 429) throw new Error('Too many shares. Try again in a minute.');
  if (!response.ok) throw new Error('Could not create share link. Try again.');
  const { id } = await response.json<{ id: string }>();
  return new URL('s/' + id, base).href;
}

export function Share({ worker, className }: { worker: string; className?: string }) {
  const [open, setOpen] = useState(false);
  const [copied, setCopied] = useState(false);
  const [shareLink, setShareLink] = useState<string>();
  const [submitError, setSubmitError] = useState<string>();
  const textId = useId();

  const form = useForm({
    defaultValues: {
      text: SAMPLE_TEXT,
      tokenizer: DEFAULT_TOKENIZER,
    },
    validators: {
      onChange: shareFormSchema,
      onSubmit: shareFormSchema,
    },
    listeners: {
      onChange: () => {
        setShareLink(undefined);
        setSubmitError(undefined);
      },
    },
    onSubmit: async ({ value, formApi }) => {
      setSubmitError(undefined);
      try {
        const url = await createShare(worker, value.text, value.tokenizer);
        if (formApi.state.values.text !== value.text || formApi.state.values.tokenizer !== value.tokenizer) {
          return;
        }
        setShareLink(url);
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

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        if (!next) setCopied(false);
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
        className="max-h-[calc(100dvh-2rem)] gap-4 overflow-x-hidden overflow-y-auto rounded-2xl border border-border-strong bg-card p-5 shadow-xl ring-0 sm:max-w-[500px] sm:p-6"
      >
        <div className="flex items-start justify-between gap-3">
          <div className="flex flex-col gap-1">
            <DialogTitle className="font-heading text-lg leading-snug font-medium text-foreground">
              Share token estimate
            </DialogTitle>
            <DialogDescription className="text-xs leading-relaxed text-muted-foreground">
              Creates a public link with this text and its estimates across tokenizers.
            </DialogDescription>
          </div>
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
          <div className="flex flex-col gap-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <label htmlFor={textId} className="text-xs font-medium text-muted-foreground">
                Tokenizer
              </label>
              <form.Field name="tokenizer">
                {(field) => (
                  <div
                    role="radiogroup"
                    aria-label="Primary tokenizer"
                    className="inline-flex flex-wrap items-center gap-1 rounded-full bg-toolbar p-1"
                  >
                    {TOKENIZER_LIST.map((name) => {
                      const selected = name === field.state.value;
                      return (
                        <button
                          key={name}
                          type="button"
                          role="radio"
                          aria-checked={selected}
                          onClick={() => field.handleChange(name)}
                          onBlur={field.handleBlur}
                          className={cn(
                            'cursor-pointer rounded-full px-2.5 py-1 font-mono text-xs transition-colors focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-primary',
                            selected
                              ? 'bg-card font-medium text-foreground shadow-xs'
                              : 'text-muted-foreground hover:text-foreground',
                          )}
                        >
                          {name}
                        </button>
                      );
                    })}
                  </div>
                )}
              </form.Field>
            </div>

            <form.Field name="text">
              {(field) => {
                const fieldError =
                  field.state.meta.isTouched && !field.state.meta.isValid
                    ? field.state.meta.errors
                        .map((error) => (typeof error === 'string' ? error : error?.message))
                        .filter(Boolean)
                        .join(' ')
                    : undefined;
                return (
                  <>
                    <textarea
                      id={textId}
                      name={field.name}
                      rows={5}
                      value={field.state.value}
                      onBlur={field.handleBlur}
                      onChange={(event) => field.handleChange(event.target.value)}
                      aria-invalid={Boolean(fieldError)}
                      placeholder="Paste text or code to estimate and share…"
                      className="w-full resize-y rounded-xl border border-border-strong bg-surface px-3.5 py-2.5 font-mono text-xs leading-5 text-foreground placeholder:text-muted-foreground/70 focus:border-primary focus:outline-none aria-invalid:border-destructive"
                    />
                    {fieldError && (
                      <p role="alert" className="text-xs text-destructive">
                        {fieldError}
                      </p>
                    )}
                  </>
                );
              }}
            </form.Field>

            <form.Subscribe selector={(state) => [state.values.text, state.values.tokenizer] as const}>
              {([text, tokenizer]) => {
                const preview = computePreview(text, tokenizer);
                return (
                  <div className="flex flex-wrap items-center justify-between gap-2 px-0.5 text-xs text-muted-foreground">
                    <div className="flex items-center gap-2 tabular-nums">
                      <span className="font-medium text-primary">
                        ~{preview.tokens.toLocaleString('en-US')} {preview.tokens === 1 ? 'token' : 'tokens'}
                      </span>
                      <span aria-hidden="true">·</span>
                      <span>len/4: {preview.naive.toLocaleString('en-US')}</span>
                      <span aria-hidden="true">·</span>
                      <span>{preview.chars.toLocaleString('en-US')} chars</span>
                    </div>
                    <span
                      className={cn(
                        'font-mono text-[11px] tabular-nums',
                        preview.bytes > MAX_TEXT_BYTES && 'font-medium text-destructive',
                      )}
                    >
                      {preview.bytes.toLocaleString('en-US')} B / 32 KiB
                    </span>
                  </div>
                );
              }}
            </form.Subscribe>
          </div>

          {submitError && (
            <p role="alert" className="text-xs text-destructive">
              {submitError}
            </p>
          )}

          {shareLink ? (
            <div className="flex min-w-0 items-center gap-1.5 overflow-hidden rounded-xl border border-border-strong bg-surface p-1.5 pl-3">
              <span className="min-w-0 flex-1 truncate font-mono text-xs text-foreground">{shareLink}</span>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={() => handleCopy(shareLink)}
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
                href={shareLink}
                onClick={() => setOpen(false)}
                className="inline-flex h-8 shrink-0 items-center gap-1 rounded-lg bg-primary px-3 text-xs font-medium text-primary-foreground transition-colors hover:bg-primary/90"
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
