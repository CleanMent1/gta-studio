//! Effects Manager for the MCP: the game's particle effects (`models/effects.fxp`) and their
//! textures (`models/effectsPC.txd`), same data as the app's Effects Manager.
//!
//! Reads prefer the ModLoader copy (`modloader/<folder>/models/...`, default `gta-studio`) so the
//! result matches what the game loads. Writes go to ModLoader by default; `direct` writes the game
//! file after a backup (revertible from the history).

use std::fs;
use std::path::{Path, PathBuf};

use gta_formats::fx_project::{fx_system_label, parse_fx_project, write_fx_project, FxProject, FxSystem};
use rw_core::{Compression, PaletteType, Platform, RasterFormat, TexDictionary, Texture, TxdReadOptions};
use serde::Serialize;
use serde_json::{json, Value};

use crate::history::{make_file_target, record_change};
use crate::img_txd_service::encode_rgba_png;
use crate::modloader::{
    display_rel, ensure_backup, find_active_modloader_file, modloader_mod_root, write_modloader_file, SaveTarget,
};
use crate::workspace::EngineSession;

pub const FX_PROJECT_FILE: &str = "effects.fxp";
pub const FX_TEXTURE_FILE: &str = "effectsPC.txd";

/// Where a `models/` file is read from: the copy the game loads through ModLoader (the
/// highest-priority active mod that has it, e.g. an effects pack), else the game.
fn resolve_models_file(session: &EngineSession, file: &str) -> Result<(PathBuf, bool), String> {
    let root = session.require_gta_root()?;
    if let Some((path, _)) = find_active_modloader_file(root, file) {
        return Ok((path, true));
    }
    Ok((root.join("models").join(file), false))
}

/// Warning when, after a save, the game still loads another copy of `file`.
fn shadow_warning(session: &EngineSession, file: &str, dest: &Path) -> Option<String> {
    let (active, rel) = find_active_modloader_file(session.require_gta_root().ok()?, file)?;
    (active != dest).then(|| {
        format!("O jogo continua carregando modloader/{rel} (prioridade maior); a alteração não aparece no jogo.")
    })
}

fn load_project(session: &EngineSession) -> Result<(FxProject, PathBuf, bool), String> {
    let (path, ml) = resolve_models_file(session, FX_PROJECT_FILE)?;
    let text = fs::read_to_string(&path).map_err(|e| format!("Não consegui ler {}: {e}", path.display()))?;
    let project = parse_fx_project(&text);
    if project.systems.is_empty() {
        return Err(format!("{} não tem nenhum FX_SYSTEM_DATA.", path.display()));
    }
    Ok((project, path, ml))
}

fn load_textures(session: &EngineSession) -> Result<(TexDictionary, PathBuf, bool), String> {
    let (path, ml) = resolve_models_file(session, FX_TEXTURE_FILE)?;
    let bytes = fs::read(&path).map_err(|e| format!("Não consegui ler {}: {e}", path.display()))?;
    let dict = TexDictionary::from_bytes(&bytes, TxdReadOptions { tolerant_block_lengths: true })
        .map_err(|e| format!("Falha ao ler {}: {e}", path.display()))?;
    Ok((dict, path, ml))
}

