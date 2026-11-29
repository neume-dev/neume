import { openRepository } from "./repository.js";

self.onmessage = async ({ data: { name, backend, project, expected, source, asset } }) => {
  try {
    const repository = await openRepository(name, backend);
    await repository.commit(project, expected, {
      source,
      assets: [{ name: "worker-asset", data: asset }],
    }, {
      afterBlobClosed(digest) {
        self.postMessage({ digest });
        return new Promise(() => {});
      },
    });
  } catch (error) {
    self.postMessage({ error: error.stack ?? String(error) });
  }
};
