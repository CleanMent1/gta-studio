//! Official GTA SA particle effects: `models/effects.fxp` + `models/effectsPC.txd`.
//!
//! Read by the Director and the Effects Manager; written by the Effects Manager. Edits go to
//! `modloader/gta-studio/models/` by default (the game files stay untouched) or, when the caller
//! picks `direct`, to `models/` after a one-time `.bak` backup. Reads prefer the gta-studio
//! ModLoader copy so what the studio shows matches what the game loads.

use crate::commands::catalog_commands::CatalogState;
use crate::commands::history_commands::{make_file_target, record_change};
use crate::commands::modloader_browse_commands::{find_active_modloader_file, ActiveModFile};
use crate::commands::modloader_commands::{gta_studio_ml_root, write_ml_file};
use gta_formats::fx_project::{fx_system_label, parse_fx_project, write_fx_project, FxProject};
use rw_core::{
    Compression, PaletteType, Platform, RasterFormat, TexDictionary, Texture, TxdReadOptions,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tauri::ipc::Response;
use tauri::State;

fn gta_root(cat_state: &State<'_, CatalogState>) -> Result<PathBuf, String> {
    let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
    let root = cat
        .root_dir
        .clone()
        .ok_or("Abra a pasta do GTA SA antes de usar os efeitos do jogo.")?;
    Ok(PathBuf::from(root))
}

/// Where a models/ file is read from: the copy the game loads through ModLoader (the
/// highest-priority active mod that has it, e.g. an effects pack or `gta-studio`), else the game.
fn resolve_models_file(root: &Path, file: &str) -> (PathBuf, Option<ActiveModFile>) {
    match find_active_modloader_file(root, file) {
        Some(active) => (active.path.clone(), Some(active)),
        None => (root.join("models").join(file), None),
    }
}

/// Warning when, after a save, the game still loads another copy of `file`.
fn shadow_warning(root: &Path, file: &str, dest: &Path) -> Option<String> {
    let active = find_active_modloader_file(root, file)?;
    if active.path == dest {
        return None;
    }
    Some(format!(
        "atenção: o jogo continua carregando modloader/{} (prioridade {}). Use 'Salvar em ModLoader' ou dê ao gta-studio prioridade maior no ModLoader.",
        active.rel, active.priority
    ))
}

/// Which copy a read uses: `original` = the game's own `models/` file; anything else (default)
/// = what the game loads (ModLoader winner, else `models/`).
fn resolve_models_variant(root: &Path, file: &str, source: Option<&str>) -> (PathBuf, Option<ActiveModFile>) {
    if source == Some("original") {
        (root.join("models").join(file), None)
    } else {
        resolve_models_file(root, file)
    }
}

fn with_warning(message: String, warning: &Option<String>) -> String {
    match warning {
        Some(w) => format!("{message} — {w}"),
        None => message,
    }
}

/// Destination for a write: `modloader` (default) or `direct` (game folder, with backup).
fn save_destination(root: &Path, file: &str, target: &str) -> Result<(PathBuf, bool), String> {
    match target {
        "direct" => Ok((root.join("models").join(file), false)),
        "modloader" | "" => Ok((gta_studio_ml_root(root).join("models").join(file), true)),
        other => Err(format!("Destino '{other}' desconhecido: use 'modloader' ou 'direct'.")),
    }
}

fn backup_once(path: &Path) -> Result<Option<PathBuf>, String> {
    if !path.is_file() {
        return Ok(None);
    }
    let mut bak = path.as_os_str().to_owned();
    bak.push(".bak");
    let bak = PathBuf::from(bak);
    if !bak.exists() {
        std::fs::copy(path, &bak)
            .map_err(|e| format!("Falha ao criar backup {}: {e}", bak.display()))?;
    }
    Ok(Some(bak))
}

fn write_target(root: &Path, dest: &Path, bytes: &[u8], modloader: bool) -> Result<(String, Option<PathBuf>), String> {
    if modloader {
        return Ok((write_ml_file(root, dest, bytes)?, None));
    }
    let backup = backup_once(dest)?;
    crate::commands::backup_commands::before_write_file(Some(&root.display().to_string()), dest)?;
    std::fs::write(dest, bytes).map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;
    Ok((dest.display().to_string(), backup))
}

/// Every FX system of the effects project, with emitters, curves, a PT label and category.
#[tauri::command]
/// `source`: `"original"` reads the game's `models/` files; omitted/`"active"` reads what the
/// game loads (the ModLoader copy when a mod replaces them).
pub fn director_fx_project(source: Option<String>, cat_state: State<'_, CatalogState>) -> Result<Value, String> {
    let root = gta_root(&cat_state)?;
    let source = source.as_deref();
    let (path, fxp_mod) = resolve_models_variant(&root, "effects.fxp", source);
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("Não consegui ler {}: {e}", path.display()))?;
    let project = parse_fx_project(&text);
    let systems: Vec<Value> = project
        .systems
        .iter()
        .map(|s| {
            let (label, category) = fx_system_label(&s.name);
            let mut v = serde_json::to_value(s).unwrap_or(Value::Null);
            if let Some(o) = v.as_object_mut() {
                o.insert("label".into(), json!(label));
                o.insert("category".into(), json!(category));
            }
            v
        })
        .collect();
    let (txd, txd_mod) = resolve_models_variant(&root, "effectsPC.txd", source);
    let active_fxp = find_active_modloader_file(&root, "effects.fxp");
    let active_txd = find_active_modloader_file(&root, "effectsPC.txd");
    Ok(json!({
        "variant": if source == Some("original") { "original" } else { "active" },
        "modloader_available": active_fxp.is_some() || active_txd.is_some(),
        "active_modloader_rel": active_fxp.as_ref().or(active_txd.as_ref()).map(|m| m.rel.clone()),
        "source": path.display().to_string(),
        "from_modloader": fxp_mod.is_some(),
        "modloader_rel": fxp_mod.as_ref().map(|m| m.rel.clone()),
        "modloader_priority": fxp_mod.as_ref().map(|m| m.priority),
        "texture_source": txd.display().to_string(),
        "textures_from_modloader": txd_mod.is_some(),
        "textures_modloader_rel": txd_mod.as_ref().map(|m| m.rel.clone()),
        "systems": systems
    }))
}