/// Write a `models/` file to ModLoader (`models/` subfolder of the mod) or directly to the game.
fn write_models_file(session: &EngineSession, file: &str, bytes: &[u8], target: &SaveTarget) -> Result<(PathBuf, String), String> {
    let root = session.require_gta_root()?;
    match target {
        SaveTarget::ModLoader { mod_folder } => {
            let dest = modloader_mod_root(root, mod_folder.as_deref())?.join("models").join(file);
            let rel = write_modloader_file(root, &dest, bytes)?;
            Ok((dest, rel))
        }
        SaveTarget::Direct => {
            if !session.allow_direct_write {
                return Err("Escrita direta está desabilitada nesta sessão. Use save_mode='modloader'.".into());
            }
            let dest = root.join("models").join(file);
            ensure_backup(&dest)?;
            fs::write(&dest, bytes).map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;
            Ok((dest.clone(), display_rel(root, &dest)))
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct FxSystemSummary {
    pub name: String,
    pub label: String,
    pub category: String,
    pub length: f32,
    pub play_mode: u8,
    pub looped: bool,
    pub cull_dist: f32,
    pub emitter_count: usize,
    pub emitters: Vec<String>,
    pub textures: Vec<String>,
}

fn summarize(s: &FxSystem) -> FxSystemSummary {
    let (label, category) = fx_system_label(&s.name);
    let mut textures: Vec<String> = s.prims.iter().flat_map(|p| p.textures.iter().cloned()).collect();
    textures.sort();
    textures.dedup();
    FxSystemSummary {
        name: s.name.clone(),
        label: label.to_string(),
        category: category.to_string(),
        length: s.length,
        play_mode: s.play_mode,
        looped: s.play_mode != 0,
        cull_dist: s.cull_dist,
        emitter_count: s.prims.len(),
        emitters: s.prims.iter().map(|p| p.name.clone()).collect(),
        textures,
    }
}

/// Every effect system (explosions, fire, smoke, water, blood, sparks...), filtered by a text
/// (name, PT label, texture) and/or category.
pub fn fx_list_systems(session: &EngineSession, query: Option<&str>, category: Option<&str>) -> Result<Value, String> {
    let (project, path, ml) = load_project(session)?;
    let q = query.unwrap_or("").trim().to_ascii_lowercase();
    let cat = category.unwrap_or("").trim().to_ascii_lowercase();
    let mut categories: Vec<String> = Vec::new();
    let systems: Vec<FxSystemSummary> = project
        .systems
        .iter()
        .map(summarize)
        .inspect(|s| {
            if !categories.contains(&s.category) {
                categories.push(s.category.clone());
            }
        })
        .filter(|s| cat.is_empty() || s.category.to_ascii_lowercase().contains(&cat))
        .filter(|s| {
            q.is_empty()
                || s.name.to_ascii_lowercase().contains(&q)
                || s.label.to_ascii_lowercase().contains(&q)
                || s.textures.iter().any(|t| t.contains(&q))
        })
        .collect();
    Ok(json!({
        "source": path.display().to_string(),
        "from_modloader": ml,
        "total_systems": project.systems.len(),
        "categories": categories,
        "count": systems.len(),
        "systems": systems,
    }))
}

/// Full data of one system: every emitter with matrix, textures, blending, LOD and all
/// `FX_INFO_*` blocks with their keyframed curves (the JSON accepted by `fx_save_system`).
pub fn fx_get_system(session: &EngineSession, name: &str) -> Result<Value, String> {
    let (project, path, ml) = load_project(session)?;
    let sys = project
        .system(name)
        .ok_or_else(|| format!("Efeito '{name}' não encontrado em {} (veja `gta_fx_list_systems`).", path.display()))?;
    let (label, category) = fx_system_label(&sys.name);
    Ok(json!({
        "source": path.display().to_string(),
        "from_modloader": ml,
        "label": label,
        "category": category,
        "system": sys,
    }))
}

/// Replace (or add) one system of `effects.fxp` and save the project.
pub fn fx_save_system(
    session: &EngineSession,
    system: FxSystem,
    add_if_missing: bool,
    target: &SaveTarget,
) -> Result<Value, String> {
    if system.name.trim().is_empty() {
        return Err("O sistema precisa de `name`.".into());
    }
    if system.prims.is_empty() {
        return Err(format!("O sistema '{}' não tem emissores (`prims`).", system.name));
    }
    let root = session.require_gta_root()?;
    let (mut project, _, _) = load_project(session)?;
    let name = system.name.clone();
    let existed = match project.systems.iter().position(|s| s.name.eq_ignore_ascii_case(&name)) {
        Some(i) => {
            project.systems[i] = system;
            true
        }
        None if add_if_missing => {
            project.systems.push(system);
            false
        }
        None => return Err(format!("Efeito '{name}' não existe. Use add_if_missing=true para criar um novo.")),
    };
    let text = write_fx_project(&project);
    let (dest, shown) = write_models_file(session, FX_PROJECT_FILE, text.as_bytes(), target)?;
    let warning = shadow_warning(session, FX_PROJECT_FILE, &dest);
    let summary = format!(
        "Efeito '{name}' {} em {shown} ({} sistemas)",
        if existed { "editado" } else { "adicionado" },
        project.systems.len()
    );
    record_change(
        Some(root),
        "models",
        "Salvar efeito (effects.fxp, MCP)",
        summary.clone(),
        None,
        target.is_modloader(),
        Some("mcp"),
        vec![make_file_target(&dest, None)],
    );
    Ok(json!({
        "saved_path": shown,
        "via_modloader": target.is_modloader(),
        "message": summary,
        "warning": warning,
        "bytes_written": text.len(),
    }))
}

/// Textures of `effectsPC.txd`, with which systems use each one.
pub fn fx_list_textures(session: &EngineSession, query: Option<&str>) -> Result<Value, String> {
    let (dict, path, ml) = load_textures(session)?;
    let project = load_project(session).ok().map(|(p, _, _)| p);
    let q = query.unwrap_or("").trim().to_ascii_lowercase();
    let items: Vec<Value> = dict
        .textures
        .iter()
        .filter(|t| q.is_empty() || t.name.to_ascii_lowercase().contains(&q))
        .map(|t| {
            let key = t.name.to_ascii_lowercase();
            let used_by: Vec<String> = project
                .as_ref()
                .map(|p| {
                    p.systems
                        .iter()
                        .filter(|s| s.prims.iter().any(|pr| pr.textures.contains(&key)))
                        .map(|s| s.name.clone())
                        .collect()
                })
                .unwrap_or_default();
            json!({
                "name": key,
                "width": t.width(),
                "height": t.height(),
                "compression": t.compression.label(),
                "has_alpha": t.has_alpha,
                "mipmaps": t.mipmaps.len(),
                "used_by": used_by,
            })
        })
        .collect();
    Ok(json!({
        "source": path.display().to_string(),
        "from_modloader": ml,
        "count": items.len(),
        "textures": items,
    }))
}

/// PNG of one particle texture (and optionally saves it to `output_png_path`).
pub fn fx_export_texture_png(
    session: &EngineSession,
    name: &str,
    output_png_path: Option<&Path>,
) -> Result<(Vec<u8>, u32, u32, Option<String>), String> {
    let (dict, path, _) = load_textures(session)?;
    let tex = dict
        .textures
        .iter()
        .find(|t| t.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| format!("Textura '{name}' não encontrada em {}.", path.display()))?;
    let mip = tex.mipmaps.first().ok_or_else(|| format!("Textura '{name}' sem mipmap."))?;
    let png = encode_rgba_png(&mip.rgba, mip.width, mip.height)?;
    let saved = match output_png_path {
        Some(out) => {
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("Falha ao criar {}: {e}", parent.display()))?;
            }
            fs::write(out, &png).map_err(|e| format!("Falha ao gravar {}: {e}", out.display()))?;
            Some(out.display().to_string())
        }
        None => None,
    };
    Ok((png, mip.width, mip.height, saved))
}

/// Replace (or add) one texture of `effectsPC.txd` with an image file. Keeps the replaced
/// texture's compression; new particle textures use DXT5 (alpha).
pub fn fx_import_texture(
    session: &EngineSession,
    name: &str,
    image_path: &Path,
    target: &SaveTarget,
) -> Result<Value, String> {
    let name = name.trim();
    if name.is_empty() || name.len() > 31 {
        return Err("O nome da textura precisa ter de 1 a 31 caracteres.".into());
    }
    let root = session.require_gta_root()?;
    let (mut dict, _, _) = load_textures(session)?;
    let existing = dict.textures.iter().position(|t| t.name.eq_ignore_ascii_case(name));
    let compression = existing.and_then(|i| dict.textures.get(i)).map_or(Compression::Dxt5, |t| t.compression);
    let tex = Texture::from_image_file(
        image_path,
        name.to_string(),
        String::new(),
        Platform::D3D9,
        dict.rw_version,
        compression,
        RasterFormat::Default,
        PaletteType::None,
        true,
        None,
    )
    .map_err(|e| format!("Falha ao importar {}: {e}", image_path.display()))?;
    let (w, h) = tex.mipmaps.first().map_or((0, 0), |m| (m.width, m.height));
    match existing {
        Some(i) => dict.textures[i] = tex,
        None => dict.textures.push(tex),
    }
    let out = dict.to_bytes().map_err(|e| format!("Falha ao serializar effectsPC.txd: {e}"))?;
    let (dest, shown) = write_models_file(session, FX_TEXTURE_FILE, &out, target)?;
    let warning = shadow_warning(session, FX_TEXTURE_FILE, &dest);
    let summary = format!(
        "Textura de efeito '{name}' {} em {shown} ({w}x{h}, {})",
        if existing.is_some() { "substituída" } else { "adicionada" },
        compression.label()
    );
    record_change(
        Some(root),
        "txd",
        "Textura de efeito (effectsPC.txd, MCP)",
        summary.clone(),
        None,
        target.is_modloader(),
        Some("mcp"),
        vec![make_file_target(&dest, None)],
    );
    Ok(json!({ "saved_path": shown, "via_modloader": target.is_modloader(), "width": w, "height": h, "message": summary, "warning": warning }))
}

/// Short reference of the FX format for agents (`gta://docs/effects`).
pub const FX_DOC: &str = "# Efeitos do GTA SA (Gerenciador de Effects)\n\
\n\
Os efeitos oficiais (explosões, fogo, fumaça, água, sangue, faíscas, poeira...) ficam em `models/effects.fxp` (texto, blocos FX_SYSTEM_DATA) e as texturas das partículas em `models/effectsPC.txd`. As leituras usam a cópia que o jogo realmente carrega: o mod do ModLoader de maior prioridade que tem o arquivo (ex.: um pacote de efeitos como `Prioridade 5/NextGen Effects`; `source`/`from_modloader` dizem qual), senão `models/`. `save_mode='modloader'` grava a versão editada em `modloader/gta-studio/models/` (prioridade maior, o mod original fica intacto); se outro mod ainda vencer, o resultado traz `warning`. Pacotes para FxsFuncs podem ter `TEXTURE5..TEXTURE8` em `texture_slots` (preservados).\n\
\n\
## Estrutura\n\
- **Sistema** (`FxSystem`): `name` (ex.: `explosion_medium`, `fire_car`), `length` (s da linha de emissão), `play_mode` (0 = toca uma vez; outro = repete), `loop_interval_min`, `loop_length`, `cull_dist`, `bounding_sphere`, `prims`.\n\
- **Emissor** (`prims[]`): `name`, `matrix` (3x4 RW: right, up, at, pos), `texture_slots` (TEXTURE..TEXTURE4, `NULL` = vazio; é a fonte de verdade ao salvar) e `textures` (os não-NULL, minúsculos), `alpha_on`, `src_blend`/`dst_blend` (0 ZERO, 1 ONE, 2 SRCCOLOR, 3 INVSRCCOLOR, 4 SRCALPHA, 5 INVSRCALPHA, 6 DESTALPHA, 7 INVDESTALPHA, 8 DESTCOLOR, 9 INVDESTCOLOR, 10 SRCALPHASAT), `lod_start`, `lod_end`, `infos`.\n\
- **Info** (`infos[]`): `kind` (EMRATE, EMSIZE, EMSPEED, EMDIR, EMANGLE, EMLIFE, EMPOS, EMWEATHER, EMROTATION, NOISE, FORCE, FRICTION, ATTRACTPT, ATTRACTLINE, GROUNDCOLLIDE, WIND, JITTER, ROTSPEED, FLOAT, UNDERWATER, COLOUR, SIZE, SPRITERECT, HEATHAZE, TRAIL, FLAT, DIR, ANIMTEX, COLOURRANGE, SELFLIT, COLOURBRIGHT, SMOKE...), `time_mode_prt` (true = curvas na vida normalizada 0..1 da partícula; false = tempo do sistema), `channels` (curvas `{looped, keys:[{t,v}]}` por nome: RATE, SIZEX, SIZEY, RED, GREEN, BLUE, ALPHA, LIFE, BIAS...), `channel_order` (ordem do arquivo; o jogo lê posicionalmente — não reordene).\n\
\n\
## Fluxo de edição\n\
1. `gta_fx_list_systems` (filtre por `query`/`category`) → 2. `gta_fx_get_system(name)` → 3. altere o JSON (ex.: multiplique as keys de EMRATE.RATE para mais partículas, SIZE.SIZEX/SIZEY para maior, COLOUR.RED/GREEN/BLUE/ALPHA para cor, EMSPEED para espalhamento, `length` para duração) → 4. `gta_fx_save_system(system, save_mode='modloader')`.\n\
Texturas: `gta_fx_list_textures` → `gta_fx_export_texture` (PNG) → edite → `gta_fx_import_texture`.\n\
Gravação direta (`save_mode='direct'`) faz backup antes e pode ser desfeita com `gta_history_revert` ou `gta_backup_restore_original`.\n";
