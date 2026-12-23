//! Offline Image to PDF converter.
//!
//! Images are decoded locally, EXIF orientation is applied, and each image is
//! placed on its own PDF page using the preferences saved in `settings.json`.
//! Nothing is uploaded; the original image files are only ever read.

use std::fs::File;
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use flate2::write::ZlibEncoder;
use flate2::Compression;
use image::codecs::jpeg::JpegEncoder;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, Stream};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::settings::ImageToPdfSettings;

const MM_TO_PT: f32 = 72.0 / 25.4;
const A4: (f32, f32) = (595.28, 841.89);
const A3: (f32, f32) = (841.89, 1190.55);
const LETTER: (f32, f32) = (612.0, 792.0);

static CONVERTING: AtomicBool = AtomicBool::new(false);

/// Keeps the global conversion lock while a conversion is running, even on
/// errors or panics.
struct ConversionGuard;

impl Drop for ConversionGuard {
    fn drop(&mut self) {
        CONVERTING.store(false, Ordering::SeqCst);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum PageSize {
    A4,
    A3,
    Letter,
    Original,
}

impl PageSize {
    fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "a3" => Self::A3,
            "letter" => Self::Letter,
            "original" | "original image size" => Self::Original,
            _ => Self::A4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum OrientationMode {
    Auto,
    Portrait,
    Landscape,
}

impl OrientationMode {
    fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "portrait" => Self::Portrait,
            "landscape" => Self::Landscape,
            _ => Self::Auto,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ImageFit {
    Contain,
    Cover,
    Stretch,
}

impl ImageFit {
    fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "cover" => Self::Cover,
            "stretch" => Self::Stretch,
            _ => Self::Contain,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Quality {
    High,
    Balanced,
    Smaller,
}

impl Quality {
    fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "balanced" => Self::Balanced,
            "smaller" | "smaller file" => Self::Smaller,
            _ => Self::High,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

#[derive(Clone, Debug, PartialEq)]
struct Placement {
    image: Rect,
    clip: Option<Rect>,
}

/// One image already encoded in the form it will be stored in the PDF.
struct PdfImage {
    width: u32,
    height: u32,
    filter: &'static str,
    data: Vec<u8>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageInfo {
    pub path: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub format: String,
}

#[derive(Clone, Serialize)]
pub struct InspectResult {
    pub images: Vec<ImageInfo>,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertResult {
    pub output_path: String,
    pub pages: usize,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    current: usize,
    total: usize,
    phase: &'static str,
    file: Option<String>,
}

fn supported_format(format: ImageFormat) -> bool {
    matches!(format, ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP | ImageFormat::Bmp)
}

fn format_label(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Jpeg => "jpeg",
        ImageFormat::Png => "png",
        ImageFormat::WebP => "webp",
        ImageFormat::Bmp => "bmp",
        _ => "unknown",
    }
}

fn orientation_swaps_dimensions(orientation: Orientation) -> bool {
    matches!(
        orientation,
        Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH
    )
}

fn open_reader(path: &Path) -> Result<ImageReader<BufReader<File>>, String> {
    let file = File::open(path).map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
    let reader = ImageReader::new(BufReader::new(file))
        .with_guessed_format()
        .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let format = reader.format().ok_or_else(|| {
        format!("Unsupported or unreadable image format: {}", path.display())
    })?;
    if !supported_format(format) {
        return Err(format!(
            "Unsupported image format ({}): {}",
            format_label(format),
            path.display()
        ));
    }
    Ok(reader)
}

/// Reads header information without decoding all pixels. Used for the image
/// list and thumbnails in the UI.
fn inspect_one(path: &Path) -> Result<ImageInfo, String> {
    if !path.is_file() {
        return Err(format!("Not a file: {}", path.display()));
    }
    let reader = open_reader(path)?;
    let format = reader.format().ok_or("Unsupported image format")?;
    let mut decoder = reader
        .into_decoder()
        .map_err(|e| format!("Unreadable image {}: {e}", path.display()))?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let (raw_w, raw_h) = decoder.dimensions();
    let (width, height) = if orientation_swaps_dimensions(orientation) {
        (raw_h, raw_w)
    } else {
        (raw_w, raw_h)
    };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());
    Ok(ImageInfo {
        path: path.to_string_lossy().to_string(),
        name,
        width,
        height,
        format: format_label(format).into(),
    })
}

/// Decodes and validates an image, applies EXIF orientation, and encodes it
/// for embedding in the PDF.
fn load_pdf_image(path: &Path, quality: Quality) -> Result<PdfImage, String> {
    if !path.is_file() {
        return Err(format!("Image not found: {}", path.display()));
    }
    let reader = open_reader(path)?;
    let format = reader.format().ok_or("Unsupported image format")?;
    let mut decoder = reader
        .into_decoder()
        .map_err(|e| format!("Unreadable image {}: {e}", path.display()))?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder)
        .map_err(|e| format!("Corrupted or unreadable image {}: {e}", path.display()))?;
    img.apply_orientation(orientation);

    // Plain RGB baseline JPEGs that need no rotation keep their original
    // compressed bytes in High quality mode, avoiding a second lossy encode.
    // CMYK, grayscale and progressive JPEGs are re-encoded as RGB instead so
    // the PDF's DeviceRGB image is always read the same way by viewers.
    if format == ImageFormat::Jpeg
        && orientation == Orientation::NoTransforms
        && quality == Quality::High
        && img.color() == image::ColorType::Rgb8
    {
        if let Ok(bytes) = std::fs::read(path) {
            if is_baseline_jpeg(&bytes) {
                return Ok(PdfImage {
                    width: img.width(),
                    height: img.height(),
                    filter: "DCTDecode",
                    data: bytes,
                });
            }
        }
    }

    let rgb = composite_on_white(img);
    let (width, height) = (rgb.width(), rgb.height());
    match quality {
        Quality::High => {
            if format == ImageFormat::Jpeg {
                encode_jpeg(rgb, 95)
            } else {
                encode_flate(rgb)
            }
        }
        Quality::Balanced => {
            if format == ImageFormat::Jpeg {
                encode_jpeg(rgb, 85)
            } else {
                encode_flate(rgb)
            }
        }
        Quality::Smaller => encode_jpeg(rgb, 75),
    }
    .map(|(filter, data)| PdfImage { width, height, filter, data })
}

/// True for a JPEG whose frame is baseline DCT (SOF0), the only JPEG variant
/// PDF's DCTDecode filter is required to support.
fn is_baseline_jpeg(bytes: &[u8]) -> bool {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return false;
    }
    let mut i = 2;
    while i + 3 < bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = bytes[i + 1];
        if marker == 0xFF {
            i += 1;
            continue;
        }
        // Standalone markers have no length field.
        if marker == 0xD8 || marker == 0xD9 || (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            i += 2;
            continue;
        }
        if marker == 0xDA {
            // Start of scan: no frame header appeared before it.
            return false;
        }
        let len = ((bytes[i + 2] as usize) << 8) | bytes[i + 3] as usize;
        if len < 2 {
            return false;
        }
        if marker == 0xC0 {
            return true;
        }
        if marker == 0xC1 || marker == 0xC2 || marker == 0xC3 || (0xC5..=0xC7).contains(&marker) || (0xC9..=0xCB).contains(&marker) || (0xCD..=0xCF).contains(&marker) {
            return false;
        }
        i += 2 + len;
    }
    false
}

/// Flattens any alpha channel onto a white background, since PDF pages are
/// white and the embedded XObjects are plain RGB.
fn composite_on_white(img: DynamicImage) -> image::RgbImage {
    if !img.color().has_alpha() {
        return img.into_rgb8();
    }
    let rgba = img.into_rgba8();
    let (w, h) = rgba.dimensions();
    let mut out = image::RgbImage::new(w, h);
    for (src, dst) in rgba.pixels().zip(out.pixels_mut()) {
        let a = src[3] as u32;
        let inv = 255 - a;
        dst[0] = ((src[0] as u32 * a + 255 * inv) / 255) as u8;
        dst[1] = ((src[1] as u32 * a + 255 * inv) / 255) as u8;
        dst[2] = ((src[2] as u32 * a + 255 * inv) / 255) as u8;
    }
    out
}

fn encode_jpeg(rgb: image::RgbImage, quality: u8) -> Result<(&'static str, Vec<u8>), String> {
    let mut bytes = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut bytes, quality);
    encoder
        .encode_image(&DynamicImage::ImageRgb8(rgb))
        .map_err(|e| format!("Could not encode image as JPEG: {e}"))?;
    Ok(("DCTDecode", bytes))
}

fn encode_flate(rgb: image::RgbImage) -> Result<(&'static str, Vec<u8>), String> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(rgb.as_raw())
        .map_err(|e| format!("Could not compress image: {e}"))?;
    let bytes = encoder
        .finish()
        .map_err(|e| format!("Could not compress image: {e}"))?;
    Ok(("FlateDecode", bytes))
}

fn base_page_size(page_size: PageSize, img_w: u32, img_h: u32) -> (f32, f32) {
    match page_size {
        PageSize::A4 => A4,
        PageSize::A3 => A3,
        PageSize::Letter => LETTER,
        // One image pixel maps to one PDF point.
        PageSize::Original => (img_w.max(1) as f32, img_h.max(1) as f32),
    }
}

/// Page dimensions in PDF points, applying orientation. Auto uses the image's
/// own aspect ratio for named page sizes.
fn page_dimensions(settings: &ImageToPdfSettings, img_w: u32, img_h: u32) -> (f32, f32) {
    let size = PageSize::parse(&settings.page_size);
    let mode = OrientationMode::parse(&settings.orientation);
    let (base_w, base_h) = base_page_size(size, img_w, img_h);
    let (short, long) = if base_w <= base_h { (base_w, base_h) } else { (base_h, base_w) };
    match mode {
        OrientationMode::Portrait => (short, long),
        OrientationMode::Landscape => (long, short),
        OrientationMode::Auto => match size {
            PageSize::Original => (base_w, base_h),
            _ if img_w > img_h => (long, short),
            _ => (short, long),
        },
    }
}

/// Margin in points, clamped so the content box always has a usable size.
fn effective_margin(margin_mm: u32, page_w: f32, page_h: f32) -> f32 {
    let wanted = margin_mm.min(200) as f32 * MM_TO_PT;
    wanted.min((page_w - 1.0).max(0.0) / 2.0).min((page_h - 1.0).max(0.0) / 2.0).max(0.0)
}

fn place_image(
    page_w: f32,
    page_h: f32,
    img_w: u32,
    img_h: u32,
    fit: ImageFit,
    margin_mm: u32,
) -> Placement {
    let margin = effective_margin(margin_mm, page_w, page_h);
    let cw = (page_w - margin * 2.0).max(1.0);
    let ch = (page_h - margin * 2.0).max(1.0);
    let (iw, ih) = (img_w.max(1) as f32, img_h.max(1) as f32);
    let content = Rect { x: margin, y: margin, w: cw, h: ch };
    match fit {
        ImageFit::Contain => {
            let scale = (cw / iw).min(ch / ih);
            let w = iw * scale;
            let h = ih * scale;
            Placement {
                image: Rect { x: margin + (cw - w) / 2.0, y: margin + (ch - h) / 2.0, w, h },
                clip: None,
            }
        }
        ImageFit::Cover => {
            let scale = (cw / iw).max(ch / ih);
            let w = iw * scale;
            let h = ih * scale;
            Placement {
                image: Rect { x: margin + (cw - w) / 2.0, y: margin + (ch - h) / 2.0, w, h },
                clip: Some(content),
            }
        }
        ImageFit::Stretch => Placement {
            image: content,
            clip: None,
        },
    }
}

fn build_pdf_document<F>(files: &[PathBuf], settings: &ImageToPdfSettings, mut on_progress: F) -> Result<(Document, usize), String>
where
    F: FnMut(usize, usize, &'static str, Option<String>) -> (),
{
    if files.is_empty() {
        return Err("No images selected".into());
    }
    let quality = Quality::parse(&settings.quality);
    let fit = ImageFit::parse(&settings.image_fit);
    let total = files.len();

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.try_new_object_id().map_err(|e| e.to_string())?;
    let mut page_ids: Vec<Object> = Vec::with_capacity(total);

    for (index, path) in files.iter().enumerate() {
        let display = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string());
        on_progress(index, total, "processing", Some(display));

        let image = load_pdf_image(path, quality)?;
        let (page_w, page_h) = page_dimensions(settings, image.width, image.height);
        let placement = place_image(page_w, page_h, image.width, image.height, fit, settings.margin);
        let image_name = format!("Im{}", index + 1);

        let image_id = doc
            .try_add_object(Stream::new(
                dictionary! {
                    "Type" => "XObject",
                    "Subtype" => "Image",
                    "Width" => image.width as i64,
                    "Height" => image.height as i64,
                    "ColorSpace" => "DeviceRGB",
                    "BitsPerComponent" => 8,
                    "Filter" => image.filter,
                },
                image.data,
            ))
            .map_err(|e| e.to_string())?;

        let mut operations = vec![Operation::new("q", vec![])];
        if let Some(clip) = &placement.clip {
            operations.push(Operation::new(
                "re",
                vec![clip.x.into(), clip.y.into(), clip.w.into(), clip.h.into()],
            ));
            operations.push(Operation::new("W", vec![]));
            operations.push(Operation::new("n", vec![]));
        }
        let r = &placement.image;
        operations.push(Operation::new(
            "cm",
            vec![r.w.into(), 0.into(), 0.into(), r.h.into(), r.x.into(), r.y.into()],
        ));
        operations.push(Operation::new("Do", vec![Object::Name(image_name.as_bytes().to_vec())]));
        operations.push(Operation::new("Q", vec![]));
        let content = Content { operations };
        let encoded = content.encode().map_err(|e| e.to_string())?;
        let content_id = doc
            .try_add_object(Stream::new(dictionary! {}, encoded).with_compression(true))
            .map_err(|e| e.to_string())?;

        let page_id = doc
            .try_add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![0.into(), 0.into(), page_w.into(), page_h.into()],
                "Resources" => dictionary! {
                    "XObject" => dictionary! { image_name => image_id },
                },
                "Contents" => content_id,
            })
            .map_err(|e| e.to_string())?;
        page_ids.push(page_id.into());
    }

    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => page_ids,
            "Count" => total as i64,
        }),
    );
    let catalog_id = doc
        .try_add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        })
        .map_err(|e| e.to_string())?;
    doc.trailer.set("Root", catalog_id);
    on_progress(total, total, "writing", None);
    Ok((doc, total))
}