#[derive(Serialize)]
struct FxTexMeta {
    name: String,
    width: u32,
    height: u32,
    byte_len: usize,
    compression: &'static str,
    has_alpha: bool,
}

/// Decoded RGBA of particle textures: `[json_len u32 LE][meta JSON][rgba...]`.
/// `names` empty = every texture of the dictionary.
#[tauri::command]
pub fn director_fx_textures(
    names: Vec<String>,
    source: Option<String>,
    cat_state: State<'_, CatalogState>,
) -> Result<Response, String> {
    let root = gta_root(&cat_state)?;
    let (path, _) = resolve_models_variant(&root, "effectsPC.txd", source.as_deref());
    let bytes = std::fs::read(&path).map_err(|e| format!("Não consegui ler {}: {e}", path.display()))?;
    let dict = TexDictionary::from_bytes(&bytes, TxdReadOptions { tolerant_block_lengths: true }).map_err(|e| e.to_string())?;
    let wanted: Vec<String> = names.iter().map(|n| n.to_ascii_lowercase()).collect();
    let mut metas = Vec::new();
    let mut pixels = Vec::new();
    for tex in &dict.textures {
        let key = tex.name.to_ascii_lowercase();
        if !wanted.is_empty() && !wanted.contains(&key) {
            continue;
        }
        let Some(m0) = tex.mipmaps.first() else {
            continue;
        };
        metas.push(FxTexMeta {
            name: key,
            width: m0.width,
            height: m0.height,
            byte_len: m0.rgba.len(),
            compression: tex.compression.label(),
            has_alpha: tex.has_alpha,
        });
        pixels.extend_from_slice(&m0.rgba);
    }
    let header = serde_json::to_vec(&metas).map_err(|e| e.to_string())?;
    let mut buf = Vec::with_capacity(4 + header.len() + pixels.len());
    buf.extend_from_slice(&(header.len() as u32).to_le_bytes());
    buf.extend_from_slice(&header);
    buf.extend_from_slice(&pixels);
    Ok(Response::new(buf))
}

