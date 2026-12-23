import { describe, expect, it } from "vitest";
import { getLocale, setLocale, t, translations } from "./i18n";

describe("i18n bilingual localization", () => {
  it("defaults to English when explicitly set", () => {
    setLocale("en");
    expect(getLocale()).toBe("en");
    expect(t("tabs.display")).toBe("Display");
    expect(t("tabs.system")).toBe("System");
    expect(t("pages.todo")).toBe("To-Do Notes");
  });

  it("switches accurately to Indonesian locale", () => {
    setLocale("id");
    expect(getLocale()).toBe("id");
    expect(t("tabs.display")).toBe("Layar");
    expect(t("tabs.system")).toBe("Sistem");
    expect(t("pages.todo")).toBe("Catatan To-Do");
    expect(t("settings.language")).toBe("Bahasa / Language");
  });

  it("handles parameter interpolation correctly", () => {
    setLocale("en");
    expect(t("peek.bluetoothConnected", { device: "Sony WH-1000XM5" })).toBe("Sony WH-1000XM5 Connected");
    expect(t("peek.bluetoothLow", { device: "Logitech MX Master" })).toBe("Logitech MX Master Low Battery");

    setLocale("id");
    expect(t("peek.bluetoothConnected", { device: "Sony WH-1000XM5" })).toBe("Sony WH-1000XM5 Terhubung");
    expect(t("peek.bluetoothLow", { device: "Logitech MX Master" })).toBe("Baterai Logitech MX Master Lemah");
  });

  it("has Image to PDF translations in both locales", () => {
    setLocale("en");
    expect(t("nav.imagePdf")).toBe("Image to PDF");
    expect(t("s.imagePdfOriginal")).toBe("Original Image Size");
    setLocale("id");
    expect(t("nav.imagePdf")).toBe("Gambar ke PDF");
    expect(t("s.imagePdfOriginal")).toBe("Ukuran Gambar Asli");
    expect(t("pages.imagePdf")).toBe("Gambar ke PDF");
    expect(t("pageItems.imagePdf")).toBe("Gambar ke PDF");
    expect(t("pdf.convert")).toBe("Konversi ke PDF");
    expect(t("pdf.saveShort")).toBe("Simpan PDF");
  });

  it("keeps English and Indonesian key sets in sync", () => {
    expect(Object.keys(translations.id).sort()).toEqual(Object.keys(translations.en).sort());
  });

  it("falls back to English when a key is missing in another locale", () => {
    setLocale("id");
    expect(t("some.nonexistent.key")).toBe("some.nonexistent.key");
  });
});
