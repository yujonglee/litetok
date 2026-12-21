import assert from 'node:assert/strict';
import { test } from 'node:test';
import { codeText, disabledState, focusRing, iconSvg } from '@stopdividingbyfour/ui/lib/styles';
import { cn, cva } from '@stopdividingbyfour/ui/lib/utils';

test('cn resolves conflicting Tailwind utilities and custom semantic tokens', () => {
  assert.equal(cn('px-4 py-2', 'px-8'), 'py-2 px-8');
  assert.equal(cn('bg-surface', 'bg-toolbar'), 'bg-toolbar');
  assert.equal(cn('border-border', 'border-border-strong'), 'border-border-strong');
  assert.equal(cn('border-2', 'border-divider'), 'border-2 border-divider');
  assert.equal(cn('text-sm', 'text-muted-foreground', 'text-primary'), 'text-sm text-primary');
});

test('cn accepts clsx-style conditionals, objects, and arrays', () => {
  const hidden = false;
  assert.equal(cn('px-2', hidden && 'hidden', { 'px-4': true, italic: false }, ['py-1', undefined]), 'px-4 py-1');
});

test('cva composes with cn so user className overrides variant classes', () => {
  const pill = cva('rounded-lg px-2 py-1 text-sm', {
    variants: {
      tone: {
        neutral: 'bg-muted text-foreground',
        primary: 'bg-primary text-primary-foreground',
      },
    },
    defaultVariants: {
      tone: 'neutral',
    },
  });

  assert.equal(cn(pill(), 'px-4'), 'rounded-lg py-1 text-sm bg-muted text-foreground px-4');
  assert.equal(
    cn(pill({ tone: 'primary' }), 'bg-surface'),
    'rounded-lg px-2 py-1 text-sm text-primary-foreground bg-surface',
  );
});

test('shared style primitives compose cleanly with cn', () => {
  const merged = cn(focusRing, disabledState, iconSvg, codeText, 'text-sm');
  assert.match(merged, /\boutline-hidden\b/);
  assert.match(merged, /focus-visible:border-primary/);
  assert.match(merged, /focus-visible:ring-primary\/50/);
  assert.match(merged, /disabled:pointer-events-none/);
  assert.match(merged, /disabled:opacity-50/);
  assert.match(merged, /aria-disabled:pointer-events-none/);
  assert.match(merged, /aria-disabled:opacity-50/);
  assert.match(merged, /data-disabled:pointer-events-none/);
  assert.match(merged, /data-disabled:opacity-50/);
  assert.match(merged, /font-mono/);
  assert.match(merged, /\btext-sm\b/);
  assert.doesNotMatch(merged, /\btext-xs\b/);
});
