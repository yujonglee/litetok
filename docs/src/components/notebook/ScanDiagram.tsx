import * as Diagram from '@stopdividingbyfour/ui/components/diagram';

// Nonzero features of "Hello, 世界 2026!", in FEATURE_NAMES order.
const characters = [
  { label: 'lower', value: 4 },
  { label: 'upper', value: 1 },
  { label: 'spaces', value: 2 },
  { label: 'punct', value: 2 },
  { label: 'han', value: 2 },
];
const patterns = [
  { label: 'word runs', value: 1 },
  { label: 'space runs', value: 2 },
  { label: 'punct runs', value: 2 },
  { label: 'repeats', value: 1 },
  { label: 'script runs', value: 1 },
  { label: 'digit groups', value: 2 },
];
const vector = [1, 4, 1, 0, 2, 0, 0, 0, 0, 2, 2, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 2, 2, 1, 1, 2];

export function ScanDiagram() {
  return (
    <Diagram.Root
      size="tall"
      label="The scan of “Hello, 世界 2026!” counts characters by kind, such as 4 lowercase letters and 2 Han characters, and patterns between neighbors, such as 1 word run and 2 digit groups. With a constant 1, they form a vector of 26 numbers."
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

      <Diagram.Node id="patterns" title="patterns" note="8 kinds">
        <Diagram.Rows rows={patterns} tone="series-2" />
      </Diagram.Node>

      <Diagram.Node id="vector" title="features" note="1 + 17 + 8 = 26">
        <Diagram.Bars
          values={vector.map((count) => count * 20)}
          tone={(_, index) => (index === 0 ? 'muted' : index < 18 ? 'series-1' : 'series-2')}
        />
      </Diagram.Node>

      <Diagram.Flow />
    </Diagram.Root>
  );
}