/// Writes the PDF next to its destination first and then swaps it in, so a
/// failed write never leaves a truncated file behind.
fn save_pdf_safely(doc: &mut Document, output: &Path) -> Result<(), String> {
    if output.as_os_str().is_empty() {
        return Err("Output path is empty".into());
    }
    if output.is_dir() {
        return Err(format!("Output path is a folder: {}", output.display()));
    }
    let parent = match output.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    if !parent.is_dir() {
        return Err(format!("Output folder does not exist: {}", parent.display()));
    }
    let file_name = output
        .file_name()
        .ok_or_else(|| format!("Invalid output path: {}", output.display()))?
        .to_string_lossy();
    let tmp = parent.join(format!(".{file_name}.tmp"));
    if let Err(e) = doc.save(&tmp) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Could not write PDF: {e}"));
    }
    if output.exists() {
        if let Err(e) = std::fs::remove_file(output) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("Could not replace existing file: {e}"));
        }
    }
    if let Err(e) = std::fs::rename(&tmp, output) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Could not save PDF: {e}"));
    }
    Ok(())
}

fn export_pdf<F>(
    files: &[PathBuf],
    output: &Path,
    settings: &ImageToPdfSettings,
    on_progress: F,
) -> Result<ConvertResult, String>
where
    F: FnMut(usize, usize, &'static str, Option<String>) -> (),
{
    let (mut doc, pages) = build_pdf_document(files, settings, on_progress)?;
    save_pdf_safely(&mut doc, output)?;
    Ok(ConvertResult {
        output_path: output.to_string_lossy().to_string(),
        pages,
    })
}

/// Opens the Image to PDF page inside the dynamic island (open notch).
pub fn show_page(app: &AppHandle) {
    crate::show_page(app, "imagepdf");
}

#[tauri::command]
pub fn open_image_to_pdf(app: AppHandle) {
    show_page(&app);
}

/// Validates dropped/selected paths and allows local thumbnails for valid images.
#[tauri::command]
pub fn inspect_images(app: AppHandle, paths: Vec<String>) -> InspectResult {
    let scope = app.asset_protocol_scope();
    let mut images = Vec::new();
    let mut errors = Vec::new();
    for raw in paths {
        let path = PathBuf::from(&raw);
        match inspect_one(&path) {
            Ok(info) => {
                let _ = scope.allow_file(&path);
                images.push(info);
            }
            Err(e) => errors.push(e),
        }
    }
    InspectResult { images, errors }
}

/// Generates a PDF from the given images, one image per page.
///
/// Required because the operation can take a while for large images; it runs
/// on a blocking thread and reports progress via `image-pdf-progress`.
#[tauri::command]
pub async fn generate_image_pdf(
    app: AppHandle,
    files: Vec<String>,
    output_path: String,
    settings: ImageToPdfSettings,
) -> Result<ConvertResult, String> {
    if files.is_empty() {
        return Err("No images selected".into());
    }
    if output_path.trim().is_empty() {
        return Err("Output path is empty".into());
    }
    if CONVERTING.swap(true, Ordering::SeqCst) {
        return Err("A conversion is already running".into());
    }
    let _guard = ConversionGuard;

    let paths: Vec<PathBuf> = files.into_iter().map(PathBuf::from).collect();
    let output = PathBuf::from(output_path);
    let emitter = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        export_pdf(&paths, &output, &settings, |current, total, phase, file| {
            let _ = emitter.emit(
                "image-pdf-progress",
                Progress { current, total, phase, file },
            );
        })
    })
    .await
    .map_err(|e| format!("Conversion task failed: {e}"))?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};
    use lopdf::Object as PdfObject;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "notchy-image-pdf-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_png(path: &Path, w: u32, h: u32, color: [u8; 3]) {
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(w, h, Rgb(color));
        img.save(path).unwrap();
    }

    fn write_jpeg(path: &Path, w: u32, h: u32, color: [u8; 3]) {
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(w, h, Rgb(color));
        img.save(path).unwrap();
    }

    fn write_bmp(path: &Path, w: u32, h: u32, color: [u8; 3]) {
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(w, h, Rgb(color));
        img.save(path).unwrap();
    }

    fn write_webp(path: &Path, w: u32, h: u32, color: [u8; 3]) {
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_pixel(w, h, Rgb(color));
        let mut bytes = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
            .encode(img.as_raw(), w, h, image::ExtendedColorType::Rgb8)
            .unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn settings() -> ImageToPdfSettings {
        ImageToPdfSettings {
            margin: 10,
            ..Default::default()
        }
    }

    fn page_mediabox(doc: &Document, page_id: lopdf::ObjectId) -> (f32, f32) {
        let page = doc.get_dictionary(page_id).unwrap();
        let media = page.get(b"MediaBox").unwrap().as_array().unwrap();
        let w = match &media[2] {
            PdfObject::Real(v) => *v as f32,
            PdfObject::Integer(v) => *v as f32,
            _ => panic!("bad width"),
        };
        let h = match &media[3] {
            PdfObject::Real(v) => *v as f32,
            PdfObject::Integer(v) => *v as f32,
            _ => panic!("bad height"),
        };
        (w, h)
    }

    fn page_image_size(doc: &Document, page_id: lopdf::ObjectId) -> (i64, i64) {
        let page = doc.get_dictionary(page_id).unwrap();
        let resources = page.get(b"Resources").unwrap().as_dict().unwrap();
        let xobjects = resources.get(b"XObject").unwrap().as_dict().unwrap();
        // One image per page.
        let (_, obj) = xobjects.iter().next().unwrap();
        let image_id = obj.as_reference().unwrap();
        let stream = doc.get_object(image_id).unwrap().as_stream().unwrap();
        let width = stream.dict.get(b"Width").unwrap().as_i64().unwrap();
        let height = stream.dict.get(b"Height").unwrap().as_i64().unwrap();
        (width, height)
    }

    #[test]
    fn single_image_png_produces_one_page() {
        let dir = temp_dir("single");
        let img = dir.join("one.png");
        write_png(&img, 40, 20, [255, 0, 0]);
        let out = dir.join("out.pdf");
        let result = export_pdf(&[img], &out, &settings(), |_, _, _, _| {}).unwrap();
        assert_eq!(result.pages, 1);
        let doc = Document::load(&out).unwrap();
        let pages = doc.get_pages();
        assert_eq!(pages.len(), 1);
        assert_eq!(page_image_size(&doc, *pages.values().next().unwrap()), (40, 20));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn multiple_images_preserve_order() {
        let dir = temp_dir("multiple");
        let a = dir.join("a.png");
        let b = dir.join("b.png");
        write_png(&a, 30, 10, [255, 0, 0]);
        write_png(&b, 10, 30, [0, 255, 0]);
        let out = dir.join("out.pdf");
        let result = export_pdf(&[a, b], &out, &settings(), |_, _, _, _| {}).unwrap();
        assert_eq!(result.pages, 2);
        let doc = Document::load(&out).unwrap();
        let pages = doc.get_pages();
        let ids: Vec<_> = pages.values().copied().collect();
        assert_eq!(page_image_size(&doc, ids[0]), (30, 10));
        assert_eq!(page_image_size(&doc, ids[1]), (10, 30));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn supports_jpeg_and_bmp() {
        let dir = temp_dir("formats");
        let jpg = dir.join("a.jpg");
        let bmp = dir.join("b.bmp");
        write_jpeg(&jpg, 40, 20, [10, 20, 30]);
        write_bmp(&bmp, 20, 40, [40, 50, 60]);
        let out = dir.join("out.pdf");
        let result = export_pdf(&[jpg, bmp], &out, &settings(), |_, _, _, _| {}).unwrap();
        assert_eq!(result.pages, 2);
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn supports_webp() {
        let dir = temp_dir("webp");
        let webp = dir.join("picture.webp");
        write_webp(&webp, 36, 24, [20, 200, 120]);
        let info = inspect_one(&webp).unwrap();
        assert_eq!((info.width, info.height, info.format.as_str()), (36, 24, "webp"));
        let out = dir.join("out.pdf");
        let result = export_pdf(&[webp], &out, &settings(), |_, _, _, _| {}).unwrap();
        assert_eq!(result.pages, 1);
        let doc = Document::load(&out).unwrap();
        let page_id = *doc.get_pages().values().next().unwrap();
        assert_eq!(page_image_size(&doc, page_id), (36, 24));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn page_sizes_and_orientation() {
        let mut s = settings();
        // Auto follows the image orientation: a landscape image gets a landscape page.
        let (w, h) = page_dimensions(&s, 100, 50);
        assert!((w - A4.1).abs() < 0.01 && (h - A4.0).abs() < 0.01);
        let (w, h) = page_dimensions(&s, 50, 100);
        assert!((w - A4.0).abs() < 0.01 && (h - A4.1).abs() < 0.01);

        s.page_size = "A3".into();
        let (w, h) = page_dimensions(&s, 100, 50);
        assert!((w - A3.1).abs() < 0.01 && (h - A3.0).abs() < 0.01);
        s.page_size = "Letter".into();
        let (w, h) = page_dimensions(&s, 100, 50);
        assert!((w - LETTER.1).abs() < 0.01 && (h - LETTER.0).abs() < 0.01);
        s.page_size = "original".into();
        let (w, h) = page_dimensions(&s, 100, 50);
        assert_eq!((w, h), (100.0, 50.0));
        s.orientation = "portrait".into();
        let (w, h) = page_dimensions(&s, 100, 50);
        assert_eq!((w, h), (50.0, 100.0));
        s.orientation = "landscape".into();
        s.page_size = "A4".into();
        let (w, h) = page_dimensions(&s, 50, 100);
        assert!((w - A4.1).abs() < 0.01 && (h - A4.0).abs() < 0.01);
        s.orientation = "portrait".into();
        let (w, h) = page_dimensions(&s, 50, 100);
        assert!((w - A4.0).abs() < 0.01 && (h - A4.1).abs() < 0.01);
    }

    #[test]
    fn pdf_mediabox_reflects_selected_page_size_and_covers_clip() {
        let dir = temp_dir("mediabox");
        let img = dir.join("wide.png");
        write_png(&img, 200, 100, [0, 0, 255]);
        let mut s = settings();
        s.page_size = "A4".into();
        s.orientation = "portrait".into();
        s.image_fit = "cover".into();
        let out = dir.join("out.pdf");
        export_pdf(&[img.clone()], &out, &s, |_, _, _, _| {}).unwrap();
        let doc = Document::load(&out).unwrap();
        let page_id = *doc.get_pages().values().next().unwrap();
        let (w, h) = page_mediabox(&doc, page_id);
        assert!((w - A4.0).abs() < 0.01 && (h - A4.1).abs() < 0.01);

        // Cover mode must emit a clipping rectangle in the content stream.
        let page = doc.get_dictionary(page_id).unwrap();
        let content_id = page.get(b"Contents").unwrap().as_reference().unwrap();
        let content = doc.get_object(content_id).unwrap().as_stream().unwrap();
        let decoded = content.decompressed_content().unwrap();
        let text = String::from_utf8_lossy(&decoded);
        assert!(text.contains(" W") || text.contains("\nW"));
        assert!(text.contains("Do"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn scaling_modes_and_margins() {
        // A4 portrait, image 2:1 (landscape-ish) in 595.28 x 841.89 with 10 mm margin.
        let margin = 10.0 * MM_TO_PT;
        let cw = A4.0 - 2.0 * margin;
        let ch = A4.1 - 2.0 * margin;
        let contain = place_image(A4.0, A4.1, 200, 100, ImageFit::Contain, 10);
        assert!(contain.clip.is_none());
        let expected_w = cw;
        let expected_h = expected_w / 2.0;
        assert!((contain.image.w - expected_w).abs() < 0.01);
        assert!((contain.image.h - expected_h).abs() < 0.01);
        assert!((contain.image.x - margin).abs() < 0.01);
        assert!((contain.image.y - (margin + (ch - expected_h) / 2.0)).abs() < 0.01);

        let cover = place_image(A4.0, A4.1, 200, 100, ImageFit::Cover, 10);
        assert!(cover.clip.is_some());
        assert!((cover.image.h - ch).abs() < 0.01);
        assert!(cover.image.w > cw);

        let stretch = place_image(A4.0, A4.1, 200, 100, ImageFit::Stretch, 10);
        assert!(stretch.clip.is_none());
        assert!((stretch.image.w - cw).abs() < 0.01);
        assert!((stretch.image.h - ch).abs() < 0.01);

        let zero_margin = place_image(A4.0, A4.1, 200, 100, ImageFit::Contain, 0);
        assert!((zero_margin.image.x - 0.0).abs() < 0.01);
    }

    #[test]
    fn unsupported_format_is_rejected() {
        let dir = temp_dir("unsupported");
        let file = dir.join("note.txt");
        std::fs::write(&file, b"not an image").unwrap();
        let out = dir.join("out.pdf");
        let err = export_pdf(&[file], &out, &settings(), |_, _, _, _| {}).unwrap_err();
        assert!(err.contains("Unsupported"));
        assert!(!out.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn gif_format_is_rejected_even_with_image_extension() {
        let dir = temp_dir("gif");
        let file = dir.join("anim.gif");
        // Minimal GIF89a header; enough for format guessing.
        std::fs::write(&file, b"GIF89a\x01\x00\x01\x00\x00\x00\x00;").unwrap();
        let out = dir.join("out.pdf");
        let err = export_pdf(&[file], &out, &settings(), |_, _, _, _| {}).unwrap_err();
        assert!(err.contains("Unsupported image format"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupted_image_is_rejected() {
        let dir = temp_dir("corrupt");
        let file = dir.join("broken.png");
        std::fs::write(&file, b"\x89PNG\r\n\x1a\nthis is not a valid png").unwrap();
        let out = dir.join("out.pdf");
        let err = export_pdf(&[file], &out, &settings(), |_, _, _, _| {}).unwrap_err();
        assert!(err.contains("Corrupted") || err.contains("Unreadable") || err.contains("Could not"));
        assert!(!out.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn empty_selection_is_rejected() {
        let dir = temp_dir("empty");
        let out = dir.join("out.pdf");
        let err = export_pdf(&[], &out, &settings(), |_, _, _, _| {}).unwrap_err();
        assert!(err.contains("No images"));
        assert!(!out.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn invalid_output_path_is_rejected() {
        let dir = temp_dir("badout");
        let img = dir.join("one.png");
        write_png(&img, 10, 10, [1, 2, 3]);
        let missing = dir.join("missing-folder").join("out.pdf");
        let err = export_pdf(std::slice::from_ref(&img), &missing, &settings(), |_, _, _, _| {}).unwrap_err();
        assert!(err.contains("Output folder does not exist"));
        let dir_as_output = export_pdf(std::slice::from_ref(&img), &dir, &settings(), |_, _, _, _| {}).unwrap_err();
        assert!(dir_as_output.contains("folder"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn inspect_returns_dimensions_and_errors() {
        let dir = temp_dir("inspect");
        let good = dir.join("good.png");
        write_png(&good, 64, 32, [0, 128, 255]);
        let bad = dir.join("bad.txt");
        std::fs::write(&bad, b"hello").unwrap();
        let one = inspect_one(&good).unwrap();
        assert_eq!((one.width, one.height, one.format.as_str()), (64, 32, "png"));
        assert!(inspect_one(&bad).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn original_files_are_not_modified() {
        let dir = temp_dir("readonly");
        let img = dir.join("one.png");
        write_png(&img, 12, 8, [9, 8, 7]);
        let before = std::fs::read(&img).unwrap();
        let out = dir.join("out.pdf");
        export_pdf(&[img.clone()], &out, &settings(), |_, _, _, _| {}).unwrap();
        assert_eq!(std::fs::read(&img).unwrap(), before);
        // No temporary files are left behind.
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .filter(|n| n.contains(".tmp"))
            .collect();
        assert!(leftovers.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Inserts an APP1 Exif segment with just an Orientation tag into a JPEG.
    fn inject_exif_orientation(jpeg: &[u8], orientation: u16) -> Vec<u8> {
        let mut tiff = Vec::new();
        tiff.extend_from_slice(b"II");
        tiff.extend_from_slice(&42u16.to_le_bytes());
        tiff.extend_from_slice(&8u32.to_le_bytes());
        tiff.extend_from_slice(&1u16.to_le_bytes());
        tiff.extend_from_slice(&0x0112u16.to_le_bytes());
        tiff.extend_from_slice(&3u16.to_le_bytes());
        tiff.extend_from_slice(&1u32.to_le_bytes());
        tiff.extend_from_slice(&orientation.to_le_bytes());
        tiff.extend_from_slice(&[0, 0]);
        tiff.extend_from_slice(&0u32.to_le_bytes());

        let mut payload = b"Exif\0\0".to_vec();
        payload.extend_from_slice(&tiff);
        let mut out = Vec::new();
        out.extend_from_slice(&jpeg[..2]);
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(&payload);
        out.extend_from_slice(&jpeg[2..]);
        out
    }

    fn page_image_info(doc: &Document, page_id: lopdf::ObjectId) -> (Vec<u8>, i64, i64) {
        let page = doc.get_dictionary(page_id).unwrap();
        let resources = page.get(b"Resources").unwrap().as_dict().unwrap();
        let xobjects = resources.get(b"XObject").unwrap().as_dict().unwrap();
        let (_, obj) = xobjects.iter().next().unwrap();
        let stream = doc
            .get_object(obj.as_reference().unwrap())
            .unwrap()
            .as_stream()
            .unwrap();
        let w = stream.dict.get(b"Width").unwrap().as_i64().unwrap();
        let h = stream.dict.get(b"Height").unwrap().as_i64().unwrap();
        (stream.content.clone(), w, h)
    }

    #[test]
    fn exif_orientation_is_reported_and_baked_into_the_pdf() {
        let dir = temp_dir("exif");
        // Left half red, right half blue, stored as a 40x20 landscape image.
        let mut img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_pixel(40, 20, Rgb([255, 0, 0]));
        for y in 0..20 {
            for x in 20..40 {
                img.put_pixel(x, y, Rgb([0, 0, 255]));
            }
        }
        let plain = dir.join("plain.jpg");
        img.save(&plain).unwrap();
        let with_exif = dir.join("rotated.jpg");
        let bytes = std::fs::read(&plain).unwrap();
        std::fs::write(&with_exif, inject_exif_orientation(&bytes, 6)).unwrap();

        let info = inspect_one(&with_exif).unwrap();
        assert_eq!((info.width, info.height), (20, 40), "orientation 6 swaps width and height");

        let out = dir.join("out.pdf");
        let mut s = settings();
        s.orientation = "portrait".into();
        export_pdf(&[with_exif], &out, &s, |_, _, _, _| {}).unwrap();
        let doc = Document::load(&out).unwrap();
        let page_id = *doc.get_pages().values().next().unwrap();
        let (content, w, h) = page_image_info(&doc, page_id);
        assert_eq!((w, h), (20, 40));
        let decoded = image::load_from_memory_with_format(&content, ImageFormat::Jpeg).unwrap().to_rgb8();
        assert_eq!(decoded.dimensions(), (20, 40));
        // After rotating 90 degrees clockwise the red left half is on top.
        let top = decoded.get_pixel(10, 8);
        let bottom = decoded.get_pixel(10, 32);
        assert!(top[0] > 180 && top[2] < 80, "top should be red, got {top:?}");
        assert!(bottom[2] > 180 && bottom[0] < 80, "bottom should be blue, got {bottom:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn baseline_jpeg_keeps_original_bytes_in_high_quality() {
        let dir = temp_dir("baseline");
        let jpg = dir.join("plain.jpg");
        write_jpeg(&jpg, 24, 16, [30, 140, 220]);
        let bytes = std::fs::read(&jpg).unwrap();
        assert!(is_baseline_jpeg(&bytes));
        let image = load_pdf_image(&jpg, Quality::High).unwrap();
        assert_eq!(image.filter, "DCTDecode");
        assert_eq!(image.data, bytes);
        assert_eq!((image.width, image.height), (24, 16));

        let balanced = load_pdf_image(&jpg, Quality::Balanced).unwrap();
        assert_eq!(balanced.filter, "DCTDecode");
        assert_ne!(balanced.data, bytes);

        // A truncated file is not treated as a baseline JPEG.
        assert!(!is_baseline_jpeg(&bytes[..2]));
        assert!(!is_baseline_jpeg(b"not a jpeg"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn png_alpha_is_flattened_on_white() {
        let dir = temp_dir("alpha");
        let png = dir.join("transparent.png");
        let mut img = image::RgbaImage::new(8, 8);
        for px in img.pixels_mut() {
            *px = image::Rgba([0, 0, 0, 0]);
        }
        img.save(&png).unwrap();
        let encoded = load_pdf_image(&png, Quality::High).unwrap();
        assert_eq!(encoded.filter, "FlateDecode");
        let mut decoder = flate2::read::ZlibDecoder::new(encoded.data.as_slice());
        let mut raw = Vec::new();
        std::io::Read::read_to_end(&mut decoder, &mut raw).unwrap();
        assert_eq!(raw.len(), 8 * 8 * 3);
        assert!(raw.iter().all(|&b| b == 255), "transparent pixels become white");
        let _ = std::fs::remove_dir_all(dir);
    }
}
