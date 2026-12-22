const SIGTERM = 15;

/** Asks the server to exit once its in-flight requests finish, and kills it if `deadline` settles first. */
export async function drain(
  container: Pick<Container, 'monitor' | 'signal' | 'destroy'>,
  deadline: Promise<unknown>,
): Promise<void> {
  // `monitor()` rejects on a non-zero exit, which still means the container stopped.
  const exited = container
    .monitor()
    .catch((error: unknown) => console.error(error))
    .then(() => true);
  container.signal(SIGTERM);
  // Not `container.running`: once this one exits, another request may already have started its replacement.
  if (!(await Promise.race([exited, deadline.then(() => false)]))) await container.destroy();
}
