// A data-nav cell starts a section. Its H3 and those in following prose
// cells are topics until the next section starts.
export const notebookSections = {
  name: 'notebook-sections',
  mdxJsxFlowElement(node, ctx) {
    const attribute = (name) => node.attributes.find((attr) => attr.type === 'mdxJsxAttribute' && attr.name === name);
    const nav = attribute('data-nav');
    if (!nav && node.name !== 'ProseCell') return;
    const { frontmatter } = ctx.data.astro;
    const sections = (frontmatter.sections ??= []);
    const id = attribute('id')?.value;
    const heading = (depth) => node.children.find((child) => child.type === 'heading' && child.depth === depth);
    if (nav) {
      const title = heading(2);
      const label = nav.value ?? (title && ctx.textContent(title));
      if (typeof id !== 'string' || !id || typeof label !== 'string' || !label.trim()) {
        throw new Error('A data-nav cell needs a static id and an H2 or short label.');
      }
      if (sections.some((section) => section.id === id)) throw new Error(`Duplicate notebook section #${id}`);
      sections.push({ id, label: label.trim(), topics: [] });
      // The cell already owns #size, #install, etc. Avoid duplicate Astro heading IDs.
      if (title) ctx.setProperty(title, 'data', { hProperties: { id: `${id}-heading` } });
    }

    const topic = heading(3);
    const section = sections.at(-1);
    if (!topic || !section) return;
    // Only a topic sharing its cell with a section needs a separate anchor.
    const topicId = nav ? attribute('data-topic')?.value : id;
    if (typeof topicId !== 'string' || !topicId) throw new Error('A notebook topic needs a static anchor.');
    if (nav) ctx.setProperty(topic, 'data', { hProperties: { id: topicId } });
    section.topics.push({ id: topicId, label: ctx.textContent(topic).trim() });
  },
};
