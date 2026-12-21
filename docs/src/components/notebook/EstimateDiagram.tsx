import * as Diagram from '@litetok/notebook-react/diagram';
import { cn } from '@litetok/ui/lib/utils';
import * as m from 'motion/react-m';

export type EstimateDiagramProps = {
  columns: 2 | 4;
};

const featureCount = 26;
const heights = Array.from({ length: featureCount }, (_, i) => 8 + ((i * 37 + 11) % 41));
const weights = Array.from({ length: featureCount }, (_, i) => ((i * 53 + 7) % 47) - 18);
const bar = (i: number) => 18 + i * 5.2;

export function EstimateDiagram({ columns }: EstimateDiagramProps) {
  return (
    <Diagram.Root
      columns={columns}
      label="Text is scanned once into 26 feature counts, multiplied by the tokenizer's 26 weights, and summed into one estimated token count."
    >
      <Diagram.Node id="text">
        <Diagram.NodeTitle>UTF-8 text</Diagram.NodeTitle>
        <Diagram.NodeContent transform="translate(16 64)" className="text-[14px]">
          <text y="0" className="fill-chart-2">
            Hello,<tspan className="fill-chart-3"> world</tspan>
            <tspan className="fill-muted-foreground">!</tspan>
          </text>
          <text y="22" className="fill-chart-4">
            こんにちは
          </text>
          <text y="44" className="fill-chart-5">
            fn<tspan className="fill-muted-foreground"> main</tspan>() {'{}'}
          </text>
        </Diagram.NodeContent>
        <Diagram.NodeNote>any length</Diagram.NodeNote>
      </Diagram.Node>

      <Diagram.Node id="scan">
        <Diagram.NodeTitle>one scan</Diagram.NodeTitle>
        <Diagram.NodeContent>
          {heights.map((h, i) => (
            <m.rect
              key={i}
              x={bar(i) - 2}
              y={110 - h}
              width="3.2"
              height={h}
              rx="1"
              className="fill-chart-2"
              style={{ transformBox: 'fill-box', transformOrigin: 'bottom' }}
              variants={{
                hidden: { scaleY: 0 },
                visible: {
                  scaleY: 1,
                  transition: { duration: 0.25, delay: 0.18 + i * 0.01, ease: Diagram.DIAGRAM_EASE },
                },
              }}
            />
          ))}
        </Diagram.NodeContent>
        <Diagram.NodeNote>26 features</Diagram.NodeNote>
      </Diagram.Node>

      <Diagram.Node id="weights">
        <Diagram.NodeTitle>weights</Diagram.NodeTitle>
        <Diagram.NodeContent>
          <line x1="14" y1="84" x2="156" y2="84" className="stroke-border" />
          {weights.map((w, i) => (
            <m.rect
              key={i}
              x={bar(i) - 2}
              y={w > 0 ? 84 - w : 84}
              width="3.2"
              height={Math.abs(w) || 1}
              rx="1"
              className={cn(w > 0 ? 'fill-primary' : 'fill-chart-4')}
              style={{ transformBox: 'fill-box', transformOrigin: w > 0 ? 'bottom' : 'top' }}
              variants={{
                hidden: { scaleY: 0 },
                visible: {
                  scaleY: 1,
                  transition: { duration: 0.25, delay: 0.42 + i * 0.01, ease: Diagram.DIAGRAM_EASE },
                },
              }}
            />
          ))}
        </Diagram.NodeContent>
        <Diagram.NodeNote>104 B per tokenizer</Diagram.NodeNote>
      </Diagram.Node>

      <Diagram.Node id="estimate">
        <Diagram.NodeTitle>estimate</Diagram.NodeTitle>
        <Diagram.NodeContent>
          <m.g
            variants={{
              hidden: { opacity: 0, y: 4 },
              visible: {
                opacity: 1,
                y: 0,
                transition: { duration: 0.28, delay: 0.68, ease: Diagram.DIAGRAM_EASE },
              },
            }}
          >
            <text x="16" y="78" className="fill-muted-foreground text-[15px]">
              Σ fᵢ · wᵢ
            </text>
            <text x="16" y="104" className="fill-primary text-[26px]">
              ≈ tokens
            </text>
          </m.g>
        </Diagram.NodeContent>
        <Diagram.NodeNote>one dot product</Diagram.NodeNote>
      </Diagram.Node>

      <Diagram.Flow />
    </Diagram.Root>
  );
}
