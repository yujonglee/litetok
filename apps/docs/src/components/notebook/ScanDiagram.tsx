import * as Diagram from '@stopdividingbyfour/ui/components/diagram';

// Keep the rounded values and pattern indices in sync with scan_diagram_example
// in crates/stopdividingbyfour-core/src/features/mod.rs.
const characters = [
  { label: 'lower', value: 4 },
  { label: 'han', value: 2 },
];
const patterns = [
  { label: 'space runs', value: 2 },
  { label: 'punct runs', value: 2 },
  { label: 'digit groups', value: 2 },
  { label: 'letter pairs', value: 21 },
];
const vector = [1, 4, 0, 0, 2, 2, 2, 21, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
const patternIndices = [3, 4, 5, 6, 7];

export function ScanDiagram() {
  return (
    <Diagram.Root
      size="tall"
      label="The scan of “Hello, 世界 2026!” counts characters by kind, such as 4 lowercase letters and 2 Han characters, and patterns between neighbors, such as 2 space runs and 2 digit groups. Letter pairs score 21 for how unusual they are in English. With a constant 1, they form a vector of 23 numbers."
    >
      <Diagram.Node id="text" title="one string" note="read left to right">
        <Diagram.TextStack>
          <Diagram.Text>Hello,</Diagram.Text>
          <Diagram.Text>世界</Diagram.Text>
          <Diagram.Text>2026!</Diagram.Text>
        </Diagram.TextStack>
      </Diagram.Node>

      <Diagram.Node id="characters" title="characters" note="17 kinds">
        <Diagram.Rows rows={characters} tone="series-1" />
      </Diagram.Node>

      <Diagram.Node id="patterns" title="patterns" note="5 kinds">
        <Diagram.Rows rows={patterns} tone="series-2" />
      </Diagram.Node>

      <Diagram.Node id="vector" title="features" note="1 + 17 + 5 = 23">
        <Diagram.Bars
          values={vector.map((count) => Math.min(count * 20, 80))}
          tone={(_, index) => (index === 0 ? 'muted' : patternIndices.includes(index) ? 'series-2' : 'series-1')}
        />
      </Diagram.Node>

      <Diagram.Flow />
    </Diagram.Root>
  );
}
