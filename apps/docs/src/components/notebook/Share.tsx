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
import {
  Drawer,
  DrawerClose,
  DrawerContent,
  DrawerDescription,
  DrawerHeader,
  DrawerTitle,
  DrawerTrigger,
} from '@stopdividingbyfour/ui/components/drawer';
import { Input } from '@stopdividingbyfour/ui/components/input';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@stopdividingbyfour/ui/components/tooltip';
import { cn } from '@stopdividingbyfour/ui/lib/utils';
import { QueryClient, QueryClientProvider, useMutation, useQuery } from '@tanstack/react-query';
import { Check, Link2, LoaderCircle, Pencil, Share2, X } from 'lucide-react';
import { useEffect, useMemo, useRef, useState, useSyncExternalStore, type ComponentProps } from 'react';
import { useMediaQuery } from 'usehooks-ts';
import {
  ESTIMATOR_TEXT_ID,
  getEstimatorDraft,
  getServerEstimatorDraft,
  setShareDialogOpen,
  subscribeEstimatorDraft,
  validateShareText,
} from '../../lib/estimator-draft';
import { countNotice, type CountNotice } from '../../lib/count-notice';
import { hostedProvider } from '../../lib/model-estimates';
import { shareQueries } from '../../lib/share-queries';

const queryClient = new QueryClient();

const dialogModal = {
  Root: Dialog,
  Trigger: DialogTrigger,
  Content: (props: ComponentProps<typeof DialogContent>) => (
    <DialogContent showCloseButton={false} className="p-0 sm:max-w-[600px]" {...props} />
  ),
  Header: DialogHeader,
  Title: DialogTitle,
  Description: DialogDescription,
  Close: DialogClose,
};

const drawerModal = {
  Root: (props: ComponentProps<typeof Drawer>) => <Drawer showSwipeHandle {...props} />,
  Trigger: DrawerTrigger,
  Content: (props: ComponentProps<typeof DrawerContent>) => (
    <DrawerContent className="transition-[transform,opacity]" {...props} />
  ),
  Header: DrawerHeader,
  Title: DrawerTitle,
  Description: DrawerDescription,
  Close: DrawerClose,
};

/** Safari only allows clipboard writes that start during the tap, so the pending link is handed over right away. */
async function copyLink(link: Promise<string>): Promise<void> {
  if (typeof ClipboardItem === 'undefined') {
    await navigator.clipboard.writeText(await link);
    return;
  }
  const blob = link.then((url) => new Blob([url], { type: 'text/plain' }));
  blob.catch(() => {});
  await navigator.clipboard.write([new ClipboardItem({ 'text/plain': blob })]);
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
      className="flex size-full animate-pulse flex-col justify-between p-[6%] pb-[10%] motion-reduce:animate-none"
    >
      <div className="flex justify-between">
        <div className="h-4 w-2/5 rounded bg-muted" />
        <div className="h-4 w-1/5 rounded bg-muted" />
      </div>
      <div className="flex flex-col gap-2.5">
        <div className="h-3 w-full rounded bg-muted sm:h-5" />
        <div className="h-3 w-3/4 rounded bg-muted sm:h-5" />
      </div>
      <div className="flex flex-col gap-2.5">
        <div className="h-4 w-3/5 rounded bg-muted sm:h-6" />
        <div className="h-4 w-1/4 rounded bg-muted sm:h-6" />
      </div>
    </div>
  );
}

function CountStatus({ notice, onRetry }: { notice: CountNotice; onRetry: () => void }) {
  return (
    <div data-slot="share-count-status" className="flex min-h-7 items-center gap-2 text-sm text-muted-foreground">
      <span role="status">{notice.text}</span>
      {notice.retry && (
        <Button type="button" variant="ghost" size="xs" onClick={onRetry} className="rounded-full text-foreground">
          Retry
        </Button>
      )}
    </div>
  );
}

