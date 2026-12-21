import * as Diagram from '@stopdividingbyfour/ui/components/diagram';

export type EstimateDiagramProps = {
  columns: 2 | 4;
};

const featureCount = 26;
const heights = Array.from({ length: featureCount }, (_, i) => 8 + ((i * 37 + 11) % 41));
const weights = Array.from({ length: featureCount }, (_, i) => ((i * 53 + 7) % 47) - 18);

export function EstimateDiagram({ columns }: EstimateDiagramProps) {
  return (
    <Diagram.Root
      columns={columns}
      label="Text is scanned once into 26 feature counts, multiplied by the tokenizer's 26 weights, and summed into one estimated token count."
    >
      <Diagram.Node id="text">
        <Diagram.NodeTitle>UTF-8 text</Diagram.NodeTitle>
        <Diagram.NodeContent>
          <Diagram.TextStack x={16} y={64} lineHeight={22} className="text-[14px]">
            <text className="fill-chart-2">
              Hello,<tspan className="fill-chart-3"> world</tspan>
              <tspan className="fill-muted-foreground">!</tspan>
            </text>
            <text className="fill-chart-4">こんにちは</text>
            <text className="fill-chart-5">
              fn<tspan className="fill-muted-foreground"> main</tspan>() {'{}'}
            </text>
          </Diagram.TextStack>
        </Diagram.NodeContent>
        <Diagram.NodeNote>any length</Diagram.NodeNote>
      </Diagram.Node>

      <Diagram.Node id="scan">
        <Diagram.NodeTitle>one scan</Diagram.NodeTitle>
        <Diagram.NodeContent stagger={0.01}>
          <Diagram.Bars values={heights} baseline={110} barClassName="fill-chart-2" />
        </Diagram.NodeContent>
        <Diagram.NodeNote>26 features</Diagram.NodeNote>
      </Diagram.Node>

      <Diagram.Node id="weights">
        <Diagram.NodeTitle>weights</Diagram.NodeTitle>
        <Diagram.NodeContent stagger={0.01}>
          <Diagram.Bars
            values={weights}
            baseline={84}
            showBaseline
            barClassName={(w) => (w > 0 ? 'fill-primary' : 'fill-chart-4')}
          />
        </Diagram.NodeContent>
        <Diagram.NodeNote>104 B per tokenizer</Diagram.NodeNote>
      </Diagram.Node>

      <Diagram.Node id="estimate">
        <Diagram.NodeTitle>estimate</Diagram.NodeTitle>
        <Diagram.NodeContent>
          <Diagram.Reveal>
            <text x="16" y="78" className="fill-muted-foreground text-[15px]">
              Σ fᵢ · wᵢ
            </text>
            <text x="16" y="104" className="fill-primary text-[26px]">
              ≈ tokens
            </text>
          </Diagram.Reveal>
        </Diagram.NodeContent>
        <Diagram.NodeNote>one dot product</Diagram.NodeNote>
      </Diagram.Node>

      <Diagram.Flow />
    </Diagram.Root>
  );
}
