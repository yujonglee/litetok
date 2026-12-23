import * as Diagram from '@stopdividingbyfour/ui/components/diagram';
import { z } from 'astro/zod';
import { parse } from 'smol-toml';

const models = import.meta.glob<string>(
  '../../../../../crates/stopdividingbyfour-registry/tokenizers/qwen3/generated/model.toml',
  { eager: true, query: '?raw', import: 'default' },
);
const [model] = Object.values(models);
if (!model) throw new Error('Missing qwen3 registry data');
const { weights } = z.object({ weights: z.record(z.string(), z.number()) }).parse(parse(model));
const coefficients = Object.values(weights);
const scale = 42 / Math.max(...coefficients.map(Math.abs));

export function RegistryDiagram() {
  return (
    <Diagram.Root label="We count training texts with a pinned Qwen3 tokenizer from Hugging Face and fit 23 weights. Our registry publishes those weights and model mappings. Estimator.fetch() downloads and validates the snapshot, falling back to the SDK bundle on failure.">
      <Diagram.Node id="source" title="Hugging Face" tone="dashed" note="pinned revision">
        <Diagram.TextStack>
          <Diagram.Text tone="series-1">Qwen/Qwen3-8B</Diagram.Text>
          <Diagram.Text>tokenizer.json</Diagram.Text>
        </Diagram.TextStack>
      </Diagram.Node>
      <Diagram.Node id="training" title="Training" note="fit 23 weights">
        <Diagram.Bars
          values={coefficients.map((weight) => weight * scale)}
          baseline={88}
          showBaseline
          tone={(weight) => (weight > 0 ? 'primary' : 'series-2')}
        />
      </Diagram.Node>
      <Diagram.Node id="registry" title="Our registry" tone="accent" note="complete snapshot">
        <Diagram.TextStack y={54}>
          <Diagram.Text tone="series-1">Qwen/Qwen3-8B</Diagram.Text>
          <Diagram.Text tone="primary">↳ qwen3 weights</Diagram.Text>
          <Diagram.Text>+ other models</Diagram.Text>
        </Diagram.TextStack>
      </Diagram.Node>
      <Diagram.Node id="fetch" title="Estimator.fetch" note="error → SDK bundle">
        <Diagram.TextStack>
          <Diagram.Text tone="primary">GET latest.json</Diagram.Text>
          <Diagram.Text>Validate data</Diagram.Text>
        </Diagram.TextStack>
      </Diagram.Node>
      <Diagram.Flow />
    </Diagram.Root>
  );
}
