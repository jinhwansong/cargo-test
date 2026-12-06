import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';

export interface ScannedPage {
  /** Absolute filesystem path to the HTML file. */
  absolutePath: string;
  /** POSIX-style relative path from the static output root (e.g. `docs/install/index.html`). */
  relativePath: string;
  /** Output-root-relative pathname (e.g. `/docs/install/`). */
  pathname: string;
  /** Public URL pathname including any `baseUrl` subpath (e.g. `/project/docs/install/`). */
  publicPathname: string;
  /** Full public URL when `baseUrl` is configured, otherwise `pathname`. */
  publicUrl: string;
}

export interface SiteScanResult {
  rootDir: string;
  pages: ScannedPage[];
  /** `undefined` when `robots.txt` does not exist; `""` when the file exists and is empty. */
  robotsTxt?: string;
  /** `undefined` when `llms.txt` does not exist; `""` when the file exists and is empty. */
  llmsTxt?: string;
}

/**
 * Converts a relative HTML file path under the static root into a public URL pathname.
 *
 * Examples:
 * - `index.html` -> `/`
 * - `docs/install/index.html` -> `/docs/install/`
 * - `guide.html` -> `/guide.html`
 * - `docs\\가이드 문서\\소개 페이지.html` -> `/docs/%EA%B0%80%EC%9D%B4%EB%93%9C%20%EB%AC%B8%EC%84%9C/%EC%86%8C%EA%B0%9C%20%ED%8E%98%EC%9D%B4%EC%A7%80.html`
 */
export function filePathToPathname(relativeFilePath: string): string {
  const posix = relativeFilePath.replaceAll('\\', '/').replace(/^\/+/, '');
  const segments = posix.split('/').filter((s) => s.length > 0);
  if (segments.length === 0) {
    return '/';
  }

  const last = segments[segments.length - 1];
  const isIndexHtml = last.toLowerCase() === 'index.html';

  if (isIndexHtml) {
    const dirSegments = segments.slice(0, -1).map(encodePathSegment);
    if (dirSegments.length === 0) {
      return '/';
    }
    return `/${dirSegments.join('/')}/`;
  }

  const encoded = segments.map(encodePathSegment);
  return `/${encoded.join('/')}`;
}

/**
 * Joins an optional `baseUrl` (`https://example.test/project/v1/../`) with a root-relative pathname
 * (`/docs/install/`) and serializes once via WHATWG `new URL(...)` so Node CLI and Rust receive
 * the exact same normalized URL and pathname.
 */
export function joinPublicUrl(baseUrl: string | undefined, pathname: string): string {
  const cleanPath = pathname.startsWith('/') ? pathname : `/${pathname}`;
  if (!baseUrl || !baseUrl.trim()) {
    return cleanPath;
  }
  const normalizedBase = new URL(baseUrl.trim());
  const basePath = normalizedBase.pathname.endsWith('/')
    ? normalizedBase.pathname
    : `${normalizedBase.pathname}/`;
  const relativeSubPath = cleanPath.replace(/^\/+/, '');
  return new URL(relativeSubPath, `${normalizedBase.origin}${basePath}`).href;
}

/** Extracts the pathname portion from a public URL (matching Rust's URL pathname extraction). */
export function extractPublicPathname(publicUrl: string, fallbackPathname: string): string {
  try {
    const parsed = new URL(publicUrl);
    return parsed.pathname || '/';
  } catch {
    return fallbackPathname;
  }
}

/** Normalizes any OS file path to deterministic POSIX forward slashes. */
export function toPosixPath(p: string): string {
  return p.split(sep).join('/').replaceAll('\\', '/');
}

/** Scans a local static HTML output directory (`dist/`, `out/`, etc.). */
export function scanStaticDirectory(rootDir: string, baseUrl?: string): SiteScanResult {
  if (!existsSync(rootDir)) {
    throw new Error(`Input directory does not exist: ${rootDir}`);
  }
  const rootStat = statSync(rootDir);
  if (!rootStat.isDirectory()) {
    throw new Error(`Input path is not a directory: ${rootDir}`);
  }

  const rawFiles: string[] = [];
  walkHtmlFiles(rootDir, rawFiles);

  const pages: ScannedPage[] = rawFiles
    .map((absPath) => {
      const relPosix = toPosixPath(relative(rootDir, absPath));
      const pathname = filePathToPathname(relPosix);
      const publicUrl = joinPublicUrl(baseUrl, pathname);
      const publicPathname = extractPublicPathname(publicUrl, pathname);
      return {
        absolutePath: absPath,
        relativePath: relPosix,
        pathname,
        publicPathname,
        publicUrl,
      };
    })
    .sort((a, b) => a.relativePath.localeCompare(b.relativePath, 'en'));

  const robotsTxt = readOptionalRootFile(join(rootDir, 'robots.txt'), 'robots.txt');
  const llmsTxt = readOptionalRootFile(join(rootDir, 'llms.txt'), 'llms.txt');

  return {
    rootDir,
    pages,
    robotsTxt,
    llmsTxt,
  };
}

/**
 * Reads an optional root-level text file (`robots.txt` or `llms.txt`).
 *
 * - Returns `undefined` ONLY when the file genuinely does not exist (`ENOENT`).
 * - Returns `""` when the file exists and is 0 bytes.
 * - Throws an input error if the path exists as a directory or fails to read (`EACCES`, `EISDIR`, etc.)
 *   so I/O errors are never silently swallowed as "file absent".
 */
function readOptionalRootFile(filePath: string, label: string): string | undefined {
  let st;
  try {
    st = statSync(filePath);
  } catch (err) {
    if (err && typeof err === 'object' && 'code' in err && err.code === 'ENOENT') {
      return undefined;
    }
    throw new Error(
      `Failed to inspect ${label} (${filePath}): ${err instanceof Error ? err.message : String(err)}`,
    );
  }

  if (!st.isFile()) {
    throw new Error(`Expected ${label} to be a regular file, but found a non-file entry at ${filePath}`);
  }

  try {
    return readFileSync(filePath, 'utf8');
  } catch (err) {
    throw new Error(
      `Failed to read ${label} (${filePath}): ${err instanceof Error ? err.message : String(err)}`,
    );
  }
}

function walkHtmlFiles(dir: string, out: string[]): void {
  const entries = readdirSync(dir, { withFileTypes: true }).sort((a, b) =>
    a.name.localeCompare(b.name, 'en'),
  );
  for (const entry of entries) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      walkHtmlFiles(full, out);
    } else if (entry.isFile()) {
      const lower = entry.name.toLowerCase();
      if (lower.endsWith('.html') || lower.endsWith('.htm')) {
        out.push(full);
      }
    }
  }
}

function encodePathSegment(seg: string): string {
  // Encode each segment per RFC 3986 while keeping already-valid unreserved chars intact.
  return encodeURIComponent(seg);
}