function ShareDialog({ worker, className }: { worker: string; className?: string }) {
  const draft = useSyncExternalStore(subscribeEstimatorDraft, getEstimatorDraft, getServerEstimatorDraft);
  const { text, model, shareDialogOpen: open } = draft;

  const compact = useMediaQuery('(max-width: 639px)', { initializeWithValue: false });
  const Modal = compact ? drawerModal : dialogModal;

  const [copyState, setCopyState] = useState<'idle' | 'copied' | 'failed'>('idle');
  const returnToEditor = useRef(false);

  const queries = useMemo(() => shareQueries(worker), [worker]);
  const validationError = validateShareText(text);
  const previewing = open && !validationError;
  const grok = hostedProvider(model) === 'grok';
  const [countRequested, setCountRequested] = useState<typeof draft>();
  const create = useMutation(queries.create());
  const isCurrent = create.variables?.text === text && create.variables.model === model;
  const saved = isCurrent ? create.data : undefined;
  const shareUrl = saved?.url;
  // Opening a preview alone must not forward a private draft to xAI.
  const canCount = !grok || countRequested === draft || Boolean(shareUrl);
  const exact = useQuery({ ...queries.exactCount(draft, grok ? saved : undefined), enabled: previewing && canCount });
  const exactTokens = exact.data?.status === 'counted' ? exact.data.tokens : null;
  const card = useQuery({ ...queries.card(draft, exactTokens), enabled: previewing });

  useEffect(() => {
    if (copyState !== 'copied') return;
    const timer = window.setTimeout(() => setCopyState('idle'), 1800);
    return () => window.clearTimeout(timer);
  }, [copyState]);

  const creating = isCurrent && create.isPending;
  const savedCard = useQuery(queries.savedCard(shareUrl, exactTokens));
  const cardUrl = savedCard.data ?? card.data?.url;
  const cardLoading = previewing && !cardUrl && (card.isFetching || savedCard.isFetching);
  const notice = previewing && (canCount || exactTokens !== null) ? countNotice(exact, model) : null;
  // The estimate-only image stays visible while the exact comparison renders.
  const updatingCard = (savedCard.data ? savedCard : card).isPlaceholderData;
  const progress = notice?.busy ? notice.text : updatingCard && 'Updating preview…';

  const handleCopy = async () => {
    setCopyState('idle');
    try {
      await copyLink(
        shareUrl ? Promise.resolve(shareUrl) : create.mutateAsync({ text, model }).then((share) => share.url),
      );
      setCopyState('copied');
    } catch {
      setCopyState('failed');
    }
  };

  const handleEdit = () => {
    returnToEditor.current = true;
    setShareDialogOpen(false);
  };

  const resolveFinalFocus = () => {
    if (!returnToEditor.current) return true;
    returnToEditor.current = false;
    const editor = document.getElementById(ESTIMATOR_TEXT_ID);
    editor?.scrollIntoView({ block: 'center' });
    return editor ?? true;
  };

  return (
    <Modal.Root
      open={open}
      onOpenChange={(next) => {
        setShareDialogOpen(next);
        if (next) setCopyState('idle');
      }}
    >
      <TooltipProvider delay={200}>
        <Tooltip>
          <Modal.Trigger
            render={
              <TooltipTrigger
                render={
                  <Button
                    type="button"
                    data-slot="notebook-share-button"
                    aria-label="Share token estimate"
                    className={cn(
                      'h-7 w-full gap-1.5 rounded-full px-0 text-xs sm:h-10 sm:gap-2 sm:text-sm',
                      className,
                    )}
                  />
                }
              />
            }
          >
            <Share2 aria-hidden="true" className="size-3.5 sm:size-4" />
            <span className="max-[480px]:sr-only">Share</span>
          </Modal.Trigger>
          <TooltipContent side="bottom" sideOffset={6}>
            Share token estimate
          </TooltipContent>
        </Tooltip>
      </TooltipProvider>

      <Modal.Content data-slot="notebook-share-modal" finalFocus={resolveFinalFocus}>
        <div className="flex min-h-0 flex-col gap-5 overflow-y-auto p-5 max-sm:pb-[max(1.25rem,env(safe-area-inset-bottom))] sm:p-6">
          <div className="flex items-start justify-between gap-3">
            <Modal.Header className="min-w-0 gap-1 p-0 text-left!">
              <Modal.Title className="text-xl leading-snug font-semibold tracking-tight">
                Share token estimate
              </Modal.Title>
              <Modal.Description className="text-pretty">
                Anyone with the link can see your text.
                {grok && ' Counting or copying the link sends your text to xAI for tokenization.'}
              </Modal.Description>
            </Modal.Header>
            <Modal.Close
              render={
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  aria-label="Close"
                  className="-mt-1.5 -mr-1.5 size-10 rounded-full text-muted-foreground hover:text-foreground sm:size-9"
                />
              }
            >
              <X aria-hidden="true" className="size-4" />
            </Modal.Close>
          </div>

          <div
            data-slot="notebook-share-og-preview"
            className="relative aspect-[1200/630] w-full overflow-hidden rounded-xl border border-border bg-card shadow-sm"
          >
            {cardUrl ? (
              <img
                src={cardUrl}
                alt={`Link preview card for the ${model} token estimate`}
                className="block size-full object-cover"
              />
            ) : cardLoading ? (
              <CardSkeleton />
            ) : (
              <div className="flex size-full items-center justify-center px-4 text-center text-sm text-muted-foreground">
                {validationError ?? card.error?.message}
              </div>
            )}
            <div
              role="status"
              className={
                progress
                  ? 'absolute bottom-[2%] left-[6%] flex items-center gap-1.5 rounded-full bg-card px-2 py-0.5 text-xs text-foreground sm:bottom-[5%] sm:py-1'
                  : 'sr-only'
              }
            >
              {progress && (
                <LoaderCircle aria-hidden="true" className="size-3.5 animate-spin motion-reduce:animate-none" />
              )}
              {progress || (exactTokens !== null && notice?.text)}
            </div>
          </div>

          {notice && !notice.busy && exactTokens === null && (
            <CountStatus notice={notice} onRetry={() => void exact.refetch()} />
          )}
          {previewing && !canCount && exactTokens === null && (
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={creating}
              onClick={() => setCountRequested(draft)}
            >
              Count with xAI
            </Button>
          )}

          {savedCard.error && (
            <p className="text-xs text-muted-foreground">{savedCard.error.message} Your link still works.</p>
          )}

          {!savedCard.data && card.data?.missingGlyphs && (
            <p className="text-xs text-muted-foreground">Some characters may show as boxes until you copy the link.</p>
          )}

          {isCurrent && create.error && (
            <p role="alert" className="text-sm text-destructive">
              {create.error.message}
            </p>
          )}

          {copyState === 'failed' && shareUrl && (
            <div className="flex flex-col gap-1.5">
              <p role="alert" className="text-sm text-muted-foreground">
                Your browser blocked copying. Copy the link here:
              </p>
              <Input
                readOnly
                aria-label="Share link"
                value={shareUrl}
                onFocus={(event) => event.currentTarget.select()}
                className="font-mono"
              />
            </div>
          )}

          <div className="grid grid-cols-2 gap-2.5 sm:flex sm:justify-end">
            <Button
              type="button"
              variant="outline"
              onClick={handleEdit}
              className="h-11 gap-2 rounded-full px-5 sm:h-10"
            >
              <Pencil aria-hidden="true" />
              Edit
            </Button>
            <Button
              type="button"
              disabled={Boolean(validationError) || creating}
              onClick={() => void handleCopy()}
              className="h-11 gap-2 rounded-full px-5 sm:h-10 sm:min-w-36"
            >
              {creating ? (
                <LoaderCircle aria-hidden="true" className="animate-spin motion-reduce:animate-none" />
              ) : copyState === 'copied' ? (
                <Check aria-hidden="true" />
              ) : (
                <Link2 aria-hidden="true" />
              )}
              <span aria-live="polite">{creating ? 'Copying…' : copyState === 'copied' ? 'Copied' : 'Copy link'}</span>
            </Button>
          </div>
        </div>
      </Modal.Content>
    </Modal.Root>
  );
}
