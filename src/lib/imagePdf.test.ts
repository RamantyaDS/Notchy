import { describe, expect, it } from "vitest";
import {
  IMAGE_PDF_DEFAULTS,
  appendImages,
  defaultPdfFilename,
  ensurePdfExtension,
  moveImage,
  normalizeImagePdfSettings,
  progressPercent,
  removeImage,
  sanitizeFilename,
  stripExtension,
  type ImageInfo,
  type ImageToPdfSettings,
} from "./imagePdf";

const img = (path: string, name = path.split("/").pop() ?? path): ImageInfo => ({
  path,
  name,
  width: 100,
  height: 80,
  format: "png",
});

describe("image to PDF helpers", () => {
  it("has sensible defaults", () => {
    expect(IMAGE_PDF_DEFAULTS).toEqual({
      pageSize: "A4",
      orientation: "auto",
      imageFit: "contain",
      margin: 10,
      quality: "high",
      filenameFormat: "original",
      customFilename: "images",
    });
    expect(normalizeImagePdfSettings(undefined)).toEqual(IMAGE_PDF_DEFAULTS);
    expect(normalizeImagePdfSettings({})).toEqual(IMAGE_PDF_DEFAULTS);
  });

  it("fills missing fields and replaces invalid values", () => {
    expect(normalizeImagePdfSettings({ pageSize: "Letter", margin: 20 })).toMatchObject({
      pageSize: "Letter",
      orientation: "auto",
      imageFit: "contain",
      margin: 20,
      quality: "high",
    });
    expect(
      normalizeImagePdfSettings({
        pageSize: "B5",
        orientation: "sideways",
        imageFit: "zoom",
        margin: Number.NaN,
        quality: "ultra",
        filenameFormat: "random",
        customFilename: "   ",
      }),
    ).toEqual(IMAGE_PDF_DEFAULTS);
    expect(normalizeImagePdfSettings({ margin: 999 }).margin).toBe(10);
    expect(normalizeImagePdfSettings({ margin: -4 }).margin).toBe(10);
    expect(normalizeImagePdfSettings({ margin: 7.6 }).margin).toBe(10);
    expect(normalizeImagePdfSettings({ margin: 0 }).margin).toBe(0);
    expect(normalizeImagePdfSettings({ margin: 5 }).margin).toBe(5);
  });

  it("appends images in order and skips duplicates", () => {
    const a = img("C:/pics/a.png");
    const b = img("C:/pics/b.jpg");
    const c = img("C:/pics/c.webp");
    let list = appendImages([], [a, b]);
    list = appendImages(list, [b, c, img("c:\\PICS\\A.PNG", "A.PNG")]);
    expect(list.map((i) => i.name)).toEqual(["a.png", "b.jpg", "c.webp"]);
  });

  it("removes by path and keeps order", () => {
    const list = [img("C:/pics/a.png"), img("C:/pics/b.jpg"), img("C:/pics/c.webp")];
    expect(removeImage(list, "c:/pics/b.jpg").map((i) => i.name)).toEqual(["a.png", "c.webp"]);
    expect(removeImage(list, "C:/pics/missing.png")).toHaveLength(3);
  });

  it("moves items for page reordering", () => {
    const list = [img("C:/pics/a.png"), img("C:/pics/b.jpg"), img("C:/pics/c.webp")];
    expect(moveImage(list, 0, 2).map((i) => i.name)).toEqual(["b.jpg", "c.webp", "a.png"]);
    expect(moveImage(list, 2, 0).map((i) => i.name)).toEqual(["c.webp", "a.png", "b.jpg"]);
    expect(moveImage(list, 1, 1)).toBe(list);
    expect(moveImage(list, -1, 1)).toBe(list);
    expect(moveImage(list, 0, 9)).toBe(list);
  });

  it("builds the default filename from original or custom names", () => {
    const original: ImageToPdfSettings = { ...IMAGE_PDF_DEFAULTS };
    const custom: ImageToPdfSettings = { ...IMAGE_PDF_DEFAULTS, filenameFormat: "custom", customFilename: "Holiday 2026" };
    expect(defaultPdfFilename(original, "beach.photo.JPG")).toBe("beach.photo.pdf");
    expect(defaultPdfFilename(original, "noext")).toBe("noext.pdf");
    expect(defaultPdfFilename(original, null)).toBe("images.pdf");
    expect(defaultPdfFilename(custom, "beach.jpg")).toBe("Holiday 2026.pdf");
    expect(defaultPdfFilename({ ...custom, customFilename: "   " }, "beach.jpg")).toBe("images.pdf");
    expect(defaultPdfFilename({ ...custom, customFilename: 'a:b*c?"d' })).toBe("a b c d.pdf");
  });

  it("sanitizes filenames and extends with .pdf only once", () => {
    expect(sanitizeFilename("  report: final?. ")).toBe("report final");
    expect(sanitizeFilename("...")).toBe("images");
    expect(stripExtension("C:\\dir.x\\shot.final.png")).toBe("shot.final");
    expect(stripExtension(".hidden")).toBe(".hidden");
    expect(ensurePdfExtension("C:/out/doc")).toBe("C:/out/doc.pdf");
    expect(ensurePdfExtension("C:/out/doc.pdf")).toBe("C:/out/doc.pdf");
    expect(ensurePdfExtension("C:/out/doc.PDF")).toBe("C:/out/doc.PDF");
  });

  it("computes conversion progress percentages", () => {
    expect(progressPercent(null)).toBe(0);
    expect(progressPercent({ current: 0, total: 4, phase: "processing" })).toBe(25);
    expect(progressPercent({ current: 3, total: 4, phase: "processing" })).toBe(100);
    expect(progressPercent({ current: 1, total: 0, phase: "processing" })).toBe(100);
    expect(progressPercent({ current: 0, total: 4, phase: "writing" })).toBe(100);
  });
});
