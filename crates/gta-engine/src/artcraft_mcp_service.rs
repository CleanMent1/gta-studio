//! ArtCraft / PhotoCraft MCP integration service for `gta-engine` / `gta-mcp`.
//!
//! Connects `gta-studio-mcp` directly to the installed PhotoCraft (ArtCraft suite)
//! headless/bridge MCP server (`photocraft-cli mcp`) over synchronous JSON-RPC 2.0 stdio:
//! - Auto-detects `photocraft-cli.exe` and `photocraft.exe` / `artcraft.exe`
//! - Queries the full PhotoCraft Photoshop-grade command registry (`gta_txd_artcraft_commands`)
//! - Runs full TXD -> PNG -> PhotoCraft MCP (`doc_open` + `command_batch` + `doc_save`) -> TXD
//!   roundtrips in one atomic tool call (`gta_txd_artcraft_edit`), returning a multimodal
//!   Before/After comparison PNG and saving safely to ModLoader
//! - Runs multi-texture PhotoCraft MCP pipelines across an entire `.txd` (`gta_txd_artcraft_batch`)
//! - Provides bidirectional handoff (`gta_txd_artcraft_handoff`) for external PhotoCraft MCP
//!   or interactive GUI editing, including automatic `.pcraft`/`.psd` -> PNG conversion.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use image::{imageops::FilterType, Rgba, RgbaImage};
use rw_core::{
    codecs::{generate_mipmap_chain, load_external_image, rgba_has_transparency, ImportedImage},
    AddressingMode, Compression, FilterMode, MipLevel, PaletteType, Platform, RasterFormat,
    RwVersion, TexDictionary, Texture, TextureHeaderDebug,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::img_txd_service::{
    encode_rgba_png, load_txd_from_source, parse_compression_opt, save_txd_dict,
};
use crate::modloader::SaveTarget;
use crate::txd_studio_service::txd_contact_sheet;
use crate::workspace::EngineSession;

static RUN_COUNTER: AtomicU64 = AtomicU64::new(1);

// =========================================================================
// EXECUTABLE DETECTION & STAGING DIRECTORIES
// =========================================================================

fn sanitize_filename(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "texture".to_string()
    } else {
        cleaned
    }
}

/// Shared staging folder used by both GTA Studio GUI, GTA Studio MCP, and external PhotoCraft MCP.
pub fn artcraft_staging_root() -> PathBuf {
    std::env::temp_dir()
        .join("gta-studio-artcraft")
        .join("mcp-workspace")
}

/// Auto-detect `photocraft-cli.exe` (headless engine + MCP server from the ArtCraft / PhotoCraft suite).
pub fn find_photocraft_cli(custom_cli: Option<&str>) -> Option<PathBuf> {
    if let Some(c) = custom_cli.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(c);
        if p.is_file() {
            return Some(p);
        }
    }
    for env_key in ["PHOTOCRAFT_CLI_PATH", "ARTCRAFT_CLI_PATH"] {
        if let Ok(val) = std::env::var(env_key) {
            let p = PathBuf::from(val.trim());
            if p.is_file() {
                return Some(p);
            }
        }
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
    let pf86 =
        std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();

    let exe_name = if cfg!(windows) {
        "photocraft-cli.exe"
    } else {
        "photocraft-cli"
    };

    candidates.push(PathBuf::from(&pf).join("PhotoCraft").join(exe_name));
    candidates.push(PathBuf::from(&pf).join("ArtCraft").join(exe_name));
    if !local.is_empty() {
        candidates.push(
            PathBuf::from(&local)
                .join("Programs")
                .join("PhotoCraft")
                .join(exe_name),
        );
        candidates.push(PathBuf::from(&local).join("PhotoCraft").join(exe_name));
        candidates.push(PathBuf::from(&local).join("ArtCraft").join(exe_name));
    }
    candidates.push(PathBuf::from(&pf86).join("PhotoCraft").join(exe_name));

    if let Some(found) = candidates.into_iter().find(|p| p.is_file()) {
        return Some(found);
    }

    // Fallback: search PATH
    if let Ok(path_var) = std::env::var("PATH") {
        let sep = if cfg!(windows) { ';' } else { ':' };
        for dir in path_var.split(sep) {
            let p = PathBuf::from(dir).join(exe_name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// Auto-detect interactive GUI executable (`photocraft.exe` or `artcraft.exe`).
pub fn find_photocraft_gui(custom_gui: Option<&str>) -> Option<PathBuf> {
    if let Some(c) = custom_gui.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(c);
        if p.is_file() {
            return Some(p);
        }
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
    let pf86 =
        std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();

    candidates.push(PathBuf::from(&pf).join("PhotoCraft").join("photocraft.exe"));
    candidates.push(PathBuf::from(&pf).join("ArtCraft").join("artcraft.exe"));
    if !local.is_empty() {
        candidates.push(
            PathBuf::from(&local)
                .join("Programs")
                .join("PhotoCraft")
                .join("photocraft.exe"),
        );
        candidates.push(
            PathBuf::from(&local)
                .join("PhotoCraft")
                .join("photocraft.exe"),
        );
        candidates.push(PathBuf::from(&local).join("ArtCraft").join("artcraft.exe"));
    }
    candidates.push(
        PathBuf::from(&pf86)
            .join("PhotoCraft")
            .join("photocraft.exe"),
    );

    candidates.into_iter().find(|p| p.is_file())
}

// =========================================================================
// SYNCHRONOUS JSON-RPC 2.0 MCP CLIENT FOR PHOTOCRAFT-CLI MCP
// =========================================================================

pub struct PhotoCraftMcpClient {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
    pub server_info: Value,
}

impl PhotoCraftMcpClient {
    pub fn spawn(
        cli_path: &Path,
        read_root: &Path,
        write_root: &Path,
        bridge_addr: Option<&str>,
        control_token: Option<&str>,
    ) -> Result<Self, String> {
        let mut cmd = Command::new(cli_path);
        cmd.arg("mcp");
        if let Some(bridge) = bridge_addr.map(str::trim).filter(|s| !s.is_empty()) {
            cmd.arg("--bridge").arg(bridge);
            if let Some(tok) = control_token.map(str::trim).filter(|s| !s.is_empty()) {
                cmd.arg("--control-token").arg(tok);
            }
        }
        cmd.arg("--automation-read-root")
            .arg(read_root)
            .arg("--automation-write-root")
            .arg(write_root);

        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|e| {
            format!(
                "Falha ao iniciar servidor MCP do PhotoCraft ('{}'): {e}",
                cli_path.display()
            )
        })?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Falha ao abrir stdin do PhotoCraft MCP.".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Falha ao abrir stdout do PhotoCraft MCP.".to_string())?;

        let mut client = Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            next_id: 1,
            server_info: Value::Null,
        };

        let init_res = client.request(
            "initialize",
            json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "gta-studio-mcp", "version": "0.1.0" }
            }),
        )?;
        client.server_info = init_res
            .get("serverInfo")
            .cloned()
            .unwrap_or_else(|| json!({ "name": "photocraft" }));
        client.notify("notifications/initialized", None)?;
        Ok(client)
    }

    fn notify(&mut self, method: &str, params: Option<Value>) -> Result<(), String> {
        let msg = if let Some(p) = params {
            json!({ "jsonrpc": "2.0", "method": method, "params": p })
        } else {
            json!({ "jsonrpc": "2.0", "method": method })
        };
        let line = serde_json::to_string(&msg).map_err(|e| e.to_string())?;
        writeln!(self.stdin, "{line}")
            .and_then(|_| self.stdin.flush())
            .map_err(|e| format!("Falha ao enviar notificação ao PhotoCraft MCP: {e}"))
    }

    /// Sends one JSON-RPC request and blocks until the response with the matching `id` arrives.
    pub fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let msg = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });
        let line = serde_json::to_string(&msg).map_err(|e| e.to_string())?;
        writeln!(self.stdin, "{line}")
            .and_then(|_| self.stdin.flush())
            .map_err(|e| format!("Falha ao enviar '{method}' ao PhotoCraft MCP: {e}"))?;

        let mut buf = String::new();
        loop {
            buf.clear();
            let n = self
                .stdout
                .read_line(&mut buf)
                .map_err(|e| format!("Falha ao ler resposta do PhotoCraft MCP: {e}"))?;
            if n == 0 {
                return Err(format!(
                    "PhotoCraft MCP encerrou a conexão antes de responder '{method}'."
                ));
            }
            let trimmed = buf.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
                continue;
            };
            if val.get("id").and_then(|v| v.as_u64()) == Some(id) {
                if let Some(err) = val.get("error") {
                    let msg = err
                        .get("message")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Erro JSON-RPC no PhotoCraft MCP");
                    return Err(format!("PhotoCraft MCP erro em '{method}': {msg} ({err})"));
                }
                return Ok(val.get("result").cloned().unwrap_or(Value::Null));
            }
        }
    }

    /// Calls a PhotoCraft MCP tool and extracts its parsed JSON payload (or error message).
    pub fn call_tool(&mut self, name: &str, arguments: Value) -> Result<Value, String> {
        let res = self.request(
            "tools/call",
            json!({
                "name": name,
                "arguments": arguments
            }),
        )?;
        let is_err = res
            .get("isError")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let text = res
            .get("content")
            .and_then(|c| c.as_array())
            .and_then(|arr| {
                arr.iter()
                    .find_map(|item| item.get("text").and_then(|t| t.as_str()))
            })
            .unwrap_or("");
        if is_err {
            return Err(format!("PhotoCraft tool '{name}' falhou: {text}"));
        }
        if let Ok(parsed) = serde_json::from_str::<Value>(text) {
            Ok(parsed)
        } else {
            Ok(json!({ "text": text }))
        }
    }
}

