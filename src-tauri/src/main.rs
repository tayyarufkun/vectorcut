// Prevents additional console window on Windows in release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai_lineart;
mod autocrop;
mod image_proc;
mod pdf;
mod tracer;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::fs;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter};
use tracer::{CornerType, TraceMode, TraceOptions};

#[derive(Debug, Deserialize)]
pub struct ConvertRequest {
    pub mode: Option<String>,
    pub corners: Option<String>,
    pub threshold: Option<u8>,
    pub autocrop: Option<bool>,
    pub add_frame: Option<bool>,
    pub use_ai: Option<bool>,
    pub only_outer: Option<bool>,
    pub contour_level: Option<u8>,
    pub base64: Option<String>,
    pub file_path: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ConvertResponse {
    pub success: bool,
    pub svg: String,
    pub width: usize,
    pub height: usize,
}

#[derive(Debug, Serialize)]
pub struct FilePickResponse {
    pub success: bool,
    pub cancelled: bool,
    pub file_path: Option<String>,
    pub file_name: Option<String>,
    pub is_pdf: bool,
    pub data_uri: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SaveResponse {
    pub success: bool,
    pub cancelled: bool,
    pub saved_path: Option<String>,
}

#[tauri::command]
fn convert_image(request: ConvertRequest) -> Result<ConvertResponse, String> {
    let mode = match request.mode.as_deref() {
        Some("outline") => TraceMode::Outline,
        _ => TraceMode::Centerline,
    };

    let corners = match request.corners.as_deref() {
        Some("smooth") => CornerType::Smooth,
        _ => CornerType::Sharp,
    };

    let threshold = request.threshold.unwrap_or(210);
    let should_autocrop = request.autocrop.unwrap_or(true);
    let add_frame = request.add_frame.unwrap_or(false);
    let use_ai = request.use_ai.unwrap_or(false);
    let only_outer = request.only_outer.unwrap_or(false);
    let contour_level = request
        .contour_level
        .unwrap_or(if only_outer { 0 } else { 100 })
        .min(100);

    // Baytları al
    let orig_bytes = if let Some(b64) = request.base64 {
        let clean_b64 = if let Some(idx) = b64.find(',') {
            &b64[idx + 1..]
        } else {
            &b64
        };
        BASE64
            .decode(clean_b64.trim())
            .map_err(|e| format!("Base64 decoding failed: {}", e))?
    } else if let Some(fp) = request.file_path {
        fs::read(&fp).map_err(|e| format!("File could not be read: {}", e))?
    } else {
        return Err("No image data provided".into());
    };

    // PDF Kontrolü
    if pdf::is_pdf(&orig_bytes) {
        if let Ok(svg) = pdf::parse_pdf_to_svg(&orig_bytes) {
            return Ok(ConvertResponse {
                success: true,
                svg,
                width: 800,
                height: 600,
            });
        }
    }

    // Dış silüet / kademeli mod için orijinal renkli/şeffaf görselden gerçek ön-plan maskesi çıkar
    let fg_mask = if contour_level < 100 {
        image_proc::extract_foreground_mask(&orig_bytes, threshold).ok()
    } else {
        None
    };

    // AI LineArt Ön İşleme (Eğer seçilmişse ve iç çizgilere ihtiyaç varsa)
    let detail_bytes = if use_ai && contour_level > 0 {
        match ai_lineart::run_ai_lineart(&orig_bytes) {
            Ok(processed_bytes) => processed_bytes,
            Err(_) => orig_bytes.clone(),
        }
    } else {
        orig_bytes
    };

    // 1. Görüntüyü ikili haritaya (Binary) dönüştür
    let binary = image_proc::process_to_binary(&detail_bytes, threshold)?;

    // Silüet kaynağı: ön-plan maskesi + ikili çizgilerin birleşimi (aynı boyuttaysa)
    let combined_silhouette_src = fg_mask.map(|mut fg| {
        if fg.width == binary.width && fg.height == binary.height {
            for i in 0..fg.data.len() {
                if binary.data[i] {
                    fg.data[i] = true;
                }
            }
        }
        fg
    });

    // 2. Otomatik Kırpma (Autocrop) — silüet maskesi ile ikili çizimi aynı dikdörtgene hizala
    let (processed_binary, processed_silhouette, (_x, _y, w, h)) = if should_autocrop {
        if contour_level == 0 {
            if let Some(ref sil_src) = combined_silhouette_src {
                let (cropped_sil, rect) = autocrop::autocrop(sil_src, 2);
                let cropped_bin = autocrop::crop_rect(&binary, rect);
                (cropped_bin, Some(cropped_sil), rect)
            } else {
                let (cropped_bin, rect) = autocrop::autocrop(&binary, 2);
                (cropped_bin, None, rect)
            }
        } else {
            let (cropped_bin, rect) = autocrop::autocrop(&binary, 2);
            let cropped_sil = combined_silhouette_src
                .as_ref()
                .map(|s| autocrop::crop_rect(s, rect));
            (cropped_bin, cropped_sil, rect)
        }
    } else {
        let w = binary.width;
        let h = binary.height;
        (binary, combined_silhouette_src, (0, 0, w, h))
    };

    // 3. Tek Hat (Centerline) veya Kontur (Outline) + Dıştan İçe Seviye Vektörleştirme
    let options = TraceOptions {
        mode,
        corners,
        add_frame,
        only_outer: contour_level == 0,
        contour_level,
    };

    let svg = tracer::trace_to_svg_with_silhouette(
        &processed_binary,
        processed_silhouette.as_ref(),
        &options,
    );

    Ok(ConvertResponse {
        success: true,
        svg,
        width: w,
        height: h,
    })
}

#[tauri::command]
fn get_ai_status() -> ai_lineart::ModelStatus {
    ai_lineart::check_model_status()
}

#[tauri::command]
fn get_ai_download_progress() -> f32 {
    ai_lineart::get_download_progress()
}

#[tauri::command]
async fn download_ai_model(app_handle: AppHandle) -> Result<ai_lineart::ModelStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let handle = app_handle.clone();
        let _ = ai_lineart::download_lineart_model(move |progress| {
            let _ = handle.emit("ai-model-download-progress", progress);
        });
        let status = ai_lineart::check_model_status();
        let _ = app_handle.emit("ai-model-download-complete", true);
        if status.installed {
            Ok(status)
        } else {
            Err("Model indirilemedi".to_string())
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn delete_ai_model() -> Result<(), String> {
    ai_lineart::remove_model()
}

#[tauri::command]
fn pick_file() -> Result<FilePickResponse, String> {
    let file = rfd::FileDialog::new()
        .add_filter("Drawings & Images", &["png", "jpg", "jpeg", "pdf", "PNG", "JPG", "JPEG", "PDF"])
        .set_title("Select Drawing or Image")
        .pick_file();

    if let Some(path) = file {
        let path_str = path.to_string_lossy().to_string();
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "drawing".into());

        let bytes = fs::read(&path).map_err(|e| format!("Could not read file: {}", e))?;
        let is_pdf = path_str.to_lowercase().ends_with(".pdf");

        let mime = if is_pdf {
            "application/pdf"
        } else if path_str.to_lowercase().ends_with(".png") {
            "image/png"
        } else {
            "image/jpeg"
        };

        let b64 = BASE64.encode(&bytes);
        let data_uri = format!("data:{};base64,{}", mime, b64);

        Ok(FilePickResponse {
            success: true,
            cancelled: false,
            file_path: Some(path_str),
            file_name: Some(file_name),
            is_pdf,
            data_uri: Some(data_uri),
        })
    } else {
        Ok(FilePickResponse {
            success: false,
            cancelled: true,
            file_path: None,
            file_name: None,
            is_pdf: false,
            data_uri: None,
        })
    }
}

#[tauri::command]
fn save_svg_dialog(
    svg_content: String,
    default_filename: Option<String>,
) -> Result<SaveResponse, String> {
    let def_name = default_filename.unwrap_or_else(|| "drawing_centerline.svg".into());
    let def_name = if !def_name.to_lowercase().ends_with(".svg") {
        format!("{}.svg", def_name)
    } else {
        def_name
    };

    let file = rfd::FileDialog::new()
        .add_filter("SVG Vector File", &["svg"])
        .set_file_name(&def_name)
        .set_title("Export SVG File")
        .save_file();

    if let Some(mut path) = file {
        if path.extension().is_none() {
            path.set_extension("svg");
        }
        fs::write(&path, svg_content.as_bytes())
            .map_err(|e| format!("Could not save file: {}", e))?;

        Ok(SaveResponse {
            success: true,
            cancelled: false,
            saved_path: Some(path.to_string_lossy().to_string()),
        })
    } else {
        Ok(SaveResponse {
            success: false,
            cancelled: true,
            saved_path: None,
        })
    }
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle();
            let pref_item = MenuItem::with_id(
                handle,
                "preferences",
                "Preferences...",
                true,
                Some("CmdOrCtrl+,"),
            )?;

            let app_submenu = Submenu::with_items(
                handle,
                "VectorCut",
                true,
                &[
                    &PredefinedMenuItem::about(handle, Some("About VectorCut Studio"), None)?,
                    &PredefinedMenuItem::separator(handle)?,
                    &pref_item,
                    &PredefinedMenuItem::separator(handle)?,
                    &PredefinedMenuItem::services(handle, None)?,
                    &PredefinedMenuItem::separator(handle)?,
                    &PredefinedMenuItem::hide(handle, None)?,
                    &PredefinedMenuItem::hide_others(handle, None)?,
                    &PredefinedMenuItem::show_all(handle, None)?,
                    &PredefinedMenuItem::separator(handle)?,
                    &PredefinedMenuItem::quit(handle, None)?,
                ],
            )?;

            let file_open = MenuItem::with_id(handle, "open", "Open Drawing...", true, Some("CmdOrCtrl+O"))?;
            let file_save = MenuItem::with_id(handle, "save", "Export SVG...", true, Some("CmdOrCtrl+S"))?;
            let file_submenu = Submenu::with_items(
                handle,
                "File",
                true,
                &[
                    &file_open,
                    &file_save,
                    &PredefinedMenuItem::separator(handle)?,
                    &PredefinedMenuItem::close_window(handle, None)?,
                ],
            )?;

            let edit_submenu = Submenu::with_items(
                handle,
                "Edit",
                true,
                &[
                    &PredefinedMenuItem::undo(handle, None)?,
                    &PredefinedMenuItem::redo(handle, None)?,
                    &PredefinedMenuItem::separator(handle)?,
                    &PredefinedMenuItem::cut(handle, None)?,
                    &PredefinedMenuItem::copy(handle, None)?,
                    &PredefinedMenuItem::paste(handle, None)?,
                    &PredefinedMenuItem::select_all(handle, None)?,
                ],
            )?;

            let view_submenu = Submenu::with_items(
                handle,
                "View",
                true,
                &[
                    &PredefinedMenuItem::fullscreen(handle, None)?,
                ],
            )?;

            let menu = Menu::with_items(handle, &[&app_submenu, &file_submenu, &edit_submenu, &view_submenu])?;
            app.set_menu(menu)?;

            app.on_menu_event(move |app_handle, event| {
                if event.id().as_ref() == "preferences" {
                    let _ = app_handle.emit("open-preferences", ());
                } else if event.id().as_ref() == "open" {
                    let _ = app_handle.emit("menu-open-file", ());
                } else if event.id().as_ref() == "save" {
                    let _ = app_handle.emit("menu-export-svg", ());
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            convert_image,
            get_ai_status,
            get_ai_download_progress,
            download_ai_model,
            delete_ai_model,
            pick_file,
            save_svg_dialog
        ])
        .run(tauri::generate_context!())
        .expect("Failed to run VectorCut Tauri application");
}
