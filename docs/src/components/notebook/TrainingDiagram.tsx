import * as Diagram from '@stopdividingbyfour/ui/components/diagram';

export type TrainingDiagramProps = {
  columns: 2 | 4;
};

// Exact o200k_base counts.
const samples = [
  { text: 'Hello, world!', count: 4, className: 'fill-chart-2' },
  { text: 'こんにちは', count: 1, className: 'fill-chart-4' },
  { text: 'fn main() {}', count: 4, className: 'fill-chart-5' },
];

export function TrainingDiagram({ columns }: TrainingDiagramProps) {
  return (
    <Diagram.Root
      columns={columns}
      label="Offline, an exact tokenizer counts the tokens in each training text, and a fit finds the 26 weights that best reproduce those counts. Only the 104 bytes of weights ship; the corpus and vocabulary do not."
    >
      <Diagram.Node id="corpus" tone="dashed">
        <Diagram.NodeTitle>corpus</Diagram.NodeTitle>
        <Diagram.NodeContent>
          <Diagram.TextStack x={16} y={58} lineHeight={22} className="text-[14px]">
            {samples.map(({ text, className }) => (
              <text key={text} className={className}>
                {text}
              </text>
            ))}
          </Diagram.TextStack>
        </Diagram.NodeContent>
        <Diagram.NodeNote>prose, code, JSON</Diagram.NodeNote>
      </Diagram.Node>

      <Diagram.Node id="labels" tone="dashed">
        <Diagram.NodeTitle>exact tokenizer</Diagram.NodeTitle>
        <Diagram.NodeContent>
          <Diagram.TextStack x={16} y={58} lineHeight={22} className="text-[14px]">
            {samples.map(({ text, count, className }) => (
              <text key={text} className={className}>
                {count} {count === 1 ? 'token' : 'tokens'}
              </text>
            ))}
          </Diagram.TextStack>
        </Diagram.NodeContent>
        <Diagram.NodeNote>true counts</Diagram.NodeNote>
      </Diagram.Node>

      <Diagram.Node id="fit" tone="dashed">
        <Diagram.NodeTitle>fit</Diagram.NodeTitle>
        <Diagram.NodeContent>
          <Diagram.Reveal>
            <text x="16" y="66" className="fill-foreground text-[13px]">
              Σ fᵢ · wᵢ ≈ count
            </text>
            <text x="16" y="92" className="fill-muted-foreground text-[13px]">
              minimize % error
            </text>
          </Diagram.Reveal>
        </Diagram.NodeContent>
        <Diagram.NodeNote>60 rounds of IRLS</Diagram.NodeNote>
      </Diagram.Node>

      <Diagram.Node id="ship" tone="accent">
        <Diagram.NodeTitle>what ships</Diagram.NodeTitle>
        <Diagram.NodeContent>
          <Diagram.Reveal>
            <text x="16" y="74" className="fill-primary text-[26px]">
              104 B
            </text>
            <text x="16" y="98" className="fill-muted-foreground text-[13px]">
              26 f32 weights
            </text>
          </Diagram.Reveal>
        </Diagram.NodeContent>
        <Diagram.NodeNote>no vocabulary</Diagram.NodeNote>
      </Diagram.Node>

      <Diagram.Flow />
    </Diagram.Root>
  );
}
