import * as Diagram from '@stopdividingbyfour/ui/components/diagram';
import { estimate, features, input, score, weights } from '../../data/inference';

export function InferenceDiagram() {
  return (
    <Diagram.Root
      label={`The 39 bytes of “${input}” give eight nonzero features. Multiplying by the o200k_base weights and adding gives ${score.toFixed(4)}, an estimate of ${estimate} tokens.`}
    >
      <Diagram.Node id="input" title="UTF-8 bytes" note="16 + 16 + 7 bytes">
        <Diagram.TextStack>
          <Diagram.Text tone="series-1">{input.slice(0, 16).replaceAll(' ', '·')}</Diagram.Text>
          <Diagram.Text tone="series-2">{input.slice(16, 32).replaceAll(' ', '·')}</Diagram.Text>
          <Diagram.Text>{input.slice(32).replaceAll(' ', '·')}</Diagram.Text>
        </Diagram.TextStack>
      </Diagram.Node>
      <Diagram.Node id="features" title="23 features" note="8 nonzero">
        <Diagram.Rows
          rows={[
            { label: 'lowercase', value: features.lower },
            { label: 'space runs', value: features.space_runs },
            { label: 'digit groups', value: features.digit_groups },
            { label: 'Han', value: features.han },
          ]}
        />
      </Diagram.Node>
      <Diagram.Node id="weights" title="23 weights" note="o200k_base">
        <Diagram.Bars
          values={Object.values(weights).map((weight) => weight * 30)}
          baseline={84}
          showBaseline
          tone={(value) => (value > 0 ? 'primary' : 'series-2')}
        />
      </Diagram.Node>
      <Diagram.Node id="estimate" title="estimate" tone="accent" note="rounded sum">
        <Diagram.Stat value={`${estimate} tokens`} caption={`Σ = ${score.toFixed(4)}`} />
      </Diagram.Node>
      <Diagram.Flow />
    </Diagram.Root>
  );
}
