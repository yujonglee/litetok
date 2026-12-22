import * as Diagram from '@stopdividingbyfour/ui/components/diagram';

export type ScanDiagramProps = {
  columns: 2 | 4;
};

type Count = readonly [name: string, count: number];

// Nonzero features of "Hello, 世界 2026!", in FEATURE_NAMES order.
const characters: readonly Count[] = [
  ['lower', 4],
  ['upper', 1],
  ['spaces', 2],
  ['punct', 2],
  ['han', 2],
];
const patterns: readonly Count[] = [
  ['word runs', 1],
  ['space runs', 2],
  ['punct runs', 2],
  ['repeats', 1],
  ['script runs', 1],
  ['digit groups', 2],
];
const vector = [1, 4, 1, 0, 2, 0, 0, 0, 0, 2, 2, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 2, 2, 1, 1, 2];

const box = { width: 170, height: 176 };
const pitch = { x: 230, y: 216 };

function Counts({ rows, className }: { rows: readonly Count[]; className: string }) {
  return rows.map(([name, count], index) => (
    <Diagram.Reveal key={name}>
      <text x="16" y={52 + index * 17} className="fill-muted-foreground text-[12px]">
        {name}
      </text>
      <text x="154" y={52 + index * 17} textAnchor="end" className={`${className} text-[12px]`}>
        {count}
      </text>
    </Diagram.Reveal>
  ));
}

export function ScanDiagram({ columns }: ScanDiagramProps) {
  return (
    <Diagram.Root
      columns={columns}
      box={box}
      pitch={pitch}
      label="The scan of “Hello, 世界 2026!” counts characters by kind, such as 4 lowercase letters and 2 Han characters, and patterns between neighbors, such as 1 word run and 2 digit groups. With a constant 1, they form a vector of 26 numbers."
    >
      <Diagram.Node id="text">
        <Diagram.NodeTitle>one string</Diagram.NodeTitle>
        <Diagram.NodeContent>
          <Diagram.TextStack x={16} y={72} lineHeight={26} className="text-[16px]">
            <text className="fill-chart-2">
              Hello<tspan className="fill-muted-foreground">,</tspan>
            </text>
            <text className="fill-chart-4">世界</text>
            <text className="fill-chart-3">
              2026<tspan className="fill-muted-foreground">!</tspan>
            </text>
          </Diagram.TextStack>
        </Diagram.NodeContent>
        <Diagram.NodeNote>read left to right</Diagram.NodeNote>
      </Diagram.Node>

      <Diagram.Node id="characters">
        <Diagram.NodeTitle>characters</Diagram.NodeTitle>
        <Diagram.NodeContent stagger={0.03}>
          <Counts rows={characters} className="fill-chart-2" />
        </Diagram.NodeContent>
        <Diagram.NodeNote>17 kinds</Diagram.NodeNote>
      </Diagram.Node>

      <Diagram.Node id="patterns">
        <Diagram.NodeTitle>patterns</Diagram.NodeTitle>
        <Diagram.NodeContent stagger={0.03}>
          <Counts rows={patterns} className="fill-chart-4" />
        </Diagram.NodeContent>
        <Diagram.NodeNote>8 kinds</Diagram.NodeNote>
      </Diagram.Node>

      <Diagram.Node id="vector">
        <Diagram.NodeTitle>features</Diagram.NodeTitle>
        <Diagram.NodeContent stagger={0.01}>
          <Diagram.Bars
            values={vector.map((count) => count * 20)}
            baseline={138}
            barClassName={(_, index) =>
              index === 0 ? 'fill-muted-foreground' : index < 18 ? 'fill-chart-2' : 'fill-chart-4'
            }
          />
        </Diagram.NodeContent>
        <Diagram.NodeNote>1 + 17 + 8 = 26</Diagram.NodeNote>
      </Diagram.Node>

      <Diagram.Flow />
    </Diagram.Root>
  );
}
