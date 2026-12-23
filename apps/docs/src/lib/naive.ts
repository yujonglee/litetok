export function naiveTokens(chars: number): number {
  return Math.ceil(chars / 4);
}

export function computeNaiveErrorPercent(estimate: number, naive: number, exact?: number | null): number {
  const reference = exact ?? estimate;
  return reference > 0 ? ((naive - reference) / reference) * 100 : 0;
}

export function formatNaiveDelta(percent: number): string {
  if (percent === 0) return 'Matches len/4';
  // Round the magnitude like the social card, including at negative half percentages.
  const magnitude = Math.round(Math.abs(percent));
  if (magnitude === 0) return `len/4 is <1% ${percent > 0 ? 'over' : 'under'}`;
  return percent > 0 ? `len/4 is +${magnitude}% over` : `len/4 is ${magnitude}% under`;
}
