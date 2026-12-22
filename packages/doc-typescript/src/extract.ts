import {
  Application,
  type Comment,
  Converter,
  type DeclarationReflection,
  Logger,
  LogLevel,
  ReflectionKind,
  type SignatureReflection,
} from 'typedoc';
import type ts from 'typescript';
import type { Reference, ReferenceMember, ReferenceSymbol } from './schema.ts';

const groupOf = new Map<ReflectionKind, ReferenceSymbol['group']>([
  [ReflectionKind.Class, 'classes'],
  [ReflectionKind.Function, 'functions'],
  [ReflectionKind.Interface, 'types'],
  [ReflectionKind.TypeAlias, 'types'],
]);

class ProblemLogger extends Logger {
  problems: string[] = [];

  override log(message: string, level: LogLevel) {
    if (level >= LogLevel.Warn) this.problems.push(message);
  }
}

type Documented = DeclarationReflection | SignatureReflection;

function markdown(comment: Comment | undefined) {
  if (!comment) return '';
  const parts = [
    comment.summary,
    ...comment.blockTags.map((tag) => [{ kind: 'text', text: `\n\n${tag.tag.slice(1)}: ` } as const, ...tag.content]),
  ];
  return parts
    .flat()
    .map((part) => {
      if (part.kind !== 'inline-tag') return part.text;
      if (typeof part.target === 'string') return `[${part.text}](${part.target})`;
      return `\`${part.target && 'getFullName' in part.target ? part.target.getFullName() : part.text}\``;
    })
    .join('')
    .trim();
}

function declarationText(node: ts.Node) {
  const [first = '', ...rest] = node
    .getText()
    .replace(/^export (declare )?/, '')
    .split('\n');
  const indent = Math.min(...rest.filter((line) => line.trim()).map((line) => line.search(/\S/)));
  return [first, ...rest.map((line) => line.slice(indent))].join('\n').replace(/;$/, '');
}

/** Reads the public declarations of `entryPoint`. Any TypeDoc warning is an error. */
export async function extract(entryPoint: string, tsconfig: string, packageName: string): Promise<Reference> {
  const app = await Application.bootstrap({
    entryPoints: [entryPoint],
    tsconfig,
    name: packageName,
    excludePrivate: true,
    readme: 'none',
    sort: ['source-order'],
    validation: { notExported: true, invalidLink: true, invalidPath: true, notDocumented: true },
    requiredToBeDocumented: [
      'Class',
      'Constructor',
      'Method',
      'Accessor',
      'Property',
      'Function',
      'Interface',
      'TypeAlias',
      'Enum',
      'EnumMember',
      'Variable',
    ],
  });

  const logger = new ProblemLogger();
  app.logger = logger;

  const declarations = new Map<number, string>();
  app.converter.on(Converter.EVENT_CREATE_DECLARATION, (context, reflection) => {
    const node = context.getSymbolFromReflection(reflection)?.declarations?.[0];
    if (node) declarations.set(reflection.id, declarationText(node));
  });

  const project = await app.convert();
  if (project) app.validate(project);
  if (!project || logger.problems.length > 0) {
    throw new Error(`TypeDoc found problems in the public declarations:\n${logger.problems.join('\n')}`);
  }

  const signatureOf = (reflection: DeclarationReflection) => {
    const text = declarations.get(reflection.id);
    if (!text) throw new Error(`no declaration for ${reflection.getFullName()}`);
    return text;
  };
  const docOf = (reflection: DeclarationReflection) => {
    const documented: (Documented | undefined)[] = [
      reflection,
      reflection.getSignature,
      ...(reflection.signatures ?? []),
    ];
    return markdown(documented.find((item) => item?.hasComment())?.comment);
  };

  const member = (reflection: DeclarationReflection): ReferenceMember => {
    const kind = reflection.kindOf(ReflectionKind.Constructor)
      ? 'constructor'
      : reflection.flags.isStatic
        ? 'static'
        : reflection.kindOf(ReflectionKind.Method)
          ? 'method'
          : 'property';
    return { name: reflection.name, kind, signature: signatureOf(reflection), doc: docOf(reflection) };
  };

  const symbols = (project.children ?? []).map((reflection): ReferenceSymbol => {
    const group = groupOf.get(reflection.kind);
    if (!group) throw new Error(`${reflection.name} is a ${ReflectionKind[reflection.kind]}, which has no page yet`);
    const text = signatureOf(reflection);
    return {
      name: reflection.name,
      group,
      signature: reflection.kindOf(ReflectionKind.ClassOrInterface) ? text.slice(0, text.indexOf('{')).trim() : text,
      doc: docOf(reflection),
      // An implicit constructor has no declaration.
      members: (reflection.children ?? []).filter(({ id }) => declarations.has(id)).map(member),
    };
  });
  return { language: 'typescript', package: packageName, symbols };
}
