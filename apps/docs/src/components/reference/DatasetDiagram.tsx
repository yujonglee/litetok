import * as Diagram from '@stopdividingbyfour/ui/components/diagram';
import corpus from '../../lib/corpus-samples.ts?summary';

const number = (value: number) => value.toLocaleString('en-US');

export function DatasetDiagram() {
  const { groups, documents, splits, samples, kinds, lengths, maxLength } = corpus;
  const bands = [
    { label: '≤ 32', value: number(lengths.short) },
    { label: '33–127', value: number(lengths.medium) },
    { label: '≥ 128', value: number(lengths.long) },
  ];
  const summary = [
    `${groups} groups with ${documents} documents`,
    `${samples} samples including ${kinds.map(([kind, n]) => `${n} ${kind}`).join(', ')}`,
    ...bands.map(({ label, value }) => `${value} samples of ${label} characters`),
    `Maximum length ${maxLength} characters`,
  ];
  return (
    <Diagram.Root label={summary.join('. ')}>
      <Diagram.Node id="groups" title="groups" note="by language or type">
        <Diagram.Stat value={groups} caption="domains" />
      </Diagram.Node>
      <Diagram.Node id="documents" title="documents" note={`${number(documents)} total`}>
        <Diagram.Rows rows={splits.map(({ name, documents }) => ({ label: name, value: number(documents) }))} />
      </Diagram.Node>
      <Diagram.Node id="samples" title="samples" tone="accent" note={`${number(samples)} total`}>
        <Diagram.Rows rows={kinds.map(([label, n]) => ({ label, value: number(n) }))} tone="primary" />
      </Diagram.Node>
      <Diagram.Node id="length" title="characters" note={`max ${number(maxLength)} per sample`}>
        <Diagram.Rows rows={bands} />
      </Diagram.Node>
      <Diagram.Flow />
    </Diagram.Root>
  );
}
