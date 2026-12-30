// Downloads the pinned source files of evaluation set v1
// (docs/rust-release-design.md, section 4.1). The download needs the owner's
// approval (Q3).
// Usage: node rust/oracle/eval/fetch.mjs <new empty folder outside the repository>
// Writes <folder>/<origin>/<path> and <folder>/fetched.json, which is
// sources.json with every size and SHA-256 filled in.
import { createHash } from "node:crypto";
import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  realpathSync,
  statSync,
  writeFileSync,
} from "node:fs";
import {
  basename,
  dirname,
  isAbsolute,
  join,
  relative,
  resolve,
} from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));

/** The nearest folder above this script that holds `.git`. */
function repositoryRoot() {
  for (let folder = here; ; folder = dirname(folder)) {
    if (existsSync(join(folder, ".git"))) return folder;
    if (dirname(folder) === folder) {
      throw new Error("cannot find the repository");
    }
  }
}

/** The real path of a path that need not exist yet. */
function realPath(path) {
  if (existsSync(path)) return realpathSync.native(path);
  const parent = dirname(path);
  return parent === path ? path : join(realPath(parent), basename(path));
}

/**
 * Whether `folder` or a folder above it is `root` under another name, such as a
 * loopback share or a substituted drive.
 */
function isUnder(folder, root) {
  const id = (path) => statSync(path, { bigint: true });
  const { dev, ino } = id(root);
  for (let path = folder; ; path = dirname(path)) {
    if (existsSync(path)) {
      const found = id(path);
      if (found.dev === dev && found.ino === ino) return true;
    }
    if (dirname(path) === path) return false;
  }
}

/** The folder to write into, or an error saying why it is refused. */
export function checkFolder(argument, root = repositoryRoot()) {
  if (!argument) {
    throw new Error("give a new empty folder outside the repository");
  }
  const folder = realPath(resolve(argument));
  const inside = relative(realPath(root), folder);
  const outside =
    isAbsolute(inside) || inside === ".." || /^\.\.[\\/]/.test(inside);
  // A network path can name the repository in ways that nothing here sees.
  if (folder.startsWith("\\\\")) {
    throw new Error("refused: the folder is on a network path");
  }
  if (!outside || isUnder(folder, root)) {
    throw new Error("refused: the folder is inside the repository");
  }
  if (existsSync(folder) && readdirSync(folder).length > 0) {
    throw new Error("refused: the folder is not empty");
  }
  return folder;
}

function checkSource({ origin, repo, commit, path, url }) {
  const parts = [origin, ...String(path).split("/")];
  if (parts.some((part) => !part || part === ".." || /[\\:]/.test(part))) {
    throw new Error(`bad path: ${origin}/${path}`);
  }
  if (url !== `https://raw.githubusercontent.com/${repo}/${commit}/${path}`) {
    throw new Error(`not the pinned address: ${url}`);
  }
}

async function download(url) {
  const response = await fetch(url, {
    redirect: "error",
    signal: AbortSignal.timeout(60_000),
  });
  if (!response.ok) throw new Error(`HTTP ${response.status}: ${url}`);
  return Buffer.from(await response.arrayBuffer());
}

/**
 * Fetches every source into `folder`, which `checkFolder` accepted. A size or
 * SHA-256 that `sources` states must match, or nothing more is written.
 */
export async function fetchSources(sources, folder, get = download) {
  sources.forEach(checkSource);
  const fetched = [];
  for (const source of sources) {
    const data = await get(source.url);
    const sha256 = createHash("sha256").update(data).digest("hex");
    const name = `${source.origin}/${source.path}`;
    if (source.bytes !== null && source.bytes !== data.length) {
      throw new Error(`${name}: ${data.length} bytes, not ${source.bytes}`);
    }
    if (source.sha256 !== null && source.sha256 !== sha256) {
      throw new Error(`${name}: SHA-256 is ${sha256}, not ${source.sha256}`);
    }
    const target = join(folder, source.origin, ...source.path.split("/"));
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, data, { flag: "wx" });
    fetched.push({ ...source, bytes: data.length, sha256 });
  }
  writeFileSync(
    join(folder, "fetched.json"),
    `${JSON.stringify(fetched, null, 2)}\n`,
  );
  return fetched;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    const args = process.argv.slice(2);
    const folder = checkFolder(args.length === 1 ? args[0] : undefined);
    const sources = JSON.parse(
      readFileSync(join(here, "sources.json"), "utf8"),
    );
    mkdirSync(folder, { recursive: true });
    const fetched = await fetchSources(sources, folder);
    console.log(`fetched ${fetched.length} files into ${folder}`);
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
