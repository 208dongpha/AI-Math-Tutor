// @vitest-environment node

import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";

import { createServer, type ViteDevServer } from "vite";
import { afterEach, describe, expect, it } from "vitest";

const projectRoot = process.cwd();
const targetProbe = resolve(
  projectRoot,
  "target",
  "vite-watch-probe",
  "generated.dll",
);
const rustTargetProbe = resolve(
  projectRoot,
  "src-tauri",
  "target",
  "vite-watch-probe",
  "generated.dll",
);
const frontendProbe = resolve(projectRoot, "src", "__vite_watch_probe__.ts");

let server: ViteDevServer | undefined;

function normalize(path: string): string {
  return path.replaceAll("\\", "/");
}

function watchedPaths(devServer: ViteDevServer): string[] {
  const watched = devServer.watcher.getWatched();
  return Object.entries(watched).flatMap(([directory, files]) =>
    [directory, ...files.map((file) => resolve(directory, file))].map(normalize),
  );
}

async function waitFor(
  predicate: () => boolean,
  timeoutMs = 8_000,
): Promise<boolean> {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    if (predicate()) {
      return true;
    }
    await new Promise((resolveTick) => setTimeout(resolveTick, 50));
  }
  return predicate();
}

function waitForChange(
  devServer: ViteDevServer,
  suffix: string,
  timeoutMs = 8_000,
) {
  return new Promise<boolean>((resolveChange) => {
    const onChange = (changed: string) => {
      if (normalize(changed).endsWith(suffix)) {
        clearTimeout(timer);
        devServer.watcher.off("change", onChange);
        resolveChange(true);
      }
    };
    const timer = setTimeout(() => {
      devServer.watcher.off("change", onChange);
      resolveChange(false);
    }, timeoutMs);
    devServer.watcher.on("change", onChange);
  });
}

afterEach(async () => {
  await server?.close();
  server = undefined;
  rmSync(dirname(targetProbe), { recursive: true, force: true });
  rmSync(dirname(rustTargetProbe), { recursive: true, force: true });
  rmSync(frontendProbe, { force: true });
});

describe("Vite watcher boundaries", () => {
  it(
    "ignores generated Rust target trees while keeping frontend HMR",
    async () => {
      mkdirSync(dirname(targetProbe), { recursive: true });
      mkdirSync(dirname(rustTargetProbe), { recursive: true });
      writeFileSync(targetProbe, "generated dll placeholder");
      writeFileSync(rustTargetProbe, "generated dll placeholder");
      writeFileSync(frontendProbe, "export const probe = 1;\n");

      const devServer = await createServer({
        configFile: resolve(projectRoot, "vite.config.ts"),
        server: {
          host: "127.0.0.1",
          port: 0,
          strictPort: false,
        },
      });
      server = devServer;

      await devServer.listen();
      await devServer.transformRequest("/src/__vite_watch_probe__.ts");

      // Match Vite module registration: explicitly add all synthetic files so
      // the test exercises the real ignored rules instead of relying on a full
      // workspace traversal.
      devServer.watcher.add([frontendProbe, targetProbe, rustTargetProbe]);

      const frontendIsWatched = () =>
        watchedPaths(devServer).some((path) =>
          path.endsWith("/src/__vite_watch_probe__.ts"),
        );
      const targetIsWatched = () =>
        watchedPaths(devServer).some(
          (path) =>
            path.includes("/target/vite-watch-probe") ||
            path.includes("/src-tauri/target/vite-watch-probe"),
        );

      expect(
        await waitFor(frontendIsWatched),
        "frontend probe should become watched",
      ).toBe(true);

      // Give chokidar a bounded opportunity to process the explicit target
      // additions. The assertion then checks that they never became watched.
      await waitFor(targetIsWatched, 500);
      expect(
        targetIsWatched(),
        "generated target trees must not be registered by the watcher",
      ).toBe(false);

      const changed = waitForChange(devServer, "__vite_watch_probe__.ts");
      writeFileSync(frontendProbe, "export const probe = 2;\n");
      expect(await changed, "frontend change should be observed").toBe(true);
    },
    30_000,
  );
});
