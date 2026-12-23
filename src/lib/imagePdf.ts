// Pure helpers for the offline Image to PDF window.
// Kept free of Tauri imports so they can be unit tested with vitest.

export type ImageToPdfSettings = {
  pageSize: string;
  orientation: string;
  imageFit: string;
  margin: number;
  quality: string;
  filenameFormat: string;
  customFilename: string;
};

export type ImageInfo = {
  path: string;
  name: string;
  width: number;
  height: number;
  format: string;
};

export const PAGE_SIZES = ["A4", "A3", "Letter", "original"] as const;
export const ORIENTATIONS = ["auto", "portrait", "landscape"] as const;
export const IMAGE_FITS = ["contain", "cover", "stretch"] as const;
export const QUALITIES = ["high", "balanced", "smaller"] as const;
export const FILENAME_FORMATS = ["original", "custom"] as const;
export const MARGINS = [0, 5, 10, 20] as const;

export const IMAGE_PDF_DEFAULTS: ImageToPdfSettings = {
  pageSize: "A4",
  orientation: "auto",
  imageFit: "contain",
  margin: 10,
  quality: "high",
  filenameFormat: "original",
  customFilename: "images",
};

function pick<T extends string>(value: unknown, allowed: readonly T[], fallback: T): T {
  return typeof value === "string" && (allowed as readonly string[]).includes(value) ? (value as T) : fallback;
}

/** Fills in defaults for missing or unknown values, so old `settings.json`
 *  files and hand-edited values never break the UI. */
export function normalizeImagePdfSettings(raw?: Partial<ImageToPdfSettings> | null): ImageToPdfSettings {
  const margin =
    typeof raw?.margin === "number" && (MARGINS as readonly number[]).includes(raw.margin)
      ? raw.margin
      : IMAGE_PDF_DEFAULTS.margin;
  const custom = typeof raw?.customFilename === "string" ? raw.customFilename : IMAGE_PDF_DEFAULTS.customFilename;
  return {
    pageSize: pick(raw?.pageSize, PAGE_SIZES, IMAGE_PDF_DEFAULTS.pageSize),
    orientation: pick(raw?.orientation, ORIENTATIONS, IMAGE_PDF_DEFAULTS.orientation),
    imageFit: pick(raw?.imageFit, IMAGE_FITS, IMAGE_PDF_DEFAULTS.imageFit),
    margin,
    quality: pick(raw?.quality, QUALITIES, IMAGE_PDF_DEFAULTS.quality),
    filenameFormat: pick(raw?.filenameFormat, FILENAME_FORMATS, IMAGE_PDF_DEFAULTS.filenameFormat),
    customFilename: custom.trim() ? custom : IMAGE_PDF_DEFAULTS.customFilename,
  };
}

/** Adds newly dropped/selected images after the existing ones, skipping
 *  duplicates and anything already in the list while keeping order. */
export function appendImages(existing: ImageInfo[], incoming: ImageInfo[]): ImageInfo[] {
  const seen = new Set(existing.map((i) => pathKey(i.path)));
  const next = [...existing];
  for (const image of incoming) {
    const key = pathKey(image.path);
    if (seen.has(key)) continue;
    seen.add(key);
    next.push(image);
  }
  return next;
}

function pathKey(path: string): string {
  // Windows paths are case-insensitive; normalise separators too.
  return path.replaceAll("\\", "/").toLowerCase();
}

export function removeImage(images: ImageInfo[], path: string): ImageInfo[] {
  const key = pathKey(path);
  return images.filter((i) => pathKey(i.path) !== key);
}

/** Moves the item at `from` to index `to`, ignoring out-of-range moves. */
export function moveImage(images: ImageInfo[], from: number, to: number): ImageInfo[] {
  if (from === to || from < 0 || to < 0 || from >= images.length || to >= images.length) return images;
  const next = [...images];
  const [item] = next.splice(from, 1);
  next.splice(to, 0, item);
  return next;
}

/** Removes characters Windows does not allow in file names and trims dots
 *  and spaces from the ends. Returns the fallback when nothing is left. */
export function sanitizeFilename(name: string, fallback = "images"): string {
  const cleaned = name
    .replace(/[<>:"/\\|?*\u0000-\u001f]/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .replace(/[. ]+$/g, "")
    .trim();
  return cleaned || fallback;
}

export function stripExtension(name: string): string {
  const base = name.split(/[\\/]/).pop() ?? name;
  const dot = base.lastIndexOf(".");
  return dot > 0 ? base.slice(0, dot) : base;
}

/** Suggested file name (always ending in `.pdf`) for the native Save dialog. */
export function defaultPdfFilename(settings: ImageToPdfSettings, firstImageName?: string | null): string {
  if (settings.filenameFormat === "custom") {
    return `${sanitizeFilename(settings.customFilename)}.pdf`;
  }
  const original = firstImageName ? stripExtension(firstImageName) : "";
  return `${sanitizeFilename(original)}.pdf`;
}

export function ensurePdfExtension(path: string): string {
  return /\.pdf$/i.test(path) ? path : `${path}.pdf`;
}

export function progressPercent(progress: { current: number; total: number; phase: string } | null): number {
  if (!progress) return 0;
  if (progress.phase === "writing") return 100;
  return Math.min(100, Math.round(((progress.current + 1) / Math.max(1, progress.total)) * 100));
}

/** Maps an internal progress phase to a translation key. */
export function progressLabel(phase: string, name: string | null): { key: string; params?: Record<string, string> } | null {
  if (phase === "processing") return { key: "pdf.processing", params: { name: name ?? "" } };
  if (phase === "writing") return { key: "pdf.writing" };
  return null;
}
