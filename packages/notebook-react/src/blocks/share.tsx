import { Button } from '@stopdividingbyfour/ui/components/button';
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
} from '@stopdividingbyfour/ui/components/dialog';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from '@stopdividingbyfour/ui/components/dropdown-menu';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@stopdividingbyfour/ui/components/tooltip';
import { focusRing } from '@stopdividingbyfour/ui/lib/styles';
import { cn, cva } from '@stopdividingbyfour/ui/lib/utils';
import { useForm } from '@tanstack/react-form';
import { Check, ChevronDown, CircleHelp, Globe, Link2, Lock, Settings } from 'lucide-react';
import { useEffect, useId, useState } from 'react';

export type ShareAccessLevel = 'restricted' | 'anyone';

export interface ShareOwner {
  name: string;
  subtitle?: string;
  initials?: string;
}

export interface NotebookShareProps {
  notebookName: string;
  owner?: ShareOwner;
  defaultAccess?: ShareAccessLevel;
  shareUrl?: string;
  createLink?: () => Promise<string>;
  className?: string;
}

const ACCESS_OPTIONS: Record<ShareAccessLevel, { label: string; description: string }> = {
  restricted: {
    label: 'Restricted',
    description: 'Only people with access can open with the link',
  },
  anyone: {
    label: 'Anyone with the link',
    description: 'Anyone on the internet with the link can view',
  },
};

const accessBadgeVariants = cva('grid size-9 shrink-0 place-items-center rounded-full transition-colors', {
  variants: {
    access: {
      restricted: 'bg-muted text-foreground',
      anyone: 'bg-success/15 text-success',
    },
  },
  defaultVariants: {
    access: 'restricted',
  },
});

const DEFAULT_OWNER: ShareOwner = {
  name: 'Notebook owner',
  initials: 'N',
};

function resolveInitials(owner: ShareOwner): string {
  if (owner.initials) return owner.initials;
  const first = owner.name.trim()[0];
  return first ? first.toUpperCase() : 'N';
}

