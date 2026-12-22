import * as Diagram from '@stopdividingbyfour/ui/components/diagram';

export type AccuracyDiagramProps = {
  tokenizer: string;
  /** Mean absolute percentage error as a fraction, by kind of held-out text. */
  domains: readonly { name: string; charsPer4: number; estimate: number }[];
};

const percent = (value: number) => `${(100 * value).toFixed(1)}%`;

export function AccuracyDiagram({ tokenizer, domains }: AccuracyDiagramProps) {
  const max = Math.max(...domains.flatMap(({ charsPer4, estimate }) => [charsPer4, estimate]));
  const summary = domains
    .map(({ name, charsPer4, estimate }) => `${name} ${percent(charsPer4)} against ${percent(estimate)}`)
    .join(', ');

  return (
    <Diagram.Root
      label={`Mean error for ${tokenizer} by kind of text, characters divided by four against stopdividingbyfour: ${summary}.`}
    >
      {domains.map(({ name, charsPer4, estimate }) => (
        <Diagram.Node key={name} id={name} title={name} note="mean error">
          <Diagram.Meters
            meters={[
              { label: 'chars ÷ 4', value: percent(charsPer4), fraction: charsPer4 / max, tone: 'baseline' },
              { label: 'estimate', value: percent(estimate), fraction: estimate / max, tone: 'primary' },
            ]}
          />
        </Diagram.Node>
      ))}
    </Diagram.Root>
  );
}