impl Drop for PhotoCraftMcpClient {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

// =========================================================================
// IMAGE / POWER-OF-TWO / BEFORE-AFTER PREVIEW HELPERS
// =========================================================================

fn nearest_power_of_two(n: u32) -> u32 {
    if n <= 16 {
        return 16;
    }
    let clamped = n.min(2048);
    if clamped.is_power_of_two() {
        return clamped;
    }
    let next = clamped.next_power_of_two().min(2048);
    let prev = next / 2;
    if clamped - prev < next - clamped {
        prev.max(16)
    } else {
        next
    }
}

fn load_image_rgba_via_artcraft_if_needed(
    input_path: &Path,
    cli_path: Option<&Path>,
) -> Result<(u32, u32, Vec<u8>, bool), String> {
    let ext = input_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let needs_convert = matches!(
        ext.as_str(),
        "pcraft" | "psd" | "psb" | "exr" | "tif" | "tiff" | "webp" | "heic" | "avif"
    );

    let actual_path = if needs_convert {
        let cli = cli_path
            .map(PathBuf::from)
            .or_else(|| find_photocraft_cli(None))
            .ok_or_else(|| {
                format!(
                    "Arquivo '.{ext}' requer `photocraft-cli.exe` para converter em PNG antes de importar no TXD."
                )
            })?;
        let tmp_dir = artcraft_staging_root().join("convert_tmp");
        fs::create_dir_all(&tmp_dir)
            .map_err(|e| format!("Falha ao criar pasta temporária: {e}"))?;
        let seq = RUN_COUNTER.fetch_add(1, Ordering::Relaxed);
        let out_png = tmp_dir.join(format!("converted_{seq}.png"));
        let mut cmd = Command::new(&cli);
        cmd.arg("convert")
            .arg(input_path)
            .arg(&out_png)
            .arg("--format")
            .arg("png");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let status = cmd
            .output()
            .map_err(|e| format!("Falha ao executar photocraft-cli convert: {e}"))?;
        if !status.status.success() {
            let stderr = String::from_utf8_lossy(&status.stderr);
            return Err(format!(
                "photocraft-cli convert falhou para '{}': {stderr}",
                input_path.display()
            ));
        }
        out_png
    } else {
        input_path.to_path_buf()
    };

    let imported = load_external_image(&actual_path)
        .map_err(|e| format!("Falha ao carregar imagem '{}': {e}", actual_path.display()))?;
    if needs_convert {
        let _ = fs::remove_file(&actual_path);
    }

    match imported {
        ImportedImage::Rgba {
            width,
            height,
            rgba,
            ..
        } => Ok((width, height, rgba, needs_convert)),
        ImportedImage::Dds(dds) => {
            let (mw, mh, raw) = dds
                .mipmaps
                .into_iter()
                .next()
                .ok_or_else(|| "DDS vazio.".to_string())?;
            let rgba = if dds.compression != Compression::None {
                rw_core::codecs::decompress_dxt(&raw, mw, mh, dds.compression)
                    .map_err(|e| e.to_string())?
            } else {
                raw
            };
            Ok((mw, mh, rgba, false))
        }
    }
}

fn upsert_rgba_into_dict(
    dict: &mut TexDictionary,
    texture_name: &str,
    mut rgba: Vec<u8>,
    mut width: u32,
    mut height: u32,
    auto_power_of_two: bool,
    compression_override: Option<Compression>,
    gen_mipmaps: bool,
) -> Result<(u32, u32, bool, String, usize), String> {
    let mut snapped_pot = false;
    if auto_power_of_two && (!width.is_power_of_two() || !height.is_power_of_two()) {
        let nw = nearest_power_of_two(width);
        let nh = nearest_power_of_two(height);
        let img = RgbaImage::from_raw(width, height, rgba)
            .ok_or_else(|| format!("Buffer RGBA inválido ({width}x{height})."))?;
        let resized = image::imageops::resize(&img, nw, nh, FilterType::Lanczos3);
        rgba = resized.into_raw();
        width = nw;
        height = nh;
        snapped_pot = true;
    }

    let existing = dict
        .textures
        .iter()
        .position(|t| t.name.eq_ignore_ascii_case(texture_name));

    let (orig_name, mask_name, existing_comp) = if let Some(idx) = existing {
        let t = &dict.textures[idx];
        (t.name.clone(), t.mask_name.clone(), Some(t.compression))
    } else {
        (texture_name.to_string(), String::new(), None)
    };

    let detected_alpha = rgba_has_transparency(&rgba);
    let has_alpha = detected_alpha || !mask_name.is_empty();

    let final_comp = match compression_override {
        Some(c) => c,
        None => match existing_comp {
            Some(Compression::Dxt1) if has_alpha => Compression::Dxt5,
            Some(c) => c,
            None => {
                if has_alpha {
                    Compression::Dxt5
                } else {
                    Compression::Dxt1
                }
            }
        },
    };

    let effective_raster = if final_comp == Compression::None {
        if has_alpha {
            RasterFormat::C8888
        } else {
            RasterFormat::C888
        }
    } else if final_comp == Compression::Dxt1 && !has_alpha {
        RasterFormat::C565
    } else if final_comp == Compression::Dxt1 {
        RasterFormat::C1555
    } else {
        RasterFormat::C4444
    };

    let mipmaps: Vec<MipLevel> =
        if gen_mipmaps && width.is_power_of_two() && height.is_power_of_two() {
            generate_mipmap_chain(&rgba, width, height, None)
                .map_err(|e| format!("Falha ao gerar mipmaps: {e}"))?
                .into_iter()
                .map(|(w, h, r)| MipLevel {
                    width: w,
                    height: h,
                    rgba: r,
                })
                .collect()
        } else {
            vec![MipLevel {
                width,
                height,
                rgba,
            }]
        };
    let mip_count = mipmaps.len();
    let filter_mode = if mip_count > 1 {
        FilterMode::LinearMipLinear
    } else {
        FilterMode::Linear
    };
    let tex = Texture {
        name: orig_name,
        mask_name,
        platform: Platform::D3D9,
        rw_version: dict.rw_version,
        raster_format: effective_raster,
        depth: effective_raster.default_depth(),
        compression: final_comp,
        palette_type: PaletteType::None,
        has_alpha,
        filter_mode,
        u_addressing: AddressingMode::Wrap,
        v_addressing: AddressingMode::Wrap,
        auto_mipmaps: false,
        raster_type: 0x04,
        d3d9_flags: 0,
        d3d_format: 0,
        sky_mipmap_val: None,
        raw_extensions: Vec::new(),
        mipmaps,
        header_debug: TextureHeaderDebug::default(),
    };

    if let Some(idx) = existing {
        dict.textures[idx] = tex;
    } else {
        dict.textures.push(tex);
    }

    Ok((
        width,
        height,
        snapped_pot,
        format!("{final_comp:?}"),
        mip_count,
    ))
}

/// Composites a crisp side-by-side Before | After PNG for multimodal agent inspection.
fn build_before_after_png(
    before: Option<(&[u8], u32, u32)>,
    after: (&[u8], u32, u32),
) -> Result<Vec<u8>, String> {
    let max_side = 512u32;
    let fit = |rgba: &[u8], w: u32, h: u32| -> Result<RgbaImage, String> {
        let img = RgbaImage::from_raw(w, h, rgba.to_vec())
            .ok_or_else(|| format!("Buffer inválido {w}x{h}"))?;
        if w <= max_side && h <= max_side {
            return Ok(img);
        }
        let scale = (max_side as f32 / w.max(h) as f32).min(1.0);
        let nw = ((w as f32 * scale).round() as u32).max(1);
        let nh = ((h as f32 * scale).round() as u32).max(1);
        Ok(image::imageops::resize(&img, nw, nh, FilterType::Lanczos3))
    };

    let after_img = fit(after.0, after.1, after.2)?;
    let Some((b_rgba, bw, bh)) = before else {
        return encode_rgba_png(after_img.as_raw(), after_img.width(), after_img.height());
    };
    let before_img = fit(b_rgba, bw, bh)?;

    let pad = 12u32;
    let gap = 16u32;
    let total_w = pad * 2 + before_img.width() + gap + after_img.width();
    let total_h = pad * 2 + before_img.height().max(after_img.height());
    let mut canvas = RgbaImage::from_pixel(total_w, total_h, Rgba([22, 24, 30, 255]));

    // Draw subtle checkerboard behind both slots so alpha transparency is clearly visible
    let draw_slot = |canvas: &mut RgbaImage, ox: u32, oy: u32, src: &RgbaImage| {
        let (sw, sh) = src.dimensions();
        for y in 0..sh {
            for x in 0..sw {
                let checker = (((x / 8) + (y / 8)) % 2) == 0;
                let bg = if checker { 52u8 } else { 36u8 };
                let px = src.get_pixel(x, y);
                let a = px[3] as f32 / 255.0;
                let r = (px[0] as f32 * a + bg as f32 * (1.0 - a)).round() as u8;
                let g = (px[1] as f32 * a + bg as f32 * (1.0 - a)).round() as u8;
                let b = (px[2] as f32 * a + bg as f32 * (1.0 - a)).round() as u8;
                canvas.put_pixel(ox + x, oy + y, Rgba([r, g, b, 255]));
            }
        }
    };

    draw_slot(&mut canvas, pad, pad, &before_img);
    // Vertical emerald divider
    let div_x = pad + before_img.width() + gap / 2;
    for y in pad..(total_h - pad) {
        canvas.put_pixel(div_x, y, Rgba([52, 211, 153, 255]));
    }
    draw_slot(&mut canvas, pad + before_img.width() + gap, pad, &after_img);

    encode_rgba_png(canvas.as_raw(), canvas.width(), canvas.height())
}

// =========================================================================
// PUBLIC MCP SERVICE FUNCTIONS
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoCraftStepSpec {
    pub id: String,
    #[serde(default)]
    pub params: Option<Value>,
}

/// Step ids that place an image file as a new layer. PhotoCraft refuses its own `file.place*`
/// commands in automation (they read ambient paths); these are run through the capability-scoped
/// `doc_place` instead, after copying the image beneath the session's read root.
const PLACE_STEP_IDS: &[&str] = &["file.placeEmbedded", "file.placeLinked", "doc.place"];

/// Run steps in order: regular commands in `command_batch` runs, place steps through `doc_place`.
/// Returns `{ completed, failed, results }` like `command_batch`.
fn run_photocraft_steps(
    mcp: &mut PhotoCraftMcpClient,
    run_dir: &Path,
    steps: &[PhotoCraftStepSpec],
    stop_on_error: bool,
) -> Result<Value, String> {
    let mut completed = 0u64;
    let mut failed = 0u64;
    let mut results: Vec<Value> = Vec::new();
    let mut pending: Vec<Value> = Vec::new();
    let mut place_seq = 0usize;

    let flush = |mcp: &mut PhotoCraftMcpClient, pending: &mut Vec<Value>, completed: &mut u64, failed: &mut u64, results: &mut Vec<Value>| -> Result<bool, String> {
        if pending.is_empty() {
            return Ok(true);
        }
        let r = mcp.call_tool("command_batch", json!({ "steps": std::mem::take(pending), "stop_on_error": stop_on_error }))?;
        *completed += r["completed"].as_u64().unwrap_or(0);
        let f = r["failed"].as_u64().unwrap_or(0);
        *failed += f;
        results.extend(r["results"].as_array().cloned().unwrap_or_default());
        Ok(f == 0 || !stop_on_error)
    };

    for s in steps {
        if !PLACE_STEP_IDS.contains(&s.id.as_str()) {
            let mut m = serde_json::Map::new();
            m.insert("id".into(), json!(s.id));
            if let Some(p) = &s.params {
                m.insert("params".into(), p.clone());
            }
            pending.push(Value::Object(m));
            continue;
        }
        if !flush(mcp, &mut pending, &mut completed, &mut failed, &mut results)? {
            break;
        }
        let params = s.params.clone().unwrap_or(json!({}));
        let src = params["path"].as_str().map(PathBuf::from);
        let outcome: Result<Value, String> = (|| {
            let src = src.ok_or_else(|| format!("`{}` precisa de params.path (caminho da imagem)", s.id))?;
            if !src.is_file() {
                return Err(format!("imagem '{}' não existe", src.display()));
            }
            place_seq += 1;
            let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("png").to_ascii_lowercase();
            let rel = format!("place_{place_seq}.{ext}");
            fs::copy(&src, run_dir.join(&rel)).map_err(|e| format!("falha ao copiar '{}': {e}", src.display()))?;
            let mut args = json!({ "path": rel });
            for k in ["center", "scale", "fit"] {
                if let Some(v) = params.get(k) {
                    args[k] = v.clone();
                }
            }
            mcp.call_tool("doc_place", args)
        })();
        match outcome {
            Ok(v) => {
                completed += 1;
                results.push(json!({ "ok": true, "id": s.id, "result": v }));
            }
            Err(e) => {
                failed += 1;
                results.push(json!({ "ok": false, "id": s.id, "error": e }));
                if stop_on_error {
                    pending.clear();
                    break;
                }
            }
        }
    }
    flush(mcp, &mut pending, &mut completed, &mut failed, &mut results)?;
    Ok(json!({ "completed": completed, "failed": failed, "results": results }))
}

/// Error text listing failed steps of a `run_photocraft_steps` result, if any failed.
fn failed_steps_message(batch: &Value) -> Option<String> {
    if batch["failed"].as_u64().unwrap_or(0) == 0 {
        return None;
    }
    let msgs: Vec<String> = batch["results"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter(|(_, r)| r["ok"] == json!(false))
        .map(|(i, r)| format!("passo {}{}: {}", i + 1, r["id"].as_str().map(|s| format!(" ({s})")).unwrap_or_default(), r["error"].as_str().unwrap_or("erro")))
        .collect();
    Some(msgs.join("; "))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoCraftNewCanvasSpec {
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub background: Option<String>,
}

/// Detect PhotoCraft / ArtCraft CLI + GUI installation and probe its MCP server capabilities.
pub fn txd_artcraft_status(
    custom_cli: Option<&str>,
    bridge_addr: Option<&str>,
) -> Value {
    let cli = find_photocraft_cli(custom_cli);
    let gui = find_photocraft_gui(None);
    let staging = artcraft_staging_root();
    let _ = fs::create_dir_all(&staging);

    let mut mcp_probe = json!({ "connected": false });
    if let Some(ref cli_path) = cli {
        match PhotoCraftMcpClient::spawn(cli_path, &staging, &staging, bridge_addr, None) {
            Ok(mut client) => {
                let tools_count = client
                    .request("tools/list", json!({}))
                    .ok()
                    .and_then(|r| r.get("tools").and_then(|t| t.as_array()).map(|a| a.len()))
                    .unwrap_or(0);
                mcp_probe = json!({
                    "connected": true,
                    "server_info": client.server_info,
                    "mcp_tools_count": tools_count,
                    "mode": if bridge_addr.is_some() { "bridge" } else { "headless" }
                });
            }
            Err(err) => {
                mcp_probe = json!({
                    "connected": false,
                    "error": err
                });
            }
        }
    }

    let suggested_mcp_config = cli.as_ref().map(|p| {
        json!({
            "photocraft": {
                "command": p.display().to_string(),
                "args": [
                    "mcp",
                    "--automation-read-root", staging.display().to_string(),
                    "--automation-write-root", staging.display().to_string()
                ]
            }
        })
    });

    json!({
        "suite": "ArtCraft / PhotoCraft",
        "cli_found": cli.is_some(),
        "cli_path": cli.as_ref().map(|p| p.display().to_string()),
        "gui_found": gui.is_some(),
        "gui_path": gui.as_ref().map(|p| p.display().to_string()),
        "staging_dir": staging.display().to_string(),
        "mcp_probe": mcp_probe,
        "suggested_external_mcp_config": suggested_mcp_config
    })
}

/// Query PhotoCraft's live engine command registry (`photocraft-cli commands --json`) with optional filter.
pub fn txd_artcraft_commands(
    filter: Option<&str>,
    limit: usize,
    custom_cli: Option<&str>,
) -> Result<Value, String> {
    let cli = find_photocraft_cli(custom_cli).ok_or_else(|| {
        "PhotoCraft / ArtCraft CLI (`photocraft-cli.exe`) não encontrado. Instale o PhotoCraft (suíte ArtCraft) ou defina PHOTOCRAFT_CLI_PATH.".to_string()
    })?;

    let mut cmd = Command::new(&cli);
    cmd.arg("commands").arg("--json");
    if let Some(f) = filter.map(str::trim).filter(|s| !s.is_empty()) {
        cmd.arg("--filter").arg(f);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let out = cmd
        .output()
        .map_err(|e| format!("Falha ao consultar comandos do PhotoCraft: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("photocraft-cli commands falhou: {stderr}"));
    }

    let all: Vec<Value> = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("Saída JSON inválida de photocraft-cli commands: {e}"))?;
    let total = all.len();
    let cap = limit.clamp(1, 250);
    let items: Vec<Value> = all.into_iter().take(cap).collect();

    Ok(json!({
        "cli_path": cli.display().to_string(),
        "filter": filter,
        "total_matching": total,
        "returned": items.len(),
        "commands": items
    }))
}

/// Full end-to-end TXD texture editing through PhotoCraft's real MCP server (`photocraft-cli mcp`):
/// TXD -> PNG -> PhotoCraft MCP (`doc_open`/`doc_new` + `command_batch` + `doc_save`) -> TXD (ModLoader/Direct)
/// returning a multimodal Before/After PNG + full execution telemetry.
#[allow(clippy::too_many_arguments)]
pub fn txd_artcraft_edit(
    session: &EngineSession,
    txd_source: &str,
    texture_name: &str,
    steps: &[PhotoCraftStepSpec],
    stop_on_error: bool,
    create_if_missing: bool,
    new_canvas: Option<&PhotoCraftNewCanvasSpec>,
    save_project_path: Option<&Path>,
    bridge_addr: Option<&str>,
    control_token: Option<&str>,
    auto_power_of_two: bool,
    compression: Option<&str>,
    gen_mipmaps: bool,
    output_path: Option<&Path>,
    target: &SaveTarget,
    custom_cli: Option<&str>,
) -> Result<(Vec<u8>, Value), String> {
    let cli = find_photocraft_cli(custom_cli).ok_or_else(|| {
        "PhotoCraft / ArtCraft CLI (`photocraft-cli.exe`) não encontrado. Instale o PhotoCraft ou defina PHOTOCRAFT_CLI_PATH.".to_string()
    })?;

    if steps.is_empty() && !create_if_missing {
        return Err("Informe ao menos 1 comando em `steps` (use `gta_txd_artcraft_commands` para listar os IDs).".to_string());
    }

    // 1. Load source TXD (or create a fresh dictionary when create_if_missing=true)
    let (mut dict, resolved_src, file_name) = match load_txd_from_source(session, txd_source) {
        Ok(loaded) => loaded,
        Err(_) if create_if_missing => {
            let fname = if txd_source.to_ascii_lowercase().ends_with(".txd") {
                Path::new(txd_source)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("custom.txd")
                    .to_string()
            } else {
                format!("{txd_source}.txd")
            };
            (
                TexDictionary::new(Platform::D3D9, RwVersion::GTASA_PC),
                format!("new:{fname}"),
                fname,
            )
        }
        Err(e) => return Err(e),
    };

    // 2. Prepare isolated run workspace under staging root
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = RUN_COUNTER.fetch_add(1, Ordering::Relaxed);
    let run_dir = artcraft_staging_root().join(format!(
        "edit_{}_{}_{}",
        sanitize_filename(texture_name),
        stamp,
        seq
    ));
    fs::create_dir_all(&run_dir)
        .map_err(|e| format!("Falha ao criar pasta temporária ArtCraft: {e}"))?;

    // Check existing texture
    let existing_mip = dict
        .textures
        .iter()
        .find(|t| t.name.eq_ignore_ascii_case(texture_name))
        .and_then(|t| t.mipmaps.first())
        .map(|m| (m.rgba.clone(), m.width, m.height));

    if existing_mip.is_none() && !create_if_missing {
        let _ = fs::remove_dir_all(&run_dir);
        return Err(format!(
            "Textura '{texture_name}' não encontrada em '{resolved_src}'. Passe `create_if_missing: true` para criar do zero."
        ));
    }

    let in_name = "input.png";
    let out_name = "output.png";
    let in_path = run_dir.join(in_name);
    let out_path = run_dir.join(out_name);

    if let Some((ref rgba, w, h)) = existing_mip {
        let png = encode_rgba_png(rgba, w, h)?;
        fs::write(&in_path, &png)
            .map_err(|e| format!("Falha ao gravar PNG de entrada: {e}"))?;
    }

    // 3. Spawn PhotoCraft MCP server over stdio & execute session
    let mut mcp = PhotoCraftMcpClient::spawn(&cli, &run_dir, &run_dir, bridge_addr, control_token)?;

    if existing_mip.is_some() {
        mcp.call_tool("doc_open", json!({ "path": in_name }))?;
    } else {
        let nc = new_canvas.cloned().unwrap_or(PhotoCraftNewCanvasSpec {
            width: 512,
            height: 512,
            background: Some("transparent".into()),
        });
        mcp.call_tool(
            "doc_new",
            json!({
                "width": nc.width.clamp(16, 2048),
                "height": nc.height.clamp(16, 2048),
                "background": nc.background.unwrap_or_else(|| "transparent".into()),
                "name": texture_name
            }),
        )?;
    }

    let batch_result = if !steps.is_empty() {
        run_photocraft_steps(&mut mcp, &run_dir, steps, stop_on_error)?
    } else {
        json!({ "completed": 0, "failed": 0, "results": [] })
    };
    // With stop_on_error a failed step must not be saved into the TXD as if it had worked.
    if stop_on_error {
        if let Some(msg) = failed_steps_message(&batch_result) {
            drop(mcp);
            let _ = fs::remove_dir_all(&run_dir);
            return Err(format!(
                "PhotoCraft recusou {msg}. Nada foi salvo no TXD. Para colocar uma imagem como camada use {{ id: 'file.placeEmbedded', params: {{ path, center?, scale? }} }}; confira IDs e parâmetros com gta_txd_artcraft_commands."
            ));
        }
    }

    let doc_info = mcp.call_tool("doc_inspect", json!({})).unwrap_or(Value::Null);

    // Optionally save layered .psd / .pcraft project
    let mut saved_project: Option<String> = None;
    if let Some(proj_dest) = save_project_path {
        let ext = proj_dest
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .filter(|e| matches!(e.as_str(), "pcraft" | "psd" | "psb" | "tif" | "tiff"))
            .unwrap_or_else(|| "psd".to_string());
        let local_proj = format!("project.{ext}");
        let _ = mcp.call_tool("doc_save", json!({ "path": local_proj, "format": ext }));
        let local_proj_path = run_dir.join(&local_proj);
        if local_proj_path.is_file() {
            if let Some(parent) = proj_dest.parent() {
                let _ = fs::create_dir_all(parent);
            }
            fs::copy(&local_proj_path, proj_dest).map_err(|e| {
                format!(
                    "Falha ao copiar projeto ArtCraft para '{}': {e}",
                    proj_dest.display()
                )
            })?;
            saved_project = Some(proj_dest.display().to_string());
        }
    }

    // Export final lossless RGBA PNG
    mcp.call_tool("doc_save", json!({ "path": out_name, "format": "png" }))?;
    drop(mcp); // Cleanly close PhotoCraft MCP process before reading/cleaning files

    if !out_path.is_file() {
        let _ = fs::remove_dir_all(&run_dir);
        return Err("PhotoCraft MCP não gerou o arquivo output.png esperado.".to_string());
    }

    // 4. Decode edited PNG and re-import directly into the TXD
    let (after_w, after_h, after_rgba, _) =
        load_image_rgba_via_artcraft_if_needed(&out_path, Some(&cli))?;
    let preview_png = build_before_after_png(
        existing_mip.as_ref().map(|(r, w, h)| (r.as_slice(), *w, *h)),
        (&after_rgba, after_w, after_h),
    )?;

    let comp_opt = parse_compression_opt(compression);
    let (final_w, final_h, snapped_pot, comp_name, mip_count) = upsert_rgba_into_dict(
        &mut dict,
        texture_name,
        after_rgba,
        after_w,
        after_h,
        auto_power_of_two,
        comp_opt,
        gen_mipmaps,
    )?;

    let direct_fallback = output_path.or_else(|| {
        let p = Path::new(txd_source);
        if p.is_file() {
            Some(p)
        } else {
            None
        }
    });

    let summary = format!(
        "ArtCraft/PhotoCraft MCP editou '{texture_name}' ({final_w}x{final_h}, {comp_name}, {} passo(s)) em {file_name}",
        steps.len()
    );
    let saved_txd = save_txd_dict(session, &dict, &file_name, direct_fallback, target, summary)?;

    let _ = fs::remove_dir_all(&run_dir);

    let meta = json!({
        "engine": "ArtCraft / PhotoCraft MCP",
        "txd_source": resolved_src,
        "texture_name": texture_name,
        "saved_txd": saved_txd,
        "via_modloader": target.is_modloader(),
        "saved_project_path": saved_project,
        "before_size": existing_mip.as_ref().map(|(_, w, h)| json!([w, h])),
        "after_size": [final_w, final_h],
        "snapped_power_of_two": snapped_pot,
        "compression": comp_name,
        "mipmap_count": mip_count,
        "photocraft_batch": batch_result,
        "photocraft_document": doc_info,
        "preview_layout": if existing_mip.is_some() { "side_by_side_before_after" } else { "single_new_texture" }
    });

    Ok((preview_png, meta))
}

/// Apply a PhotoCraft MCP command pipeline across multiple/all textures in a `.txd` inside ONE
/// shared `photocraft-cli mcp` session, save to ModLoader, and return a multimodal contact sheet.
#[allow(clippy::too_many_arguments)]
pub fn txd_artcraft_batch(
    session: &EngineSession,
    txd_source: &str,
    texture_names: Option<&[String]>,
    name_filter: Option<&str>,
    steps: &[PhotoCraftStepSpec],
    stop_on_error: bool,
    auto_power_of_two: bool,
    compression: Option<&str>,
    gen_mipmaps: bool,
    limit: usize,
    output_path: Option<&Path>,
    target: &SaveTarget,
    custom_cli: Option<&str>,
) -> Result<(Vec<u8>, Value), String> {
    let cli = find_photocraft_cli(custom_cli).ok_or_else(|| {
        "PhotoCraft / ArtCraft CLI (`photocraft-cli.exe`) não encontrado.".to_string()
    })?;
    if steps.is_empty() {
        return Err("Informe ao menos 1 comando em `steps`.".to_string());
    }

    let (mut dict, resolved_src, file_name) = load_txd_from_source(session, txd_source)?;
    let filter_lc = name_filter.map(|s| s.trim().to_ascii_lowercase());
    let cap = limit.clamp(1, 64);

    let targets: Vec<String> = dict
        .textures
        .iter()
        .map(|t| t.name.clone())
        .filter(|name| {
            if let Some(list) = texture_names {
                if !list.is_empty() {
                    return list.iter().any(|wanted| wanted.eq_ignore_ascii_case(name));
                }
            }
            if let Some(ref f) = filter_lc {
                if !f.is_empty() {
                    return name.to_ascii_lowercase().contains(f);
                }
            }
            true
        })
        .take(cap)
        .collect();

    if targets.is_empty() {
        return Err(format!(
            "Nenhuma textura correspondeu ao filtro em '{resolved_src}'."
        ));
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = RUN_COUNTER.fetch_add(1, Ordering::Relaxed);
    let run_dir = artcraft_staging_root().join(format!("batch_{stamp}_{seq}"));
    fs::create_dir_all(&run_dir)
        .map_err(|e| format!("Falha ao criar pasta temporária de lote ArtCraft: {e}"))?;

    let mut mcp = PhotoCraftMcpClient::spawn(&cli, &run_dir, &run_dir, None, None)?;
    let comp_opt = parse_compression_opt(compression);
    let mut reports: Vec<Value> = Vec::new();
    let mut updated_count = 0usize;

    for (idx, tex_name) in targets.iter().enumerate() {
        let Some((orig_rgba, orig_w, orig_h)) = dict
            .textures
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(tex_name))
            .and_then(|t| t.mipmaps.first())
            .map(|m| (m.rgba.clone(), m.width, m.height))
        else {
            continue;
        };

        let in_rel = format!("in_{idx}.png");
        let out_rel = format!("out_{idx}.png");
        let png = encode_rgba_png(&orig_rgba, orig_w, orig_h)?;
        fs::write(run_dir.join(&in_rel), &png).map_err(|e| e.to_string())?;

        let open_res = mcp.call_tool("doc_open", json!({ "path": in_rel }));
        if let Err(err) = open_res {
            reports.push(json!({ "texture": tex_name, "ok": false, "error": err }));
            if stop_on_error {
                break;
            }
            continue;
        }

        let batch_res = run_photocraft_steps(&mut mcp, &run_dir, steps, stop_on_error);
        let save_res = mcp.call_tool("doc_save", json!({ "path": out_rel, "format": "png" }));
        let _ = mcp.call_tool("doc_close", json!({}));

        if let (Ok(br), Ok(_)) = (batch_res, save_res) {
            let out_abs = run_dir.join(&out_rel);
            if let Ok((aw, ah, argba, _)) =
                load_image_rgba_via_artcraft_if_needed(&out_abs, Some(&cli))
            {
                match upsert_rgba_into_dict(
                    &mut dict,
                    tex_name,
                    argba,
                    aw,
                    ah,
                    auto_power_of_two,
                    comp_opt,
                    gen_mipmaps,
                ) {
                    Ok((fw, fh, pot, cname, mips)) => {
                        updated_count += 1;
                        reports.push(json!({
                            "texture": tex_name,
                            "ok": true,
                            "size": [fw, fh],
                            "snapped_power_of_two": pot,
                            "compression": cname,
                            "mipmaps": mips,
                            "completed_steps": br.get("completed"),
                            "failed_steps": br.get("failed")
                        }));
                    }
                    Err(e) => reports.push(json!({ "texture": tex_name, "ok": false, "error": e })),
                }
            }
        } else {
            reports.push(json!({
                "texture": tex_name,
                "ok": false,
                "error": "Falha ao executar pipeline PhotoCraft nesta textura."
            }));
            if stop_on_error {
                break;
            }
        }
    }

    drop(mcp);
    let _ = fs::remove_dir_all(&run_dir);

    let direct_fallback = output_path.or_else(|| {
        let p = Path::new(txd_source);
        if p.is_file() {
            Some(p)
        } else {
            None
        }
    });
    let summary = format!(
        "ArtCraft/PhotoCraft MCP lote em {file_name}: {updated_count}/{} texturas atualizadas",
        targets.len()
    );
    let saved_txd = save_txd_dict(session, &dict, &file_name, direct_fallback, target, summary)?;

    // Build a contact sheet directly from the newly saved TXD for visual verification!
    let saved_abs = if Path::new(&saved_txd).is_file() {
        saved_txd.clone()
    } else if let Some(root) = session.gta_root.as_deref() {
        root.join(&saved_txd).display().to_string()
    } else {
        saved_txd.clone()
    };

    let (sheet_png, sheet_meta) =
        txd_contact_sheet(session, &saved_abs, 4, 128, 0, 24, None).unwrap_or_else(|_| {
            // Fallback single-pixel PNG if contact sheet fails
            let empty = encode_rgba_png(&[32, 32, 32, 255], 1, 1).unwrap_or_default();
            (empty, Value::Null)
        });

    let meta = json!({
        "engine": "ArtCraft / PhotoCraft MCP (Batch)",
        "txd_source": resolved_src,
        "saved_txd": saved_txd,
        "via_modloader": target.is_modloader(),
        "processed_count": targets.len(),
        "updated_count": updated_count,
        "reports": reports,
        "contact_sheet": sheet_meta
    });

    Ok((sheet_png, meta))
}

/// Bidirectional handoff between GTA Studio TXDs and ArtCraft / PhotoCraft (GUI or external MCP):
/// - `action = "export"`: exports 1 or more textures (or `"*"` for all) from a `.txd` to PNG
///   (and optionally `.psd` / `.pcraft` via `photocraft-cli convert`), optionally launching `photocraft.exe` GUI.
/// - `action = "import"`: imports an edited `.png`, `.psd`, `.pcraft`, `.webp`, `.tif`, `.jpg` or `.dds`
///   from ArtCraft / PhotoCraft straight back into the `.txd` (saving to ModLoader or direct) and returns a visual preview.
#[allow(clippy::too_many_arguments)]
pub fn txd_artcraft_handoff(
    session: &EngineSession,
    action: &str,
    txd_source: &str,
    texture_name: Option<&str>,
    export_dir: Option<&Path>,
    export_format: Option<&str>,
    open_gui: bool,
    edited_file_path: Option<&Path>,
    auto_power_of_two: bool,
    compression: Option<&str>,
    gen_mipmaps: bool,
    create_if_missing: bool,
    output_path: Option<&Path>,
    target: &SaveTarget,
    custom_cli: Option<&str>,
) -> Result<(Option<Vec<u8>>, Value), String> {
    let act = action.trim().to_ascii_lowercase();
    match act.as_str() {
        "export" => {
            let (dict, resolved_src, file_name) = load_txd_from_source(session, txd_source)?;
            let stem = sanitize_filename(
                file_name
                    .trim_end_matches(".txd")
                    .trim_end_matches(".TXD"),
            );
            let out_dir = export_dir
                .map(PathBuf::from)
                .unwrap_or_else(|| artcraft_staging_root().join(&stem));
            fs::create_dir_all(&out_dir)
                .map_err(|e| format!("Falha ao criar pasta '{}': {e}", out_dir.display()))?;

            let fmt = export_format
                .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "png".to_string());
            let cli = find_photocraft_cli(custom_cli);

            let wanted = texture_name.map(str::trim).filter(|s| !s.is_empty());
            let mut exported = Vec::new();
            let mut first_path: Option<PathBuf> = None;

            for tex in &dict.textures {
                if let Some(w) = wanted {
                    if w != "*" && !tex.name.eq_ignore_ascii_case(w) {
                        continue;
                    }
                }
                let Some(m0) = tex.mipmaps.first() else {
                    continue;
                };
                let png_bytes = encode_rgba_png(&m0.rgba, m0.width, m0.height)?;
                let safe = sanitize_filename(&tex.name);
                let png_file = out_dir.join(format!("{safe}.png"));
                fs::write(&png_file, &png_bytes)
                    .map_err(|e| format!("Falha ao salvar '{}': {e}", png_file.display()))?;

                let mut final_file = png_file.clone();
                if fmt != "png" {
                    let cli_bin = cli.as_ref().ok_or_else(|| {
                        format!(
                            "Formato '{fmt}' requer `photocraft-cli.exe` para conversão automática."
                        )
                    })?;
                    let target_file = out_dir.join(format!("{safe}.{fmt}"));
                    let mut cmd = Command::new(cli_bin);
                    cmd.arg("convert")
                        .arg(&png_file)
                        .arg(&target_file)
                        .arg("--format")
                        .arg(&fmt);
                    #[cfg(windows)]
                    {
                        use std::os::windows::process::CommandExt;
                        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                        cmd.creation_flags(CREATE_NO_WINDOW);
                    }
                    let out = cmd
                        .output()
                        .map_err(|e| format!("Falha ao converter para .{fmt}: {e}"))?;
                    if !out.status.success() {
                        let stderr = String::from_utf8_lossy(&out.stderr);
                        return Err(format!("photocraft-cli convert falhou: {stderr}"));
                    }
                    final_file = target_file;
                }

                if first_path.is_none() {
                    first_path = Some(final_file.clone());
                }
                exported.push(json!({
                    "texture_name": tex.name,
                    "width": m0.width,
                    "height": m0.height,
                    "has_alpha": tex.has_alpha,
                    "compression": format!("{:?}", tex.compression),
                    "file_path": final_file.display().to_string(),
                    "png_path": png_file.display().to_string()
                }));
            }

            if exported.is_empty() {
                return Err(format!(
                    "Nenhuma textura exportada de '{resolved_src}' (filtro: {:?}).",
                    wanted
                ));
            }

            let mut launched_gui = false;
            if open_gui {
                if let (Some(gui_exe), Some(fp)) = (find_photocraft_gui(None), first_path.as_ref()) {
                    let _ = Command::new(gui_exe).arg(fp).spawn();
                    launched_gui = true;
                }
            }

            Ok((
                None,
                json!({
                    "action": "export",
                    "txd_source": resolved_src,
                    "export_dir": out_dir.display().to_string(),
                    "format": fmt,
                    "exported_count": exported.len(),
                    "launched_photocraft_gui": launched_gui,
                    "files": exported,
                    "next_step": "Edite a imagem no ArtCraft / PhotoCraft (GUI ou MCP) e traga de volta chamando `gta_txd_artcraft_handoff(action='import', txd_source=..., texture_name=..., edited_file_path=...)`."
                }),
            ))
        }
        "import" => {
            let tex_name = texture_name
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Para action='import', informe `texture_name`.".to_string())?;
            let src_file = edited_file_path
                .ok_or_else(|| "Para action='import', informe `edited_file_path` (.png, .psd, .pcraft, .webp, .tif, .jpg ou .dds).".to_string())?;
            if !src_file.is_file() {
                return Err(format!(
                    "Arquivo editado não encontrado: '{}'.",
                    src_file.display()
                ));
            }

            let (mut dict, resolved_src, file_name) = match load_txd_from_source(session, txd_source)
            {
                Ok(loaded) => loaded,
                Err(_) if create_if_missing => {
                    let fname = if txd_source.to_ascii_lowercase().ends_with(".txd") {
                        Path::new(txd_source)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("custom.txd")
                            .to_string()
                    } else {
                        format!("{txd_source}.txd")
                    };
                    (
                        TexDictionary::new(Platform::D3D9, RwVersion::GTASA_PC),
                        format!("new:{fname}"),
                        fname,
                    )
                }
                Err(e) => return Err(e),
            };

            let existing_mip = dict
                .textures
                .iter()
                .find(|t| t.name.eq_ignore_ascii_case(tex_name))
                .and_then(|t| t.mipmaps.first())
                .map(|m| (m.rgba.clone(), m.width, m.height));

            let cli = find_photocraft_cli(custom_cli);
            let (aw, ah, argba, converted_from_artcraft) =
                load_image_rgba_via_artcraft_if_needed(src_file, cli.as_deref())?;
            let preview_png = build_before_after_png(
                existing_mip.as_ref().map(|(r, w, h)| (r.as_slice(), *w, *h)),
                (&argba, aw, ah),
            )?;

            let comp_opt = parse_compression_opt(compression);
            let (fw, fh, snapped_pot, comp_name, mip_count) = upsert_rgba_into_dict(
                &mut dict,
                tex_name,
                argba,
                aw,
                ah,
                auto_power_of_two,
                comp_opt,
                gen_mipmaps,
            )?;

            let direct_fallback = output_path.or_else(|| {
                let p = Path::new(txd_source);
                if p.is_file() {
                    Some(p)
                } else {
                    None
                }
            });
            let summary = format!(
                "Importou '{tex_name}' ({fw}x{fh}, {comp_name}) de ArtCraft/PhotoCraft ('{}') para {file_name}",
                src_file.display()
            );
            let saved_txd =
                save_txd_dict(session, &dict, &file_name, direct_fallback, target, summary)?;

            Ok((
                Some(preview_png),
                json!({
                    "action": "import",
                    "txd_source": resolved_src,
                    "texture_name": tex_name,
                    "imported_from": src_file.display().to_string(),
                    "converted_via_photocraft_cli": converted_from_artcraft,
                    "saved_txd": saved_txd,
                    "via_modloader": target.is_modloader(),
                    "before_size": existing_mip.as_ref().map(|(_, w, h)| json!([w, h])),
                    "after_size": [fw, fh],
                    "snapped_power_of_two": snapped_pot,
                    "compression": comp_name,
                    "mipmap_count": mip_count
                }),
            ))
        }
        other => Err(format!(
            "action inválido '{other}'. Use 'export' ou 'import'."
        )),
    }
}

/// Curated reference guide (`gta://docs/artcraft-photocraft`) of the best PhotoCraft / ArtCraft MCP
/// commands for GTA San Andreas textures so AI agents get Photoshop-quality results immediately.
pub fn artcraft_photocraft_doc() -> Value {
    json!({
        "title": "Integração Total GTA Studio TXD ↔ ArtCraft / PhotoCraft MCP",
        "overview": "O GTA Studio MCP conversa nativamente com o servidor MCP do PhotoCraft (`photocraft-cli mcp`, da suíte ArtCraft) via JSON-RPC 2.0 sobre stdio — sem precisar exportar ou importar arquivos manualmente.",
        "recommended_tools": {
            "1_status": "gta_txd_artcraft_status — verifica instalação do PhotoCraft CLI/GUI e versão MCP.",
            "2_discover_commands": "gta_txd_artcraft_commands(filter='...') — consulta o catálogo completo de comandos Photoshop-grade do PhotoCraft com documentação de parâmetros.",
            "3_one_shot_edit": "gta_txd_artcraft_edit — extrai a textura do .txd, abre no PhotoCraft MCP, aplica todos os `steps`, salva projeto .psd/.pcraft opcional, reimporta no .txd (ModLoader seguro, potência de 2 + DXT + mipmaps) e devolve preview visual ANTES | DEPOIS.",
            "4_batch_txd": "gta_txd_artcraft_batch — aplica o mesmo pipeline PhotoCraft em várias/todas as texturas de um .txd em uma única sessão e devolve Contact Sheet visual.",
            "5_handoff": "gta_txd_artcraft_handoff(action='export'|'import') — exporta para PNG/PSD/PCRAFT (com opção de abrir a GUI do PhotoCraft) e importa .png/.psd/.pcraft/.webp/.tif de volta para o .txd."
        },
        "popular_photocraft_command_ids": [
            { "id": "image.adjustments.hueSaturation", "use": "Troca de matiz, saturação e luminosidade" },
            { "id": "image.adjustments.brightnessContrast", "use": "Brilho e contraste profissional" },
            { "id": "image.adjustments.levels", "use": "Ajuste de níveis / histograma (pretos, médios, brancos)" },
            { "id": "image.adjustments.curves", "use": "Curvas tonais por canal RGB" },
            { "id": "image.adjustments.vibrance", "use": "Realce natural de saturação sem estourar tons" },
            { "id": "image.adjustments.colorBalance", "use": "Balanço de cor em sombras, meios-tons e luzes" },
            { "id": "image.adjustments.selectiveColor", "use": "Ajuste fino por faixa de cor (vermelhos, amarelos, verdes...)" },
            { "id": "image.adjustments.blackWhite", "use": "Conversão P&B com controle por canal" },
            { "id": "image.adjustments.photoFilter", "use": "Filtros fotográficos quentes/frios" },
            { "id": "image.adjustments.desaturate", "use": "Desaturação rápida" },
            { "id": "layer.new.layer", "use": "Nova camada transparente para pintura, sujeira ou decals" },
            { "id": "layer.newAdjustmentLayer.curves", "use": "Camada de ajuste não-destrutiva (preservada em .psd/.pcraft)" },
            { "id": "layer.newFillLayer.solidColor", "use": "Camada de preenchimento sólido (ex.: tinta/overlay)" },
            { "id": "layer.newFillLayer.gradient", "use": "Camada de gradiente (ex.: degradê de livery/letreiro)" },
            { "id": "edit.fill", "use": "Preenchimento de cor, padrão ou Content-Aware Fill" },
            { "id": "paint.stroke", "use": "Traços de pincel realistas (sujeira, arranhões, arte livre)" },
            { "id": "image.imageRotation.flipCanvasHorizontal", "use": "Espelhar textura horizontalmente" },
            { "id": "image.imageRotation.flipCanvasVertical", "use": "Espelhar textura verticalmente (correção UV)" }
        ],
        "tip": "Use `gta_txd_artcraft_commands(filter='blur')` ou `filter='filter'` / `filter='type'` / `filter='style'` para descobrir todos os filtros, estilos de camada (Drop Shadow, Stroke, Outer Glow, Bevel) e tipografia disponíveis na versão instalada do PhotoCraft!"
    })
}
