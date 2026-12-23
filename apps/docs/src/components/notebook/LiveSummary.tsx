import { useDebounceValue } from 'usehooks-ts';

/** Announces the latest result once the input pauses, instead of on every keystroke or slider step. */
export function LiveSummary({ children }: { children: string }) {
  const [settled] = useDebounceValue(children, 800);
  return (
    <p role="status" className="sr-only">
      {settled}
    </p>
  );
}
