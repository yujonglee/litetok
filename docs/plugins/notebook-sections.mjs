// Opt a cell into the Astro layout's menu with data-nav. A string gives the
// heading a shorter label while the cell's own id remains the permalink.
export const notebookSections = {
  name: 'notebook-sections',
  mdxJsxFlowElement(node, ctx) {
    const attribute = (name) => node.attributes.find((attr) => attr.type === 'mdxJsxAttribute' && attr.name === name);
    const nav = attribute('data-nav');
    if (!nav) return;

    const id = attribute('id')?.value;
    const heading = node.children.find((child) => child.type === 'heading');
    const label = nav.value ?? (heading && ctx.textContent(heading));
    if (typeof id !== 'string' || !id || typeof label !== 'string' || !label.trim()) {
      throw new Error('A data-nav cell needs a static id and a heading or short label.');
    }

    const { frontmatter } = ctx.data.astro;
    const sections = (frontmatter.sections ??= []);
    if (sections.some((section) => section.id === id)) throw new Error(`Duplicate notebook section #${id}`);
    sections.push({ id, label: label.trim() });
  },
};
