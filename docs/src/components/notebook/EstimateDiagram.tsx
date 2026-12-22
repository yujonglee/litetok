import * as Diagram from '@stopdividingbyfour/ui/components/diagram';

const featureCount = 26;
const heights = Array.from({ length: featureCount }, (_, i) => 8 + ((i * 37 + 11) % 41));
const weights = Array.from({ length: featureCount }, (_, i) => ((i * 53 + 7) % 47) - 18);

export function EstimateDiagram() {
  return (
    <Diagram.Root label="Text is scanned once into 26 feature counts, multiplied by the tokenizer's 26 weights, and summed into one estimated token count.">
      <Diagram.Node id="text" title="UTF-8 text" note="any length">
        <Diagram.TextStack>
          <Diagram.Text tone="series-1">Hello, world!</Diagram.Text>
          <Diagram.Text tone="series-2">こんにちは</Diagram.Text>
          <Diagram.Text>fn main() {'{}'}</Diagram.Text>
        </Diagram.TextStack>
      </Diagram.Node>

      <Diagram.Node id="scan" title="one scan" note="26 features">
        <Diagram.Bars values={heights} tone="series-1" />
      </Diagram.Node>

      <Diagram.Node id="weights" title="weights" note="104 B per tokenizer">
        <Diagram.Bars
          values={weights}
          baseline={84}
          showBaseline
          tone={(weight) => (weight > 0 ? 'primary' : 'series-2')}
        />
      </Diagram.Node>

      <Diagram.Node id="estimate" title="estimate" note="one dot product">
        <Diagram.Stat value="≈ tokens" caption="Σ fᵢ · wᵢ" />
      </Diagram.Node>

      <Diagram.Flow />
    </Diagram.Root>
  );
}
