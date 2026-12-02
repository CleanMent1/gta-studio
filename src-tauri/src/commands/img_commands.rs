use crate::commands::backup_commands::before_write_img_entry;
use crate::commands::catalog_commands::CatalogState;
use crate::commands::history_commands::{
    current_gta_root, make_file_target, make_img_entry_target, record_change,
};
use crate::commands::txd_commands::TextureMetaDto;
use gta_formats::{
    compare_img_with_manifest, generate_reference_snapshot, run_mass_build, run_mass_convert,
    run_mass_export, BatchSummary, ImgArchive, ImgEntry, ImgIntegrityReport, ImgVanillaDiffReport,
    ImgVersion, MassBuildOptions, MassConvertOptions, MassExportOptions,
};
use rw_core::codecs::extract_alpha_as_grayscale_rgba;
use rw_core::{TexDictionary, TxdReadOptions};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::ipc::Response;
use tauri::State;

#[derive(Default)]
pub struct ImgState {
    pub inner: Mutex<Option<ImgArchive>>,
}

#[derive(Default)]
pub struct ImgTxdPreviewState {
    pub inner: Mutex<ImgTxdPreviewCache>,
}

#[derive(Default)]
pub struct ImgTxdPreviewCache {
    pub order: VecDeque<(String, usize)>,
    pub map: HashMap<(String, usize), TexDictionary>,
}

