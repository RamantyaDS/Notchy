// State and Tauri actions for the Image to PDF page in the dynamic island.
// Kept outside the component so selected images survive switching pages.
import { invoke } from "@tauri-apps/api/core";
import { downloadDir } from "@tauri-apps/api/path";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  IMAGE_PDF_DEFAULTS,
  appendImages,
  defaultPdfFilename,
  ensurePdfExtension,
  moveImage,
  normalizeImagePdfSettings,
  removeImage,
  type ImageInfo,
  type ImageToPdfSettings,
} from "./imagePdf";
import { t } from "./i18n";

export type ImagePdfProgress = { current: number; total: number; phase: string; file: string | null };
type InspectResult = { images: ImageInfo[]; errors: string[] };
type ConvertResult = { outputPath: string; pages: number };
type Saved = { outputPath: string; pages: number };

const IMAGE_EXTENSIONS = ["jpg", "jpeg", "png", "webp", "bmp"];

function errorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return String(e);
}

function pathKey(path: string): string {
  return path.replaceAll("\\", "/").toLowerCase();
}

export class ImagePdfStore {
  settings = $state<ImageToPdfSettings>({ ...IMAGE_PDF_DEFAULTS });
  images = $state<ImageInfo[]>([]);
  skipped = $state<string[]>([]);
  adding = $state(false);
  converting = $state(false);
  progress = $state<ImagePdfProgress | null>(null);
  error = $state("");
  saved = $state<Saved | null>(null);

  applySettings(raw?: Partial<ImageToPdfSettings> | null) {
    this.settings = normalizeImagePdfSettings(raw);
  }

  setProgress(progress: ImagePdfProgress | null) {
    if (this.converting) this.progress = progress;
  }

  async addPaths(paths: string[]) {
    if (!paths.length || this.converting) return;
    this.adding = true;
    this.error = "";
    this.saved = null;
    try {
      const result = await invoke<InspectResult>("inspect_images", { paths });
      this.images = appendImages(this.images, result.images);
      this.skipped = result.errors;
    } catch (e) {
      this.skipped = [errorText(e)];
    } finally {
      this.adding = false;
    }
  }

  async pickImages() {
    if (this.adding || this.converting) return;
    try {
      const picked = await open({
        title: t("pdf.add"),
        multiple: true,
        filters: [{ name: "Images", extensions: IMAGE_EXTENSIONS }],
      });
      const paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
      await this.addPaths(paths);
    } catch (e) {
      this.error = `${t("pdf.error")}: ${errorText(e)}`;
    }
  }

  removeAt(index: number) {
    if (this.converting) return;
    const target = this.images[index];
    if (!target) return;
    this.images = removeImage(this.images, target.path);
  }

  moveBy(index: number, delta: number) {
    if (this.converting) return;
    this.images = moveImage(this.images, index, index + delta);
  }

  reorder(from: number, to: number) {
    if (this.converting) return;
    this.images = moveImage(this.images, from, to);
  }

  clearAll() {
    if (this.converting) return;
    this.images = [];
    this.skipped = [];
    this.error = "";
    this.saved = null;
  }

  clearSkipped() {
    this.skipped = [];
  }

  async openSettings() {
    this.error = "";
    try {
      await invoke("open_settings", { section: "imagePdf" });
    } catch {
      this.error = t("pdf.openSettingsError");
    }
  }

  async convert() {
    if (!this.images.length || this.converting || this.adding) return;
    this.error = "";
    this.saved = null;
    const suggestedName = defaultPdfFilename(this.settings, this.images[0]?.name ?? null);
    let picked: string | null = null;
    try {
      let defaultPath = suggestedName;
      try {
        const dir = await downloadDir();
        if (dir) defaultPath = `${dir.replace(/[\\/]+$/, "")}\\${suggestedName}`;
      } catch {
        // Fall back to just the filename; the dialog remembers the last folder.
      }
      picked = await save({
        title: t("pdf.saveTitle"),
        defaultPath,
        filters: [{ name: "PDF Document", extensions: ["pdf"] }],
      });
    } catch (e) {
      this.error = `${t("pdf.saveError")}: ${errorText(e)}`;
      return;
    }
    if (!picked) return;
    const outputPath = ensurePdfExtension(picked);
    const outKey = pathKey(outputPath);
    if (this.images.some((i) => pathKey(i.path) === outKey)) {
      this.error = `${t("pdf.error")}: ${t("pdf.saveError")}`;
      return;
    }

    this.converting = true;
    this.progress = {
      current: 0,
      total: this.images.length,
      phase: "processing",
      file: this.images[0]?.name ?? null,
    };
    try {
      const result = await invoke<ConvertResult>("generate_image_pdf", {
        files: this.images.map((i) => i.path),
        outputPath,
        settings: { ...this.settings },
      });
      this.saved = { outputPath: result.outputPath, pages: result.pages };
    } catch (e) {
      this.error = `${t("pdf.error")}: ${errorText(e)}`;
    } finally {
      this.converting = false;
      this.progress = null;
    }
  }

  async showInFolder() {
    if (!this.saved) return;
    await invoke("reveal_path", { path: this.saved.outputPath }).catch(() => {});
  }
}
