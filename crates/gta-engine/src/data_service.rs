use std::fs;
use std::path::{Path, PathBuf};

use gta_formats::{
    parse_carcols_dat, parse_carmods_dat, parse_data_group_file, parse_handling_cfg,
    parse_ped_dat, parse_peds_ide, parse_pedstats_dat, parse_popcycle_dat, parse_shopping_dat,
    parse_vehicles_ide, serialize_carcols_dat, serialize_data_group_file, serialize_handling_cfg,
    serialize_ped_dat, serialize_peds_ide, serialize_pedstats_dat, serialize_popcycle_dat,
    serialize_shopping_dat, serialize_vehicles_ide, CarColsFile, CarColor, CarColorVariation,
    CarmodsFile, DataGroupFile, DataGroupKind, HandlingFile, MeleeDatFile, PedIdeFile,
    PedRelationsFile, PedStatsFile, PopCycleFile, ShoppingDatFile, ShoppingItem, VehiclesIdeFile,
    WeaponDatFile,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::history::{make_file_target, record_change};
use crate::modloader::{
    display_rel, ensure_backup, modloader_mod_root, resolve_data_read_path, write_modloader_file,
    SaveTarget,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveOutcome {
    pub saved_path: String,
    pub rel_path: String,
    pub via_modloader: bool,
    pub backup_path: Option<String>,
    pub updated_fields: Vec<String>,
    pub summary: String,
}

/// Apply a partial JSON object patch onto any strongly-typed Rust struct.
/// Rejects unknown field names so AI agents get clear feedback instead of silent typos.
pub fn apply_json_patch<T: Serialize + DeserializeOwned>(
    target: &mut T,
    patch: &Value,
) -> Result<Vec<String>, String> {
    let patch_map = patch
        .as_object()
        .ok_or_else(|| "O campo `patch` deve ser um objeto JSON com pares chave/valor.".to_string())?;
    let mut obj = serde_json::to_value(&*target)
        .map_err(|e| format!("Falha interna ao serializar registro: {e}"))?;
    let obj_map = obj
        .as_object_mut()
        .ok_or_else(|| "Registro alvo não é um objeto serializável.".to_string())?;

    let mut updated = Vec::new();
    for (k, v) in patch_map {
        if !obj_map.contains_key(k) {
            let valid_keys: Vec<&str> = obj_map.keys().map(|s| s.as_str()).collect();
            return Err(format!(
                "Campo desconhecido '{k}' no patch. Campos válidos: {}",
                valid_keys.join(", ")
            ));
        }
        obj_map.insert(k.clone(), v.clone());
        updated.push(k.clone());
    }

    let next: T = serde_json::from_value(obj)
        .map_err(|e| format!("Tipo inválido em um dos campos do patch: {e}"))?;
    *target = next;
    Ok(updated)
}

fn read_text_lossy(path: &Path) -> Result<String, String> {
    let bytes =
        fs::read(path).map_err(|e| format!("Falha ao ler {}: {e}", path.display()))?;
    match String::from_utf8(bytes.clone()) {
        Ok(s) => Ok(s),
        Err(_) => Ok(bytes.iter().map(|&b| b as char).collect()),
    }
}

fn save_data_bytes(
    gta_root: &Path,
    rel_path: &str,
    bytes: &[u8],
    target: &SaveTarget,
    category: &str,
    action: &str,
    summary: String,
    updated_fields: Vec<String>,
    allow_direct: bool,
) -> Result<SaveOutcome, String> {
    if !target.is_modloader() && !allow_direct {
        return Err(
            "Escrita direta nos arquivos originais está desabilitada nesta sessão. Use save_mode='modloader' (padrão seguro)."
                .to_string(),
        );
    }

    match target {
        SaveTarget::ModLoader { mod_folder } => {
            let ml_root = modloader_mod_root(gta_root, mod_folder.as_deref())?;
            let dest = crate::modloader::join_rel(&ml_root, rel_path);
            let rel = write_modloader_file(gta_root, &dest, bytes)?;
            record_change(
                Some(gta_root),
                category,
                action,
                summary.clone(),
                Some(format!("Campos: {}", updated_fields.join(", "))),
                true,
                Some("mcp"),
                vec![make_file_target(&dest, None)],
            );
            Ok(SaveOutcome {
                saved_path: dest.display().to_string(),
                rel_path: rel,
                via_modloader: true,
                backup_path: None,
                updated_fields,
                summary,
            })
        }
        SaveTarget::Direct => {
            let dest = crate::modloader::join_rel(gta_root, rel_path);
            let bak = ensure_backup(&dest)?;
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Falha ao criar diretório {}: {e}", parent.display()))?;
            }
            fs::write(&dest, bytes)
                .map_err(|e| format!("Falha ao gravar {}: {e}", dest.display()))?;
            let rel = display_rel(gta_root, &dest);
            record_change(
                Some(gta_root),
                category,
                action,
                summary.clone(),
                Some(format!("Campos: {}", updated_fields.join(", "))),
                false,
                Some("mcp"),
                vec![make_file_target(&dest, None)],
            );
            Ok(SaveOutcome {
                saved_path: dest.display().to_string(),
                rel_path: rel,
                via_modloader: false,
                backup_path: bak.map(|b| b.display().to_string()),
                updated_fields,
                summary,
            })
        }
    }
}

// =========================================================================
// 1. HANDLING.CFG
// =========================================================================

pub fn load_handling(
    gta_root: &Path,
    prefer_modloader: bool,
    mod_folder: Option<&str>,
) -> Result<(HandlingFile, PathBuf, bool), String> {
    let (path, from_ml) =
        resolve_data_read_path(gta_root, "data/handling.cfg", prefer_modloader, mod_folder);
    let content = read_text_lossy(&path)?;
    let mut parsed = parse_handling_cfg(&content, &path.display().to_string())?;
    parsed.loaded_from_modloader = from_ml;
    Ok((parsed, path, from_ml))
}

pub fn patch_handling(
    gta_root: &Path,
    vehicle_identifier: &str,
    section: Option<&str>,
    patch: &Value,
    target: &SaveTarget,
    allow_direct: bool,
) -> Result<SaveOutcome, String> {
    let (mut file, _, _) = load_handling(gta_root, true, Some(target.folder_name()))?;
    let sec = section.unwrap_or("standard").trim().to_ascii_lowercase();
    let updated = match sec.as_str() {
        "standard" | "car" | "cars" => {
            let entry = file
                .vehicles
                .iter_mut()
                .find(|v| v.vehicle_identifier.eq_ignore_ascii_case(vehicle_identifier))
                .ok_or_else(|| {
                    format!("Veículo '{vehicle_identifier}' não encontrado na seção padrão de handling.cfg.")
                })?;
            apply_json_patch(entry, patch)?
        }
        "bike" | "bikes" => {
            let entry = file
                .bikes
                .iter_mut()
                .find(|v| v.vehicle_identifier.eq_ignore_ascii_case(vehicle_identifier))
                .ok_or_else(|| format!("Moto '{vehicle_identifier}' não encontrada na seção bikes de handling.cfg."))?;
            apply_json_patch(entry, patch)?
        }
        "boat" | "boats" => {
            let entry = file
                .boats
                .iter_mut()
                .find(|v| v.vehicle_identifier.eq_ignore_ascii_case(vehicle_identifier))
                .ok_or_else(|| format!("Barco '{vehicle_identifier}' não encontrado na seção boats de handling.cfg."))?;
            apply_json_patch(entry, patch)?
        }
        "flying" | "plane" | "heli" => {
            let entry = file
                .flying
                .iter_mut()
                .find(|v| v.vehicle_identifier.eq_ignore_ascii_case(vehicle_identifier))
                .ok_or_else(|| format!("Aeronave '{vehicle_identifier}' não encontrada na seção flying de handling.cfg."))?;
            apply_json_patch(entry, patch)?
        }
        other => {
            return Err(format!(
                "Seção handling.cfg inválida '{other}'. Use 'standard', 'bikes', 'boats' ou 'flying'."
            ));
        }
    };

    let serialized = serialize_handling_cfg(&file);
    save_data_bytes(
        gta_root,
        "data/handling.cfg",
        serialized.as_bytes(),
        target,
        "data_handling",
        "Patch handling.cfg (MCP)",
        format!("Atualizado handling de {vehicle_identifier} ({sec})"),
        updated,
        allow_direct,
    )
}

// =========================================================================
// 2. VEHICLES.IDE
// =========================================================================

pub fn load_vehicles_ide(
    gta_root: &Path,
    prefer_modloader: bool,
    mod_folder: Option<&str>,
) -> Result<(VehiclesIdeFile, PathBuf, bool), String> {
    let (path, from_ml) =
        resolve_data_read_path(gta_root, "data/vehicles.ide", prefer_modloader, mod_folder);
    let content = read_text_lossy(&path)?;
    let mut parsed = parse_vehicles_ide(&content, &path.display().to_string())?;
    parsed.loaded_from_modloader = from_ml;
    Ok((parsed, path, from_ml))
}

pub fn patch_vehicles_ide(
    gta_root: &Path,
    vehicle_query: &str,
    patch: &Value,
    target: &SaveTarget,
    allow_direct: bool,
) -> Result<SaveOutcome, String> {
    let (mut file, _, _) = load_vehicles_ide(gta_root, true, Some(target.folder_name()))?;
    let id_opt = vehicle_query.trim().parse::<u32>().ok();
    let entry = file
        .vehicles
        .iter_mut()
        .find(|v| {
            id_opt == Some(v.id)
                || v.model_name.eq_ignore_ascii_case(vehicle_query)
                || v.game_name.eq_ignore_ascii_case(vehicle_query)
        })
        .ok_or_else(|| format!("Veículo '{vehicle_query}' não encontrado em data/vehicles.ide."))?;
    let label = format!("#{} {}", entry.id, entry.model_name);
    let updated = apply_json_patch(entry, patch)?;
    let serialized = serialize_vehicles_ide(&file);
    save_data_bytes(
        gta_root,
        "data/vehicles.ide",
        serialized.as_bytes(),
        target,
        "data_vehicles_ide",
        "Patch vehicles.ide (MCP)",
        format!("Atualizado vehicles.ide para {label}"),
        updated,
        allow_direct,
    )
}

// =========================================================================
// 3. CARCOLS.DAT & CARMODS.DAT
// =========================================================================

pub fn load_carcols(
    gta_root: &Path,
    prefer_modloader: bool,
    mod_folder: Option<&str>,
) -> Result<(CarColsFile, PathBuf, bool), String> {
    let (path, from_ml) =
        resolve_data_read_path(gta_root, "data/carcols.dat", prefer_modloader, mod_folder);
    let content = read_text_lossy(&path)?;
    let parsed = parse_carcols_dat(&content, path.display().to_string(), None, from_ml);
    Ok((parsed, path, from_ml))
}

#[derive(Debug, Clone, Deserialize)]
pub struct CarColsPatchInput {
    /// Optional new palette color to append `{ r, g, b, name?, radio_voice? }`.
    pub add_palette_color: Option<(u8, u8, u8, Option<String>)>,
    /// Optional vehicle name whose variations should be replaced or appended.
    pub vehicle_name: Option<String>,
    /// Replace all variations for `vehicle_name` (each variation is a list of 2 or 4 color IDs).
    pub set_variations: Option<Vec<Vec<usize>>>,
    /// Append a single variation (e.g. `[0, 3]` or `[0, 3, 1, 1]`) to `vehicle_name`.
    pub add_variation: Option<Vec<usize>>,
}

pub fn patch_carcols(
    gta_root: &Path,
    input: CarColsPatchInput,
    target: &SaveTarget,
    allow_direct: bool,
) -> Result<SaveOutcome, String> {
    let (mut file, _, _) = load_carcols(gta_root, true, Some(target.folder_name()))?;
    let mut updated = Vec::new();

    if let Some((r, g, b, name_opt)) = input.add_palette_color {
        let next_id = file.colors.iter().map(|c| c.id).max().map(|m| m + 1).unwrap_or(0);
        let name = name_opt.unwrap_or_else(|| format!("Custom #{next_id}"));
        let hex = format!("#{r:02X}{g:02X}{b:02X}");
        file.colors.push(CarColor {
            id: next_id,
            r,
            g,
            b,
            name,
            radio_voice: "custom".to_string(),
            hex,
        });
        updated.push(format!("palette_add:#{next_id}"));
    }

    if let Some(veh_name) = input.vehicle_name {
        let entry = file
            .cars
            .iter_mut()
            .find(|c| c.vehicle_name.eq_ignore_ascii_case(&veh_name))
            .ok_or_else(|| format!("Veículo '{veh_name}' não encontrado em carcols.dat."))?;
        if let Some(vars) = input.set_variations {
            entry.variations = vars
                .into_iter()
                .map(|colors| CarColorVariation { colors })
                .collect();
            updated.push(format!("{veh_name}.set_variations"));
        }
        if let Some(var) = input.add_variation {
            entry.variations.push(CarColorVariation { colors: var });
            updated.push(format!("{veh_name}.add_variation"));
        }
    }

    if updated.is_empty() {
        return Err("Nenhuma alteração especificada no patch de carcols.dat.".to_string());
    }

    let serialized = serialize_carcols_dat(&file);
    save_data_bytes(
        gta_root,
        "data/carcols.dat",
        serialized.as_bytes(),
        target,
        "data_carcols",
        "Patch carcols.dat (MCP)",
        format!("Atualizado carcols.dat ({})", updated.join(", ")),
        updated,
        allow_direct,
    )
}

pub fn load_carmods(
    gta_root: &Path,
    prefer_modloader: bool,
    mod_folder: Option<&str>,
) -> Result<(CarmodsFile, PathBuf, bool), String> {
    let (path, from_ml) =
        resolve_data_read_path(gta_root, "data/carmods.dat", prefer_modloader, mod_folder);
    let content = read_text_lossy(&path)?;
    let parsed = parse_carmods_dat(&content)?;
    Ok((parsed, path, from_ml))
}

// =========================================================================
// 4. CARGRP.DAT & PEDGRP.DAT
// =========================================================================

pub fn load_group_file(
    gta_root: &Path,
    kind: DataGroupKind,
    prefer_modloader: bool,
    mod_folder: Option<&str>,
) -> Result<(DataGroupFile, PathBuf, bool), String> {
    let rel = match kind {
        DataGroupKind::Cargrp => "data/cargrp.dat",
        DataGroupKind::Pedgrp => "data/pedgrp.dat",
    };
    let (path, from_ml) = resolve_data_read_path(gta_root, rel, prefer_modloader, mod_folder);
    let content = read_text_lossy(&path)?;
    let parsed = parse_data_group_file(&content, kind, path.display().to_string(), None, from_ml);
    Ok((parsed, path, from_ml))
}

pub fn patch_group_file(
    gta_root: &Path,
    kind: DataGroupKind,
    group_query: &str,
    set_members: Option<Vec<String>>,
    add_members: Option<Vec<String>>,
    remove_members: Option<Vec<String>>,
    target: &SaveTarget,
    allow_direct: bool,
) -> Result<SaveOutcome, String> {
    let (mut file, _, _) = load_group_file(gta_root, kind, true, Some(target.folder_name()))?;
    let idx_opt = group_query.trim().parse::<usize>().ok();
    let q_low = group_query.to_ascii_lowercase();
    let row = file
        .groups
        .iter_mut()
        .find(|g| {
            idx_opt == Some(g.index)
                || g.comment.eq_ignore_ascii_case(group_query)
                || g.label_pt.eq_ignore_ascii_case(group_query)
                || g.comment.to_ascii_lowercase().contains(&q_low)
                || g.label_pt.to_ascii_lowercase().contains(&q_low)
        })
        .ok_or_else(|| format!("Grupo '{group_query}' não encontrado."))?;

    if let Some(list) = set_members {
        row.members = list;
    }
    if let Some(adds) = add_members {
        for a in adds {
            if !row.members.iter().any(|m| m.eq_ignore_ascii_case(&a)) {
                row.members.push(a);
            }
        }
    }
    if let Some(rems) = remove_members {
        row.members
            .retain(|m| !rems.iter().any(|r| r.eq_ignore_ascii_case(m)));
    }

    let group_label = format!("#{} {}", row.index, row.label_pt);
    let rel = match kind {
        DataGroupKind::Cargrp => "data/cargrp.dat",
        DataGroupKind::Pedgrp => "data/pedgrp.dat",
    };
    let serialized = serialize_data_group_file(&file);
    save_data_bytes(
        gta_root,
        rel,
        serialized.as_bytes(),
        target,
        "data_groups",
        "Patch cargrp/pedgrp (MCP)",
        format!("Atualizado grupo {group_label} em {rel}"),
        vec![group_label],
        allow_direct,
    )
}

// =========================================================================
// 5. PEDS.IDE, PEDSTATS.DAT, PED.DAT, POPCYCLE.DAT
// =========================================================================

pub fn load_peds_ide(
    gta_root: &Path,
    prefer_modloader: bool,
    mod_folder: Option<&str>,
) -> Result<(PedIdeFile, PathBuf, bool), String> {
    let (path, from_ml) =
        resolve_data_read_path(gta_root, "data/peds.ide", prefer_modloader, mod_folder);
    let content = read_text_lossy(&path)?;
    let parsed = parse_peds_ide(&content, path.display().to_string(), None, from_ml);
    Ok((parsed, path, from_ml))
}

pub fn patch_peds_ide(
    gta_root: &Path,
    ped_query: &str,
    patch: &Value,
    target: &SaveTarget,
    allow_direct: bool,
) -> Result<SaveOutcome, String> {
    let (mut file, _, _) = load_peds_ide(gta_root, true, Some(target.folder_name()))?;
    let id_opt = ped_query.trim().parse::<u32>().ok();
    let entry = file
        .entries
        .iter_mut()
        .find(|p| id_opt == Some(p.id) || p.model_name.eq_ignore_ascii_case(ped_query))
        .ok_or_else(|| format!("Pedestre '{ped_query}' não encontrado em data/peds.ide."))?;
    let label = format!("#{} {}", entry.id, entry.model_name);
    let updated = apply_json_patch(entry, patch)?;
    let serialized = serialize_peds_ide(&file);
    save_data_bytes(
        gta_root,
        "data/peds.ide",
        serialized.as_bytes(),
        target,
        "data_peds",
        "Patch peds.ide (MCP)",
        format!("Atualizado peds.ide para {label}"),
        updated,
        allow_direct,
    )
}

pub fn load_ped_stats(
    gta_root: &Path,
    prefer_modloader: bool,
    mod_folder: Option<&str>,
) -> Result<(PedStatsFile, PathBuf, bool), String> {
    let (path, from_ml) =
        resolve_data_read_path(gta_root, "data/pedstats.dat", prefer_modloader, mod_folder);
    let content = read_text_lossy(&path)?;
    let parsed = parse_pedstats_dat(&content, path.display().to_string(), None, from_ml);
    Ok((parsed, path, from_ml))
}

pub fn patch_ped_stats(
    gta_root: &Path,
    stat_name: &str,
    patch: &Value,
    target: &SaveTarget,
    allow_direct: bool,
) -> Result<SaveOutcome, String> {
    let (mut file, _, _) = load_ped_stats(gta_root, true, Some(target.folder_name()))?;
    let entry = file
        .entries
        .iter_mut()
        .find(|s| s.name.eq_ignore_ascii_case(stat_name))
        .ok_or_else(|| format!("Perfil '{stat_name}' não encontrado em data/pedstats.dat."))?;
    let updated = apply_json_patch(entry, patch)?;
    let serialized = serialize_pedstats_dat(&file);
    save_data_bytes(
        gta_root,
        "data/pedstats.dat",
        serialized.as_bytes(),
        target,
        "data_peds",
        "Patch pedstats.dat (MCP)",
        format!("Atualizado pedstats.dat para {stat_name}"),
        updated,
        allow_direct,
    )
}

pub fn load_ped_relations(
    gta_root: &Path,
    prefer_modloader: bool,
    mod_folder: Option<&str>,
) -> Result<(PedRelationsFile, PathBuf, bool), String> {
    let (path, from_ml) =
        resolve_data_read_path(gta_root, "data/ped.dat", prefer_modloader, mod_folder);
    let content = read_text_lossy(&path)?;
    let parsed = parse_ped_dat(&content, path.display().to_string(), None, from_ml);
    Ok((parsed, path, from_ml))
}

pub fn patch_ped_relations(
    gta_root: &Path,
    ped_type: &str,
    patch: &Value,
    target: &SaveTarget,
    allow_direct: bool,
) -> Result<SaveOutcome, String> {
    let (mut file, _, _) = load_ped_relations(gta_root, true, Some(target.folder_name()))?;
    let entry = file
        .groups
        .iter_mut()
        .find(|g| g.ped_type.eq_ignore_ascii_case(ped_type))
        .ok_or_else(|| format!("Tipo de pedestre '{ped_type}' não encontrado em data/ped.dat."))?;
    let updated = apply_json_patch(entry, patch)?;
    let serialized = serialize_ped_dat(&file);
    save_data_bytes(
        gta_root,
        "data/ped.dat",
        serialized.as_bytes(),
        target,
        "data_peds",
        "Patch ped.dat (MCP)",
        format!("Atualizado relações em ped.dat para {ped_type}"),
        updated,
        allow_direct,
    )
}

pub fn load_popcycle(
    gta_root: &Path,
    prefer_modloader: bool,
    mod_folder: Option<&str>,
) -> Result<(PopCycleFile, PathBuf, bool), String> {
    let (path, from_ml) =
        resolve_data_read_path(gta_root, "data/popcycle.dat", prefer_modloader, mod_folder);
    let content = read_text_lossy(&path)?;
    let parsed = parse_popcycle_dat(&content, path.display().to_string(), None, from_ml);
    Ok((parsed, path, from_ml))
}

pub fn patch_popcycle(
    gta_root: &Path,
    zone_query: &str,
    schedule: &str,
    time_slot_index: usize,
    patch: &Value,
    target: &SaveTarget,
    allow_direct: bool,
) -> Result<SaveOutcome, String> {
    let (mut file, _, _) = load_popcycle(gta_root, true, Some(target.folder_name()))?;
    let q_low = zone_query.to_ascii_lowercase();
    let zone = file
        .zones
        .iter_mut()
        .find(|z| {
            z.zone_key.eq_ignore_ascii_case(zone_query)
                || z.label_pt.eq_ignore_ascii_case(zone_query)
                || z.zone_key.to_ascii_lowercase().contains(&q_low)
                || z.label_pt.to_ascii_lowercase().contains(&q_low)
        })
        .ok_or_else(|| format!("Zona '{zone_query}' não encontrada em data/popcycle.dat."))?;
    let rows = match schedule.trim().to_ascii_lowercase().as_str() {
        "weekday" | "week" | "semana" => &mut zone.weekday.rows,
        "weekend" | "fim_de_semana" => &mut zone.weekend.rows,
        other => {
            return Err(format!(
                "Schedule inválido '{other}'. Use 'weekday' ou 'weekend'."
            ))
        }
    };
    let rows_len = rows.len();
    let row = rows.get_mut(time_slot_index).ok_or_else(|| {
        format!("time_slot_index {time_slot_index} fora do intervalo (0..{rows_len}).")
    })?;
    let zone_name = zone.zone_key.clone();
    let updated = apply_json_patch(row, patch)?;
    let serialized = serialize_popcycle_dat(&file);
    save_data_bytes(
        gta_root,
        "data/popcycle.dat",
        serialized.as_bytes(),
        target,
        "data_popcycle",
        "Patch popcycle.dat (MCP)",
        format!("Atualizado popcycle de {zone_name} ({schedule} slot #{time_slot_index})"),
        updated,
        allow_direct,
    )
}

// =========================================================================
// 6. WEAPON.DAT & MELEE.DAT
// =========================================================================

pub fn load_weapon_dat(
    gta_root: &Path,
    prefer_modloader: bool,
    mod_folder: Option<&str>,
) -> Result<(WeaponDatFile, PathBuf, bool), String> {
    let (path, from_ml) =
        resolve_data_read_path(gta_root, "data/weapon.dat", prefer_modloader, mod_folder);
    let bytes = fs::read(&path).map_err(|e| format!("Falha ao ler {}: {e}", path.display()))?;
    let content = gta_formats::weapon_data::decode_weapon_bytes(&bytes);
    let mut parsed = WeaponDatFile::parse(&content, &path.display().to_string())?;
    parsed.loaded_from_modloader = from_ml;
    Ok((parsed, path, from_ml))
}

pub fn patch_weapon_dat(
    gta_root: &Path,
    weapon_type: &str,
    skill_level: Option<i32>,
    is_melee: bool,
    patch: &Value,
    target: &SaveTarget,
    allow_direct: bool,
) -> Result<SaveOutcome, String> {
    let (mut file, _, _) = load_weapon_dat(gta_root, true, Some(target.folder_name()))?;
    let updated = if is_melee {
        let entry = file
            .melee_weapons
            .iter_mut()
            .find(|w| w.weapon_type.eq_ignore_ascii_case(weapon_type))
            .ok_or_else(|| format!("Arma melee '{weapon_type}' não encontrada em weapon.dat."))?;
        apply_json_patch(entry, patch)?
    } else {
        let mut matched = 0usize;
        let mut fields = Vec::new();
        for w in &mut file.gun_weapons {
            if w.weapon_type.eq_ignore_ascii_case(weapon_type)
                && (skill_level.is_none() || skill_level == Some(w.skill_level))
            {
                fields = apply_json_patch(w, patch)?;
                matched += 1;
            }
        }
        if matched == 0 {
            return Err(format!(
                "Arma '{weapon_type}' (skill={skill_level:?}) não encontrada em weapon.dat."
            ));
        }
        fields
    };

    let serialized = file.to_string();
    let encoded = gta_formats::weapon_data::encode_weapon_bytes(&serialized);
    save_data_bytes(
        gta_root,
        "data/weapon.dat",
        &encoded,
        target,
        "data_weapon",
        "Patch weapon.dat (MCP)",
        format!("Atualizado weapon.dat para {weapon_type}"),
        updated,
        allow_direct,
    )
}

pub fn load_melee_dat(
    gta_root: &Path,
    prefer_modloader: bool,
    mod_folder: Option<&str>,
) -> Result<(MeleeDatFile, PathBuf, bool), String> {
    let (path, from_ml) =
        resolve_data_read_path(gta_root, "data/melee.dat", prefer_modloader, mod_folder);
    let content = read_text_lossy(&path)?;
    let mut parsed = MeleeDatFile::parse(&content, &path.display().to_string())?;
    parsed.loaded_from_modloader = from_ml;
    Ok((parsed, path, from_ml))
}

pub fn patch_melee_dat(
    gta_root: &Path,
    combo_name: &str,
    patch: &Value,
    target: &SaveTarget,
    allow_direct: bool,
) -> Result<SaveOutcome, String> {
    let (mut file, _, _) = load_melee_dat(gta_root, true, Some(target.folder_name()))?;
    let entry = file
        .combos
        .iter_mut()
        .find(|c| c.name.eq_ignore_ascii_case(combo_name))
        .ok_or_else(|| format!("Combo '{combo_name}' não encontrado em data/melee.dat."))?;
    let updated = apply_json_patch(entry, patch)?;
    let serialized = file.to_string();
    save_data_bytes(
        gta_root,
        "data/melee.dat",
        serialized.as_bytes(),
        target,
        "data_melee",
        "Patch melee.dat (MCP)",
        format!("Atualizado melee.dat para combo {combo_name}"),
        updated,
        allow_direct,
    )
}

// =========================================================================
// 7. SHOPPING.DAT
// =========================================================================

pub fn load_shopping_dat(
    gta_root: &Path,
    prefer_modloader: bool,
    mod_folder: Option<&str>,
) -> Result<(ShoppingDatFile, PathBuf, bool), String> {
    let (path, from_ml) =
        resolve_data_read_path(gta_root, "data/shopping.dat", prefer_modloader, mod_folder);
    let content = read_text_lossy(&path)?;
    let parsed = parse_shopping_dat(&content)?;
    Ok((parsed, path, from_ml))
}

#[derive(Debug, Clone, Deserialize)]
pub struct ShoppingPatchInput {
    pub shop_name: String,
    /// Action: `"update_item" | "add_item" | "remove_item" | "move_item"`
    pub action: String,
    pub item_name: Option<String>,
    pub target_shop_name: Option<String>,
    pub patch: Option<Value>,
    pub new_item: Option<ShoppingItem>,
}

pub fn patch_shopping_dat(
    gta_root: &Path,
    input: ShoppingPatchInput,
    target: &SaveTarget,
    allow_direct: bool,
) -> Result<SaveOutcome, String> {
    let (mut file, _, _) = load_shopping_dat(gta_root, true, Some(target.folder_name()))?;
    let act = input.action.trim().to_ascii_lowercase();
    let updated = match act.as_str() {
        "update_item" => {
            let item_name = input
                .item_name
                .as_deref()
                .ok_or_else(|| "Informe `item_name` para action='update_item'.".to_string())?;
            let patch = input
                .patch
                .as_ref()
                .ok_or_else(|| "Informe `patch` para action='update_item'.".to_string())?;
            let item = file
                .prices
                .iter_mut()
                .find(|i| {
                    i.name.eq_ignore_ascii_case(item_name)
                        || i.model_name
                            .as_deref()
                            .map(|m| m.eq_ignore_ascii_case(item_name))
                            .unwrap_or(false)
                })
                .ok_or_else(|| format!("Item '{item_name}' não encontrado na seção prices de shopping.dat."))?;
            apply_json_patch(item, patch)?
        }
        "add_item" => {
            let shop = file
                .shops
                .iter_mut()
                .find(|s| s.name.eq_ignore_ascii_case(&input.shop_name))
                .ok_or_else(|| format!("Loja '{}' não encontrada em shopping.dat.", input.shop_name))?;
            if let Some(new_item) = input.new_item {
                let added_name = new_item.name.clone();
                if !file.prices.iter().any(|p| p.name.eq_ignore_ascii_case(&added_name)) {
                    file.prices.push(new_item);
                }
                if !shop.items.iter().any(|i| i.eq_ignore_ascii_case(&added_name)) {
                    shop.items.push(added_name.clone());
                }
                vec![format!("add:{added_name}")]
            } else if let Some(iname) = input.item_name {
                if !shop.items.iter().any(|i| i.eq_ignore_ascii_case(&iname)) {
                    shop.items.push(iname.clone());
                }
                vec![format!("add:{iname}")]
            } else {
                return Err("Informe `new_item` ou `item_name` para action='add_item'.".to_string());
            }
        }
        "remove_item" => {
            let item_name = input
                .item_name
                .as_deref()
                .ok_or_else(|| "Informe `item_name` para action='remove_item'.".to_string())?;
            let shop = file
                .shops
                .iter_mut()
                .find(|s| s.name.eq_ignore_ascii_case(&input.shop_name))
                .ok_or_else(|| format!("Loja '{}' não encontrada em shopping.dat.", input.shop_name))?;
            let before = shop.items.len();
            shop.items.retain(|i| !i.eq_ignore_ascii_case(item_name));
            if shop.items.len() == before {
                return Err(format!("Item '{item_name}' não encontrado na loja '{}'.", input.shop_name));
            }
            vec![format!("remove:{item_name}")]
        }
        "move_item" => {
            let item_name = input
                .item_name
                .as_deref()
                .ok_or_else(|| "Informe `item_name` para action='move_item'.".to_string())?;
            let dst_name = input
                .target_shop_name
                .as_deref()
                .ok_or_else(|| "Informe `target_shop_name` para action='move_item'.".to_string())?;
            let src_idx = file
                .shops
                .iter()
                .position(|s| s.name.eq_ignore_ascii_case(&input.shop_name))
                .ok_or_else(|| format!("Loja origem '{}' não encontrada.", input.shop_name))?;
            let dst_idx = file
                .shops
                .iter()
                .position(|s| s.name.eq_ignore_ascii_case(dst_name))
                .ok_or_else(|| format!("Loja destino '{dst_name}' não encontrada."))?;
            let item_pos = file.shops[src_idx]
                .items
                .iter()
                .position(|i| i.eq_ignore_ascii_case(item_name))
                .ok_or_else(|| format!("Item '{item_name}' não encontrado na loja origem."))?;
            let moved = file.shops[src_idx].items.remove(item_pos);
            if !file.shops[dst_idx]
                .items
                .iter()
                .any(|i| i.eq_ignore_ascii_case(&moved))
            {
                file.shops[dst_idx].items.push(moved);
            }
            vec![format!("move:{item_name}:{}->{dst_name}", input.shop_name)]
        }
        other => {
            return Err(format!(
                "action inválido '{other}' para shopping.dat. Use 'update_item', 'add_item', 'remove_item' ou 'move_item'."
            ));
        }
    };

    let serialized = serialize_shopping_dat(&file);
    save_data_bytes(
        gta_root,
        "data/shopping.dat",
        serialized.as_bytes(),
        target,
        "data_shopping",
        "Patch shopping.dat (MCP)",
        format!("Atualizado shopping.dat ({}: {})", input.shop_name, act),
        updated,
        allow_direct,
    )
}