impl ImgTxdPreviewCache {
    fn insert(&mut self, key: (String, usize), doc: TexDictionary) {
        if !self.map.contains_key(&key) {
            if self.map.len() >= 20 {
                if let Some(old) = self.order.pop_front() {
                    self.map.remove(&old);
                }
            }
            self.order.push_back(key.clone());
        }
        self.map.insert(key, doc);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImgTxdInfoDto {
    pub entry_index: usize,
    pub entry_name: String,
    pub platform_id: u32,
    pub platform_name: String,
    pub rw_version: String,
    pub rw_version_hex: String,
    pub game_preset: String,
    pub warnings: Vec<String>,
    pub textures: Vec<TextureMetaDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImgStateDto {
    pub img_path: String,
    pub img_name: String,
    pub dir_path: Option<String>,
    pub version: ImgVersion,
    pub file_size: u64,
    pub entry_count: usize,
    pub entries: Vec<ImgEntry>,
}

impl ImgStateDto {
    pub fn from_archive(a: &ImgArchive) -> Self {
        Self {
            img_path: a.img_path.display().to_string(),
            img_name: a
                .img_path
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "archive.img".to_string()),
            dir_path: a.dir_path.as_ref().map(|p| p.display().to_string()),
            version: a.version,
            file_size: a.file_size,
            entry_count: a.entries.len(),
            entries: a.entries.clone(),
        }
    }
}

#[tauri::command(async)]
pub fn get_img_state(state: State<'_, ImgState>) -> Result<Option<ImgStateDto>, String> {
    let guard = state.inner.lock().map_err(|e| e.to_string())?;
    Ok(guard.as_ref().map(ImgStateDto::from_archive))
}

#[tauri::command(async)]
pub fn open_img(state: State<'_, ImgState>, path: String) -> Result<ImgStateDto, String> {
    let archive = ImgArchive::open(Path::new(&path)).map_err(|e| e.to_string())?;
    let dto = ImgStateDto::from_archive(&archive);
    let mut guard = state.inner.lock().map_err(|e| e.to_string())?;
    *guard = Some(archive);
    Ok(dto)
}

#[tauri::command(async)]
pub fn new_img(
    state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
    path: String,
    version: ImgVersion,
) -> Result<ImgStateDto, String> {
    let pb = PathBuf::from(&path);
    let archive = ImgArchive::create_new(&pb, version).map_err(|e| e.to_string())?;
    let dto = ImgStateDto::from_archive(&archive);
    let mut guard = state.inner.lock().map_err(|e| e.to_string())?;
    *guard = Some(archive);
    record_change(
        current_gta_root(&cat_state).as_deref(),
        "img",
        "Criar IMG",
        format!("Criado novo arquivo IMG: {}", dto.img_name),
        Some(format!("Versão: {:?}", version)),
        false,
        vec![make_file_target(&pb)],
    );
    Ok(dto)
}

#[tauri::command(async)]
pub fn close_img(state: State<'_, ImgState>) -> Result<(), String> {
    let mut guard = state.inner.lock().map_err(|e| e.to_string())?;
    *guard = None;
    Ok(())
}

#[tauri::command(async)]
pub fn img_add_files(
    state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
    paths: Vec<String>,
    replace_existing: bool,
) -> Result<ImgStateDto, String> {
    let mut guard = state.inner.lock().map_err(|e| e.to_string())?;
    let archive = guard
        .as_mut()
        .ok_or_else(|| "No IMG archive is open".to_string())?;

    let root = current_gta_root(&cat_state);
    let mut added_names = Vec::with_capacity(paths.len());
    for p in paths {
        let pb = PathBuf::from(&p);
        let name = pb
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| format!("Invalid filename: {p}"))?
            .to_string();
        let data = std::fs::read(&pb).map_err(|e| format!("Failed to read {p}: {e}"))?;
        before_write_img_entry(root.as_deref(), archive, &name)?;
        if replace_existing {
            if let Some(existing) = archive.find_by_name(&name) {
                archive
                    .replace_entry(existing, &data)
                    .map_err(|e| e.to_string())?;
                added_names.push(name);
                continue;
            }
        }
        archive.add_entry(&name, &data).map_err(|e| e.to_string())?;
        added_names.push(name);
    }

    let dto = ImgStateDto::from_archive(archive);
    let targets: Vec<_> = added_names
        .iter()
        .take(12)
        .map(|n| make_img_entry_target(&archive.img_path, n))
        .collect();
    let preview = added_names.iter().take(6).cloned().collect::<Vec<_>>().join(", ");
    record_change(
        current_gta_root(&cat_state).as_deref(),
        "img",
        "Adicionar ao IMG",
        format!(
            "Adicionado(s) {} arquivo(s) em {}",
            added_names.len(),
            dto.img_name
        ),
        Some(if added_names.len() > 6 {
            format!("{preview} e mais {}", added_names.len() - 6)
        } else {
            preview
        }),
        false,
        targets,
    );
    Ok(dto)
}

#[tauri::command(async)]
pub fn img_replace_entry(
    state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
    index: usize,
    path: String,
) -> Result<ImgStateDto, String> {
    let data = std::fs::read(&path).map_err(|e| format!("Failed to read {path}: {e}"))?;
    let mut guard = state.inner.lock().map_err(|e| e.to_string())?;
    let archive = guard
        .as_mut()
        .ok_or_else(|| "No IMG archive is open".to_string())?;
    let entry_name = archive
        .entries
        .get(index)
        .map(|e| e.name.clone())
        .unwrap_or_else(|| format!("#{index}"));
    before_write_img_entry(current_gta_root(&cat_state).as_deref(), archive, &entry_name)?;
    archive
        .replace_entry(index, &data)
        .map_err(|e| e.to_string())?;
    let dto = ImgStateDto::from_archive(archive);
    record_change(
        current_gta_root(&cat_state).as_deref(),
        "img",
        "Substituir no IMG",
        format!("Substituído {} em {}", entry_name, dto.img_name),
        Some(format!("Origem: {path} ({} bytes)", data.len())),
        false,
        vec![make_img_entry_target(&archive.img_path, &entry_name)],
    );
    Ok(dto)
}

#[tauri::command(async)]
pub fn img_rename_entry(
    state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
    index: usize,
    new_name: String,
) -> Result<ImgStateDto, String> {
    let mut guard = state.inner.lock().map_err(|e| e.to_string())?;
    let archive = guard
        .as_mut()
        .ok_or_else(|| "No IMG archive is open".to_string())?;
    let old_name = archive
        .entries
        .get(index)
        .map(|e| e.name.clone())
        .unwrap_or_else(|| format!("#{index}"));
    let root = current_gta_root(&cat_state);
    before_write_img_entry(root.as_deref(), archive, &old_name)?;
    before_write_img_entry(root.as_deref(), archive, &new_name)?;
    archive
        .rename_entry(index, &new_name)
        .map_err(|e| e.to_string())?;
    let dto = ImgStateDto::from_archive(archive);
    record_change(
        current_gta_root(&cat_state).as_deref(),
        "img",
        "Renomear no IMG",
        format!("Renomeado {} → {} em {}", old_name, new_name, dto.img_name),
        None,
        false,
        vec![make_img_entry_target(&archive.img_path, &new_name)],
    );
    Ok(dto)
}

#[tauri::command(async)]
pub fn img_remove_entries(
    state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
    mut indices: Vec<usize>,
) -> Result<ImgStateDto, String> {
    let mut guard = state.inner.lock().map_err(|e| e.to_string())?;
    let archive = guard
        .as_mut()
        .ok_or_else(|| "No IMG archive is open".to_string())?;
    indices.sort_unstable();
    indices.dedup();
    let removed_names: Vec<String> = indices
        .iter()
        .filter_map(|&idx| archive.entries.get(idx).map(|e| e.name.clone()))
        .collect();
    let root = current_gta_root(&cat_state);
    for name in &removed_names {
        before_write_img_entry(root.as_deref(), archive, name)?;
    }
    for idx in indices.into_iter().rev() {
        archive.remove_entry(idx).map_err(|e| e.to_string())?;
    }
    let dto = ImgStateDto::from_archive(archive);
    let preview = removed_names.iter().take(6).cloned().collect::<Vec<_>>().join(", ");
    record_change(
        current_gta_root(&cat_state).as_deref(),
        "img",
        "Remover do IMG",
        format!(
            "Removido(s) {} arquivo(s) de {}",
            removed_names.len(),
            dto.img_name
        ),
        Some(if removed_names.len() > 6 {
            format!("{preview} e mais {}", removed_names.len() - 6)
        } else {
            preview
        }),
        false,
        vec![make_file_target(&archive.img_path)],
    );
    Ok(dto)
}

#[tauri::command(async)]
pub fn img_extract_entry(
    state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
    index: usize,
    dest_path: String,
) -> Result<(), String> {
    let guard = state.inner.lock().map_err(|e| e.to_string())?;
    let archive = guard
        .as_ref()
        .ok_or_else(|| "No IMG archive is open".to_string())?;
    let entry_name = archive
        .entries
        .get(index)
        .map(|e| e.name.clone())
        .unwrap_or_else(|| format!("#{index}"));
    let pb = PathBuf::from(&dest_path);
    archive
        .extract_entry(index, &pb)
        .map_err(|e| e.to_string())?;
    record_change(
        current_gta_root(&cat_state).as_deref(),
        "img",
        "Extrair do IMG",
        format!("Extraído {entry_name}"),
        None,
        false,
        vec![make_file_target(&pb)],
    );
    Ok(())
}

#[tauri::command(async)]
pub fn img_extract_entries(
    state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
    indices: Vec<usize>,
    dest_dir: String,
) -> Result<usize, String> {
    let guard = state.inner.lock().map_err(|e| e.to_string())?;
    let archive = guard
        .as_ref()
        .ok_or_else(|| "No IMG archive is open".to_string())?;
    let dir = PathBuf::from(&dest_dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut count = 0usize;
    for idx in indices {
        if let Some(entry) = archive.entries.get(idx) {
            let out = dir.join(&entry.name);
            archive
                .extract_entry(idx, &out)
                .map_err(|e| e.to_string())?;
            count += 1;
        }
    }
    record_change(
        current_gta_root(&cat_state).as_deref(),
        "img",
        "Extrair do IMG",
        format!("Extraído(s) {count} arquivo(s) para pasta"),
        None,
        false,
        vec![make_file_target(&dir)],
    );
    Ok(count)
}

#[tauri::command(async)]
pub fn img_check_integrity(state: State<'_, ImgState>) -> Result<ImgIntegrityReport, String> {
    let guard = state.inner.lock().map_err(|e| e.to_string())?;
    let archive = guard
        .as_ref()
        .ok_or_else(|| "No IMG archive is open".to_string())?;
    archive.check_integrity().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn img_rebuild(
    state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
) -> Result<(ImgStateDto, ImgIntegrityReport), String> {
    let gta_root = current_gta_root(&cat_state);
    let mut archive = {
        let guard = state.inner.lock().map_err(|e| e.to_string())?;
        guard
            .as_ref()
            .cloned()
            .ok_or_else(|| "No IMG archive is open".to_string())?
    };

    let (rebuilt_archive, report) =
        tauri::async_runtime::spawn_blocking(move || -> Result<(ImgArchive, ImgIntegrityReport), String> {
            let report = archive.rebuild().map_err(|e| e.to_string())?;
            Ok((archive, report))
        })
        .await
        .map_err(|e| e.to_string())??;

    let dto = ImgStateDto::from_archive(&rebuilt_archive);
    let img_path = rebuilt_archive.img_path.clone();
    let mut guard = state.inner.lock().map_err(|e| e.to_string())?;
    *guard = Some(rebuilt_archive);
    record_change(
        gta_root.as_deref(),
        "img",
        "Rebuild IMG",
        format!("Reconstruído {} ({} entradas)", dto.img_name, dto.entry_count),
        Some(format!("Tamanho final: {} bytes", dto.file_size)),
        false,
        vec![make_file_target(&img_path)],
    );
    Ok((dto, report))
}

#[tauri::command]
pub async fn batch_mass_export(
    cat_state: State<'_, CatalogState>,
    options: MassExportOptions,
) -> Result<BatchSummary, String> {
    let gta_root = current_gta_root(&cat_state);
    let out_dir = PathBuf::from(&options.output_root);
    let summary = tauri::async_runtime::spawn_blocking(move || run_mass_export(&options))
        .await
        .map_err(|e| e.to_string())??;
    record_change(
        gta_root.as_deref(),
        "batch",
        "Exportação em Massa",
        format!(
            "Exportação em massa concluída ({} arquivo(s), {} textura(s))",
            summary.files_processed, summary.textures_processed
        ),
        None,
        false,
        vec![make_file_target(&out_dir)],
    );
    Ok(summary)
}

#[tauri::command]
pub async fn batch_mass_convert(
    cat_state: State<'_, CatalogState>,
    options: MassConvertOptions,
) -> Result<BatchSummary, String> {
    let gta_root = current_gta_root(&cat_state);
    let out_dir = PathBuf::from(&options.output_root);
    let summary = tauri::async_runtime::spawn_blocking(move || run_mass_convert(&options))
        .await
        .map_err(|e| e.to_string())??;
    record_change(
        gta_root.as_deref(),
        "batch",
        "Conversão em Massa",
        format!(
            "Conversão em massa de TXDs ({} arquivo(s), {} textura(s))",
            summary.files_processed, summary.textures_processed
        ),
        None,
        false,
        vec![make_file_target(&out_dir)],
    );
    Ok(summary)
}

#[tauri::command]
pub async fn batch_mass_build(
    cat_state: State<'_, CatalogState>,
    options: MassBuildOptions,
) -> Result<BatchSummary, String> {
    let gta_root = current_gta_root(&cat_state);
    let out_dir = PathBuf::from(&options.output_root);
    let summary = tauri::async_runtime::spawn_blocking(move || run_mass_build(&options))
        .await
        .map_err(|e| e.to_string())??;
    record_change(
        gta_root.as_deref(),
        "batch",
        "Criação em Massa (TXD)",
        format!(
            "Criação em massa de TXDs ({} arquivo(s), {} textura(s))",
            summary.files_processed, summary.textures_processed
        ),
        None,
        false,
        vec![make_file_target(&out_dir)],
    );
    Ok(summary)
}

/// Inspect & cache a `.txd` entry directly inside the open `.img` so the IMG Explorer tree
/// can expand its textures inline and display properties without disturbing the TXD Editor session.
#[tauri::command(async)]
pub fn img_inspect_txd_entry(
    entry_index: usize,
    tolerant: bool,
    img_state: State<'_, ImgState>,
    cache_state: State<'_, ImgTxdPreviewState>,
) -> Result<ImgTxdInfoDto, String> {
    let (img_path, entry_name, bytes) = {
        let guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let img = guard
            .as_ref()
            .ok_or_else(|| "Nenhum arquivo IMG está aberto.".to_string())?;
        let entry = img
            .entries
            .get(entry_index)
            .ok_or_else(|| format!("Entrada IMG #{entry_index} inválida."))?;
        let bytes = img.read_entry_bytes(entry_index).map_err(|e| e.to_string())?;
        (img.img_path.display().to_string(), entry.name.clone(), bytes)
    };

    let doc = TexDictionary::from_bytes(
        &bytes,
        TxdReadOptions {
            tolerant_block_lengths: tolerant,
        },
    )
    .map_err(|e| e.to_string())?;

    let platform_id = doc.platform.to_id();
    let dto = ImgTxdInfoDto {
        entry_index,
        entry_name,
        platform_id,
        platform_name: doc.platform.display_name().to_string(),
        rw_version: doc.rw_version.display_string(),
        rw_version_hex: format!("0x{:08X}", doc.rw_version.to_raw()),
        game_preset: doc.rw_version.guess_game_preset(platform_id).to_string(),
        warnings: doc.warnings.clone(),
        textures: doc
            .textures
            .iter()
            .enumerate()
            .map(|(idx, t)| TextureMetaDto::from_texture(idx, t))
            .collect(),
    };

    let mut cache = cache_state.inner.lock().map_err(|e| e.to_string())?;
    cache.insert((img_path, entry_index), doc);
    Ok(dto)
}

/// Fast binary RGBA transfer for a texture preview inside an expanded IMG `.txd` tree node:
/// Layout: `[width: u32 LE][height: u32 LE][rgba bytes...]`.
#[tauri::command(async)]
pub fn img_get_txd_texture_rgba(
    entry_index: usize,
    tex_index: usize,
    mip_level: usize,
    mode: String,
    img_state: State<'_, ImgState>,
    cache_state: State<'_, ImgTxdPreviewState>,
) -> Result<Response, String> {
    let img_path = {
        let guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let img = guard
            .as_ref()
            .ok_or_else(|| "Nenhum arquivo IMG está aberto.".to_string())?;
        img.img_path.display().to_string()
    };

    // Fetch from LRU cache or parse on demand if evicted
    let doc = {
        let cache = cache_state.inner.lock().map_err(|e| e.to_string())?;
        cache.map.get(&(img_path.clone(), entry_index)).cloned()
    };

    let doc = match doc {
        Some(d) => d,
        None => {
            let bytes = {
                let guard = img_state.inner.lock().map_err(|e| e.to_string())?;
                let img = guard
                    .as_ref()
                    .ok_or_else(|| "Nenhum arquivo IMG está aberto.".to_string())?;
                img.read_entry_bytes(entry_index).map_err(|e| e.to_string())?
            };
            let parsed = TexDictionary::from_bytes(&bytes, TxdReadOptions::default())
                .map_err(|e| e.to_string())?;
            let mut cache = cache_state.inner.lock().map_err(|e| e.to_string())?;
            cache.insert((img_path, entry_index), parsed.clone());
            parsed
        }
    };

    let tex = doc
        .textures
        .get(tex_index)
        .ok_or_else(|| format!("Textura #{tex_index} não encontrada."))?;
    let mip = tex
        .mipmaps
        .get(mip_level)
        .or_else(|| tex.mipmaps.first())
        .ok_or_else(|| "Mipmap indisponível.".to_string())?;

    let pixels: Vec<u8> = match mode.as_str() {
        "alpha" => extract_alpha_as_grayscale_rgba(&mip.rgba),
        "rgb" => {
            let mut out = mip.rgba.clone();
            for px in out.chunks_exact_mut(4) {
                px[3] = 255;
            }
            out
        }
        _ => mip.rgba.clone(),
    };

    let mut buf = Vec::with_capacity(8 + pixels.len());
    buf.extend_from_slice(&mip.width.to_le_bytes());
    buf.extend_from_slice(&mip.height.to_le_bytes());
    buf.extend_from_slice(&pixels);
    Ok(Response::new(buf))
}

/// Compare the currently open IMG archive against the embedded GTA SA vanilla CRC32 manifest
/// (or a user-provided custom `.tsv` snapshot). Runs off the UI thread via `spawn_blocking`.
#[tauri::command]
pub async fn img_compare_with_vanilla(
    state: State<'_, ImgState>,
    custom_manifest_path: Option<String>,
) -> Result<ImgVanillaDiffReport, String> {
    let archive = {
        let guard = state.inner.lock().map_err(|e| e.to_string())?;
        guard
            .as_ref()
            .cloned()
            .ok_or_else(|| "Nenhum arquivo IMG aberto.".to_string())?
    };

    tauri::async_runtime::spawn_blocking(move || {
        let custom_ref = custom_manifest_path.as_deref().map(Path::new);
        compare_img_with_manifest(&archive, custom_ref)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Generate a lightweight `.tsv` reference snapshot from a single `.img` file or a folder of `.img`s.
#[tauri::command]
pub async fn img_create_reference_snapshot(
    source_path: String,
    out_path: String,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    let gta_root = current_gta_root(&cat_state);
    let src_clone = source_path.clone();
    let out_clone = out_path.clone();

    let (img_cnt, ent_cnt) = tauri::async_runtime::spawn_blocking(move || {
        generate_reference_snapshot(Path::new(&src_clone), Path::new(&out_clone))
    })
    .await
    .map_err(|e| e.to_string())??;

    let msg = format!(
        "Snapshot de referência gerado ({img_cnt} IMG(s), {ent_cnt} entradas assinadas com CRC32)"
    );
    record_change(
        gta_root.as_deref(),
        "img",
        "Gerar Snapshot IMG",
        msg.clone(),
        Some(format!("Origem: {source_path}")),
        false,
        vec![make_file_target(Path::new(&out_path))],
    );
    Ok(msg)
}