/// Write the edited effects project (`target`: "modloader" or "direct").
#[tauri::command]
pub fn fx_save_project(
    project: FxProject,
    target: String,
    cat_state: State<'_, CatalogState>,
) -> Result<Value, String> {
    if project.systems.is_empty() {
        return Err("O projeto de efeitos está vazio; nada foi salvo.".into());
    }
    let root = gta_root(&cat_state)?;
    let (dest, modloader) = save_destination(&root, "effects.fxp", &target)?;
    let text = write_fx_project(&project);
    let (saved, backup) = write_target(&root, &dest, text.as_bytes(), modloader)?;
    let warning = shadow_warning(&root, "effects.fxp", &dest);
    let summary = with_warning(
        format!("effects.fxp salvo: {saved} ({} sistemas)", project.systems.len()),
        &warning,
    );
    record_change(
        Some(&root.display().to_string()),
        "models",
        "Salvar efeitos (effects.fxp)",
        summary.clone(),
        backup.as_ref().map(|b| format!("Backup: {}", b.display())),
        modloader,
        vec![make_file_target(&dest)],
    );
    Ok(json!({
        "path": dest.display().to_string(),
        "backup_path": backup.map(|b| b.display().to_string()),
        "bytes_written": text.len(),
        "warning": warning,
        "message": summary
    }))
}

/// Replace (or add) one texture of `effectsPC.txd` with an image file.
#[tauri::command]
pub fn fx_import_texture(
    name: String,
    image_path: String,
    target: String,
    source: Option<String>,
    cat_state: State<'_, CatalogState>,
) -> Result<Value, String> {
    let name = name.trim().to_string();
    if name.is_empty() || name.len() > 31 {
        return Err("O nome da textura precisa ter de 1 a 31 caracteres.".into());
    }
    let root = gta_root(&cat_state)?;
    let (src, _) = resolve_models_variant(&root, "effectsPC.txd", source.as_deref());
    let bytes = std::fs::read(&src).map_err(|e| format!("Não consegui ler {}: {e}", src.display()))?;
    let mut dict = TexDictionary::from_bytes(&bytes, TxdReadOptions { tolerant_block_lengths: true }).map_err(|e| e.to_string())?;
    let existing = dict.textures.iter().position(|t| t.name.eq_ignore_ascii_case(&name));
    // Keep the replaced texture's compression; new particle textures need alpha (DXT5).
    let compression = existing
        .and_then(|i| dict.textures.get(i))
        .map_or(Compression::Dxt5, |t| t.compression);
    let tex = Texture::from_image_file(
        Path::new(&image_path),
        name.clone(),
        String::new(),
        Platform::D3D9,
        dict.rw_version,
        compression,
        RasterFormat::Default,
        PaletteType::None,
        true,
        None,
    )
    .map_err(|e| format!("Falha ao importar {image_path}: {e}"))?;
    let (w, h) = tex.mipmaps.first().map_or((0, 0), |m| (m.width, m.height));
    match existing {
        Some(i) => dict.textures[i] = tex,
        None => dict.textures.push(tex),
    }
    let out = dict.to_bytes().map_err(|e| e.to_string())?;
    let (dest, modloader) = save_destination(&root, "effectsPC.txd", &target)?;
    let (saved, backup) = write_target(&root, &dest, &out, modloader)?;
    let warning = shadow_warning(&root, "effectsPC.txd", &dest);
    let summary = with_warning(
        format!(
            "Textura '{name}' {} em {saved} ({w}x{h}, {})",
            if existing.is_some() { "substituída" } else { "adicionada" },
            compression.label()
        ),
        &warning,
    );
    record_change(
        Some(&root.display().to_string()),
        "txd",
        "Textura de efeito (effectsPC.txd)",
        summary.clone(),
        backup.as_ref().map(|b| format!("Backup: {}", b.display())),
        modloader,
        vec![make_file_target(&dest)],
    );
    Ok(json!({ "path": dest.display().to_string(), "message": summary, "warning": warning, "width": w, "height": h }))
}
