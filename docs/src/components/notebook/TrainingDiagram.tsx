import * as Diagram from '@stopdividingbyfour/ui/components/diagram';

// Exact o200k_base counts.
const samples = [
  { text: 'Hello, world!', count: 4, tone: 'series-1' },
  { text: 'こんにちは', count: 1, tone: 'series-2' },
  { text: 'fn main() {}', count: 4, tone: 'default' },
] as const;

export function TrainingDiagram() {
  return (
    <Diagram.Root label="Offline, an exact tokenizer counts the tokens in each training text, and a fit finds the 26 weights that best reproduce those counts. Only the 104 bytes of weights ship; the corpus and vocabulary do not.">
      <Diagram.Node id="corpus" tone="dashed" title="corpus" note="prose, code, JSON">
        <Diagram.TextStack>
          {samples.map(({ text, tone }) => (
            <Diagram.Text key={text} tone={tone}>
              {text}
            </Diagram.Text>
          ))}
        </Diagram.TextStack>
      </Diagram.Node>

      <Diagram.Node id="labels" tone="dashed" title="exact tokenizer" note="true counts">
        <Diagram.TextStack>
          {samples.map(({ text, count, tone }) => (
            <Diagram.Text key={text} tone={tone}>
              {count} {count === 1 ? 'token' : 'tokens'}
            </Diagram.Text>
          ))}
        </Diagram.TextStack>
      </Diagram.Node>

      <Diagram.Node id="fit" tone="dashed" title="fit" note="60 rounds of IRLS">
        <Diagram.TextStack>
          <Diagram.Text>Σ fᵢwᵢ ≈ count</Diagram.Text>
          <Diagram.Text tone="muted">minimize error</Diagram.Text>
        </Diagram.TextStack>
      </Diagram.Node>

      <Diagram.Node id="ship" tone="accent" title="what ships" note="no vocabulary">
        <Diagram.Stat value="104 B" caption="26 f32 weights" />
      </Diagram.Node>

      <Diagram.Flow />
    </Diagram.Root>
  );
}
