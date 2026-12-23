export function naiveTokens(chars: number): number {
  return Math.ceil(chars / 4);
}

export function tokenCount(count: number): string {
  return `${count.toLocaleString('en-US')} ${count === 1 ? 'token' : 'tokens'}`;
}

export function tokenError(count: number, exact: number): string {
  if (count === exact) return 'Matches the exact count';
  const gap = Math.abs(count - exact);
  const difference = `${tokenCount(gap)} ${count < exact ? 'under' : 'over'}`;
  if (exact === 0) return difference;
  const percent = Math.round((gap * 100) / exact);
  return `${difference} (${percent || '<1'}%)`;
}