export function NotebookShare({
  notebookName,
  owner = DEFAULT_OWNER,
  defaultAccess = 'restricted',
  shareUrl,
  createLink,
  className,
}: NotebookShareProps) {
  const [open, setOpen] = useState(false);
  const [copied, setCopied] = useState(false);
  const [link, setLink] = useState<string>();
  const [error, setError] = useState<string>();
  const inviteInputId = useId();

  const form = useForm({
    defaultValues: {
      access: defaultAccess,
      invitee: '',
    },
    listeners: {
      onChange: () => {
        setError(undefined);
      },
    },
    onSubmit: async ({ value }) => {
      const canPublish = !createLink || value.access === 'anyone';
      if (!canPublish) return;
      setError(undefined);
      try {
        const url = link ?? (createLink ? await createLink() : (shareUrl ?? window.location.href));
        setLink(url);
        try {
          await navigator.clipboard.writeText(url);
          setCopied(true);
        } catch {
          setError('Select the link below to copy it manually.');
        }
      } catch (cause) {
        setError(cause instanceof Error ? cause.message : 'Could not share the notebook. Try again.');
      }
    },
  });

  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), 1800);
    return () => window.clearTimeout(timer);
  }, [copied]);

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (form.state.isSubmitting) return;
        setOpen(next);
        if (!next) {
          setLink(undefined);
          setError(undefined);
          setCopied(false);
          if (createLink) form.reset();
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
                    aria-label="Share notebook"
                    className={cn(
                      'h-7 gap-1.5 rounded-full px-3 text-xs font-medium max-[480px]:size-7 max-[480px]:px-0 sm:h-10 sm:gap-2 sm:px-4 sm:text-sm',
                      className,
                    )}
                  />
                }
              />
            }
          >
            <form.Subscribe selector={(state) => state.values.access}>
              {(access) => {
                const AccessIcon = access === 'restricted' ? Lock : Globe;
                return <AccessIcon aria-hidden="true" className="size-3.5 sm:size-4" />;
              }}
            </form.Subscribe>
            <span className="max-[480px]:sr-only">Share</span>
          </DialogTrigger>
          <TooltipContent side="bottom" sideOffset={6}>
            Share notebook
          </TooltipContent>
        </Tooltip>
      </TooltipProvider>

      <DialogContent
        data-slot="notebook-share-modal"
        showCloseButton={false}
        className="max-h-[calc(100dvh-2rem)] gap-5 overflow-y-auto rounded-2xl border border-border-strong bg-card p-6 shadow-xl ring-0 sm:max-w-[512px]"
      >
        <div className="flex items-center justify-between gap-3">
          <DialogTitle className="truncate font-heading text-xl leading-snug font-medium text-foreground">
            Share &ldquo;{notebookName}&rdquo;
          </DialogTitle>
          <DialogDescription className="sr-only">
            {createLink
              ? 'Share a read-only snapshot of the current code cells.'
              : `Manage who can access ${notebookName} or copy a link to share this notebook.`}
          </DialogDescription>
          {!createLink && (
            <div className="flex shrink-0 items-center gap-1">
              <Button
                type="button"
                variant="ghost"
                size="icon"
                aria-label="Share help"
                className="rounded-full text-muted-foreground hover:text-foreground"
              >
                <CircleHelp aria-hidden="true" className="size-5" />
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                aria-label="Share settings"
                className="rounded-full text-muted-foreground hover:text-foreground"
              >
                <Settings aria-hidden="true" className="size-5" />
              </Button>
            </div>
          )}
        </div>

        <form
          onSubmit={(event) => {
            event.preventDefault();
            event.stopPropagation();
            void form.handleSubmit();
          }}
          className="flex flex-col gap-5"
        >
          {!createLink && (
            <>
              <form.Field name="invitee">
                {(field) => (
                  <div className="group/invite relative">
                    <label
                      htmlFor={inviteInputId}
                      className="pointer-events-none absolute -top-2 left-3 bg-card px-1 text-xs font-medium text-muted-foreground transition-colors group-focus-within/invite:text-primary"
                    >
                      Add people, groups, spaces, and calendar events
                    </label>
                    <input
                      id={inviteInputId}
                      name={field.name}
                      type="text"
                      value={field.state.value}
                      onBlur={field.handleBlur}
                      onChange={(event) => field.handleChange(event.target.value)}
                      className="h-12 w-full rounded-lg border border-border-strong bg-transparent px-3.5 text-sm text-foreground transition-colors focus:border-2 focus:border-primary focus:px-[13px] focus:outline-none"
                    />
                  </div>
                )}
              </form.Field>

              <section className="flex flex-col gap-3">
                <h3 className="text-sm font-medium text-foreground">People with access</h3>
                <div className="flex items-center gap-3">
                  <div
                    aria-hidden="true"
                    className="grid size-9 shrink-0 place-items-center rounded-full bg-primary text-sm font-medium text-primary-foreground"
                  >
                    {resolveInitials(owner)}
                  </div>
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-sm font-medium text-foreground">{owner.name} (you)</div>
                    {owner.subtitle && <div className="truncate text-xs text-muted-foreground">{owner.subtitle}</div>}
                  </div>
                  <span className="shrink-0 text-sm text-muted-foreground">Owner</span>
                </div>
              </section>
            </>
          )}

          <form.Field name="access">
            {(field) => {
              const access = field.state.value;
              const AccessIcon = access === 'restricted' ? Lock : Globe;
              const accessCopy = ACCESS_OPTIONS[access];
              const canPublish = !createLink || access === 'anyone';

              return (
                <section className="flex flex-col gap-3">
                  <h3 className="text-sm font-medium text-foreground">General access</h3>
                  <div className="flex items-center gap-3">
                    <div aria-hidden="true" className={accessBadgeVariants({ access })}>
                      <AccessIcon className="size-4" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <form.Subscribe selector={(state) => state.isSubmitting}>
                        {(isSubmitting) => (
                          <DropdownMenu>
                            <DropdownMenuTrigger
                              disabled={isSubmitting || Boolean(link && createLink)}
                              render={
                                <button
                                  type="button"
                                  className={cn(
                                    '-ml-1.5 inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-sm font-medium text-foreground transition-colors hover:bg-muted',
                                    focusRing,
                                  )}
                                />
                              }
                            >
                              <span>{accessCopy.label}</span>
                              <ChevronDown aria-hidden="true" className="size-3.5 text-muted-foreground" />
                            </DropdownMenuTrigger>
                            <DropdownMenuContent align="start" className="min-w-52">
                              <DropdownMenuRadioGroup
                                value={access}
                                onValueChange={(next) => {
                                  if (next === 'restricted' || next === 'anyone') field.handleChange(next);
                                }}
                              >
                                <DropdownMenuRadioItem value="restricted" closeOnClick>
                                  Restricted
                                </DropdownMenuRadioItem>
                                <DropdownMenuRadioItem value="anyone" closeOnClick>
                                  Anyone with the link
                                </DropdownMenuRadioItem>
                              </DropdownMenuRadioGroup>
                            </DropdownMenuContent>
                          </DropdownMenu>
                        )}
                      </form.Subscribe>
                      <p className="text-xs text-muted-foreground">
                        {createLink
                          ? canPublish
                            ? 'Anyone with the link can read this snapshot, including your code edits. Later edits stay private.'
                            : 'Your edits stay in this browser. Choose “Anyone with the link” to publish a snapshot.'
                          : accessCopy.description}
                      </p>
                    </div>
                  </div>
                </section>
              );
            }}
          </form.Field>

          {error && (
            <p role="alert" className="text-sm text-destructive">
              {error}
            </p>
          )}
          {link && (
            <input
              readOnly
              aria-label="Share link"
              value={link}
              onFocus={(event) => event.target.select()}
              className="min-w-0 rounded-lg border border-border px-3 py-2 text-sm"
            />
          )}
          <form.Subscribe selector={(state) => [state.values.access, state.isSubmitting] as const}>
            {([access, isSubmitting]) => {
              const canPublish = !createLink || access === 'anyone';
              return (
                <div className="flex items-center justify-between gap-3 pt-1">
                  <Button
                    type="submit"
                    variant="outline"
                    disabled={!canPublish || isSubmitting}
                    className="h-10 gap-2 rounded-full border-border-strong px-4 text-primary hover:bg-primary/10 hover:text-primary"
                  >
                    {copied ? (
                      <Check aria-hidden="true" className="size-4" />
                    ) : (
                      <Link2 aria-hidden="true" className="size-4" />
                    )}
                    <span aria-live="polite">{isSubmitting ? 'Saving…' : copied ? 'Link copied' : 'Copy link'}</span>
                  </Button>
                  <DialogClose render={<Button type="button" className="h-10 rounded-full px-6" />}>Done</DialogClose>
                </div>
              );
            }}
          </form.Subscribe>
        </form>
      </DialogContent>
    </Dialog>
  );
}
