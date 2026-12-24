import * as Diagram from '@stopdividingbyfour/ui/components/diagram';

export type PipelineDiagramProps = {
  samples: number;
  /** Tokenizers with exact counts. */
  tokenizers: number;
  /** Tokenizers with weights of their own. */
  own: number;
};

const number = (value: number) => value.toLocaleString('en-US');

export function PipelineDiagram({ samples, tokenizers, own }: PipelineDiagramProps) {
  return (
    <Diagram.Root
      label={`The trainer takes exact counts of ${number(samples)} samples from each of ${tokenizers} tokenizers, fits 23 weights to the counts, and lets a tokenizer reuse other weights if that adds at most 0.25 points of error overall and 1 point in any group. ${own} tokenizers keep their own weights. Weights ship if the validation error is at most 20%.`}
    >
      <Diagram.Node id="count" title="1. count" note="exact tokenizer">
        <Diagram.Rows
          rows={[
            { label: 'samples', value: number(samples) },
            { label: 'tokenizers', value: tokenizers },
          ]}
        />
      </Diagram.Node>
      <Diagram.Node id="fit" title="2. fit" note="same recipe for all">
        <Diagram.Stat value="23" caption="weights" />
      </Diagram.Node>
      <Diagram.Node id="share" title="3. share" note={`${own} own, ${tokenizers - own} shared`}>
        <Diagram.Rows
          rows={[
            { label: 'overall', value: '≤ 0.25 pt' },
            { label: 'each group', value: '≤ 1 pt' },
          ]}
        />
      </Diagram.Node>
      <Diagram.Node id="ship" title="4. check, ship" tone="accent" note="validation error">
        <Diagram.Stat value="≤ 20%" caption="or nothing ships" />
      </Diagram.Node>
      <Diagram.Flow />
    </Diagram.Root>
  );
}
