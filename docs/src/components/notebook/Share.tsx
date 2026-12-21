import { Button } from '@stopdividingbyfour/ui/components/button';
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from '@stopdividingbyfour/ui/components/dialog';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@stopdividingbyfour/ui/components/tooltip';
import { cn } from '@stopdividingbyfour/ui/lib/utils';
import { ArrowUpRight, Check, Copy, Link2, Share2, X } from 'lucide-react';
import { useActionState, useEffect, useId, useMemo, useState } from 'react';
import { Tokenizer, tokenizers } from 'stopdividingbyfour/wasm';
import { DEFAULT_TOKENIZER, MAX_TEXT_BYTES } from '../../lib/shares';

const SAMPLE_TEXT = `function estimateBudget(prompt: string, maxTokens = 4096) {
  return prompt.length / 4 <= maxTokens; // drifts on code & non-ASCII
}`;

const TOKENIZER_LIST = tokenizers();

type ShareActionState =
  | { status: 'idle' }
  | { status: 'success'; key: string; url: string }
  | { status: 'error'; key: string; message: string };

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
  const [text, setText] = useState(SAMPLE_TEXT);
  const [tokenizer, setTokenizer] = useState(DEFAULT_TOKENIZER);
  const [copied, setCopied] = useState(false);
  const textId = useId();
  const inputKey = `${tokenizer}:${text}`;

  const [actionState, submitShare, isPending] = useActionState<ShareActionState, FormData>(
    async (_prev, formData) => {
      const nextText = String(formData.get('text') ?? '');
      const nextTokenizer = String(formData.get('tokenizer') ?? DEFAULT_TOKENIZER);
      const key = `${nextTokenizer}:${nextText}`;
      try {
        const url = await createShare(worker, nextText, nextTokenizer);
        navigator.clipboard?.writeText(url).then(
          () => setCopied(true),
          () => {},
        );
        return { status: 'success', key, url };
      } catch (cause) {
        return {
          status: 'error',
          key,
          message: cause instanceof Error ? cause.message : 'Could not create share link.',
        };
      }
    },
    { status: 'idle' },
  );

  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), 1800);
    return () => window.clearTimeout(timer);
  }, [copied]);

  const preview = useMemo(() => {
    const bytes = new TextEncoder().encode(text).byteLength;
    const chars = Array.from(text).length;
    const naive = Math.ceil(chars / 4);
    const tokens = text.trim().length > 0 ? new Tokenizer(tokenizer).countEstimate(text) : 0;
    return { bytes, chars, naive, tokens };
  }, [text, tokenizer]);

  const valid = text.trim().length > 0 && preview.bytes <= MAX_TEXT_BYTES;
  const activeLink = actionState.status === 'success' && actionState.key === inputKey ? actionState.url : undefined;
  const activeError = actionState.status === 'error' && actionState.key === inputKey ? actionState.message : undefined;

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
          <TooltipTrigger
            render={
              <Button
                type="button"
                data-slot="notebook-share-button"
                aria-label="Share token estimate"
                aria-haspopup="dialog"
                aria-expanded={open}
                onClick={() => setOpen(true)}
                className={cn(
                  'h-7 shrink-0 gap-1.5 whitespace-nowrap rounded-full px-3 text-xs font-medium max-[480px]:size-7 max-[480px]:px-0 sm:h-10 sm:gap-2 sm:px-4 sm:text-sm',
                  className,
                )}
              />
            }
          >
            <Share2 aria-hidden="true" className="size-3.5 sm:size-4" />
            <span className="max-[480px]:sr-only">Share</span>
          </TooltipTrigger>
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

        <form action={submitShare} className="flex min-w-0 flex-col gap-4">
          <input type="hidden" name="tokenizer" value={tokenizer} />
          <div className="flex flex-col gap-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <label htmlFor={textId} className="text-xs font-medium text-muted-foreground">
                Tokenizer
              </label>
              <div
                role="radiogroup"
                aria-label="Primary tokenizer"
                className="inline-flex flex-wrap items-center gap-1 rounded-full bg-toolbar p-1"
              >
                {TOKENIZER_LIST.map((name) => {
                  const selected = name === tokenizer;
                  return (
                    <button
                      key={name}
                      type="button"
                      role="radio"
                      aria-checked={selected}
                      onClick={() => setTokenizer(name)}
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
            </div>

            <textarea
              id={textId}
              name="text"
              rows={5}
              value={text}
              onChange={(event) => setText(event.target.value)}
              placeholder="Paste text or code to estimate and share…"
              className="w-full resize-y rounded-xl border border-border-strong bg-surface px-3.5 py-2.5 font-mono text-xs leading-5 text-foreground placeholder:text-muted-foreground/70 focus:border-primary focus:outline-none"
            />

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
          </div>

          {activeError && (
            <p role="alert" className="text-xs text-destructive">
              {activeError}
            </p>
          )}

          {activeLink ? (
            <div className="flex min-w-0 items-center gap-1.5 overflow-hidden rounded-xl border border-border-strong bg-surface p-1.5 pl-3">
              <span className="min-w-0 flex-1 truncate font-mono text-xs text-foreground">{activeLink}</span>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={() => handleCopy(activeLink)}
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
                href={activeLink}
                onClick={() => setOpen(false)}
                className="inline-flex h-8 shrink-0 items-center gap-1 rounded-lg bg-primary px-3 text-xs font-medium text-primary-foreground transition-colors hover:bg-primary/90"
              >
                Open
                <ArrowUpRight aria-hidden="true" className="size-3.5" />
              </a>
            </div>
          ) : (
            <div className="flex items-center justify-end gap-2 pt-1">
              <Button
                type="submit"
                disabled={!valid || isPending}
                className="h-9 gap-2 rounded-full px-4 text-sm font-medium"
              >
                <Link2 aria-hidden="true" className="size-4" />
                {isPending ? 'Creating link…' : 'Create & copy link'}
              </Button>
            </div>
          )}
        </form>
      </DialogContent>
    </Dialog>
  );
}
