import * as Diagram from '@stopdividingbyfour/ui/components/diagram';

export function ModelFrameDiagram() {
  return (
    <Diagram.Root label="For one user message on gpt-6.3-astra, the SDK selects o200k_base and the oai-compact profile. Five text tokens plus six overhead tokens give eleven input tokens.">
      <Diagram.Node id="request" title="Responses" note="one user message">
        <Diagram.TextStack>
          <Diagram.Text>gpt-6.3-astra</Diagram.Text>
          <Diagram.Text tone="series-1">Hello, world 7</Diagram.Text>
        </Diagram.TextStack>
      </Diagram.Node>
      <Diagram.Node id="model-frame" title="Model lookup" note="exact model ID">
        <Diagram.TextStack>
          <Diagram.Text tone="series-1">o200k_base</Diagram.Text>
          <Diagram.Text tone="primary">oai-compact</Diagram.Text>
        </Diagram.TextStack>
      </Diagram.Node>
      <Diagram.Node id="parts" title="Input tokens" note="default settings">
        <Diagram.Meters
          meters={[
            { label: 'Text', value: 5, fraction: 5 / 11, tone: 'series-1' },
            { label: 'Overhead', value: 6, fraction: 6 / 11, tone: 'primary' },
          ]}
        />
      </Diagram.Node>
      <Diagram.Node id="total" title="Request total" tone="accent" note="one turn">
        <Diagram.Stat value="11 tokens" caption="5 + 6" />
      </Diagram.Node>
      <Diagram.Flow />
    </Diagram.Root>
  );
}

export function TurnsDiagram() {
  return (
    <Diagram.Root label="The first user message costs 11 tokens. The assistant adds 11 and the next user adds 9. The conversation has 15 text tokens and 16 overhead tokens.">
      {[
        { id: 'first-user', title: 'User', frame: 6, total: 11 },
        { id: 'assistant-turn', title: 'Assistant', frame: 6, total: 22 },
        { id: 'next-user', title: 'User', frame: 4, total: 31 },
      ].map(({ id, title, frame, total }) => (
        <Diagram.Node key={id} id={id} title={title} note={`${total} so far`}>
          <Diagram.Rows
            rows={[
              { label: 'Text', value: 5 },
              { label: 'Overhead', value: frame },
              { label: 'Turn cost', value: 5 + frame },
            ]}
          />
        </Diagram.Node>
      ))}
      <Diagram.Node id="conversation" title="Request total" tone="accent" note="three turns">
        <Diagram.Stat value="31 tokens" caption="15 + 16" />
      </Diagram.Node>
      <Diagram.Flow />
    </Diagram.Root>
  );
}

export function ToolFrameDiagram() {
  return (
    <Diagram.Root label="For Claude Sonnet 4.6, a 12-token user message plus 13 estimated tool definition tokens and 504 tool overhead tokens gives a local estimate of 529. Anthropic counted 531.">
      <Diagram.Node id="base" title="User message" note="5 text + 7 overhead">
        <Diagram.Stat value="12" caption="without tools" />
      </Diagram.Node>
      <Diagram.Node id="definition" title="Tool definition" note="estimated text">
        <Diagram.Stat value="+13" caption="name and schema" />
      </Diagram.Node>
      <Diagram.Node id="tool-frame" title="Tool framing" note="once per request">
        <Diagram.Stat value="+504" caption="auto choice" />
      </Diagram.Node>
      <Diagram.Node id="with-tools" title="Local estimate" tone="accent" note="531 at the provider">
        <Diagram.Stat value="529" caption="18 + 511" />
      </Diagram.Node>
      <Diagram.Flow />
    </Diagram.Root>
  );
}
