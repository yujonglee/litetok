import * as Diagram from '@stopdividingbyfour/ui/components/diagram';
import * as m from 'motion/react-m';

export type AccuracyDiagramProps = {
  columns: 2 | 4;
  tokenizer: string;
  /** Mean absolute percentage error as a fraction, by kind of held-out text. */
  domains: readonly { name: string; charsPer4: number; estimate: number }[];
};

const barWidth = 138;
const percent = (value: number) => `${(100 * value).toFixed(1)}%`;

export function AccuracyDiagram({ columns, tokenizer, domains }: AccuracyDiagramProps) {
  const max = Math.max(...domains.flatMap(({ charsPer4, estimate }) => [charsPer4, estimate]));
  const summary = domains
    .map(({ name, charsPer4, estimate }) => `${name} ${percent(charsPer4)} against ${percent(estimate)}`)
    .join(', ');

  return (
    <Diagram.Root
      columns={columns}
      label={`Mean error for ${tokenizer} by kind of text, characters divided by four against stopdividingbyfour: ${summary}.`}
    >
      {domains.map(({ name, charsPer4, estimate }) => (
        <Diagram.Node key={name} id={name}>
          <Diagram.NodeTitle>{name}</Diagram.NodeTitle>
          <Diagram.NodeContent stagger={0.08}>
            {[
              { label: 'chars ÷ 4', value: charsPer4, y: 50, bar: 'fill-chart-3', text: 'fill-muted-foreground' },
              { label: 'estimate', value: estimate, y: 86, bar: 'fill-primary', text: 'fill-primary' },
            ].map(({ label, value, y, bar, text }) => (
              <g key={label}>
                <text x="16" y={y} className="fill-muted-foreground text-[12px]">
                  {label}
                </text>
                <text x="154" y={y} textAnchor="end" className={`${text} text-[12px]`}>
                  {percent(value)}
                </text>
                <m.rect
                  x="16"
                  y={y + 8}
                  width={(barWidth * value) / max}
                  height="8"
                  rx="2"
                  className={bar}
                  style={{ transformBox: 'fill-box', transformOrigin: 'left' }}
                  variants={{ hidden: { scaleX: 0 }, visible: { scaleX: 1, transition: { duration: 0.35 } } }}
                />
              </g>
            ))}
          </Diagram.NodeContent>
          <Diagram.NodeNote>mean error</Diagram.NodeNote>
        </Diagram.Node>
      ))}
    </Diagram.Root>
  );
}
