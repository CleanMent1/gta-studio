use crate::float_fmt::F;
use std::path::Path;
use serde::{Deserialize, Serialize};

/// Decodes bytes that may contain Latin-1 (specifically the `£` symbol 0xA3) into a UTF-8 String.
pub fn decode_weapon_bytes(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

/// Encodes a UTF-8 string to bytes for GTA SA `weapon.dat`, encoding `£` as byte `0xA3`.
pub fn encode_weapon_bytes(content: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(content.len());
    for ch in content.chars() {
        if ch == '£' {
            bytes.push(0xA3);
        } else if (ch as u32) < 256 {
            bytes.push(ch as u8);
        } else {
            bytes.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }
    bytes
}

// ==========================================
// WEAPON.DAT STRUCTURES
// ==========================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MeleeWeaponEntry {
    pub weapon_type: String,
    pub fire_type: String,
    pub target_range: f32,
    pub weapon_range: f32,
    pub model_id1: i32,
    pub model_id2: i32,
    pub slot: i32,
    pub base_combo: String,
    pub num_combos: i32,
    pub flags: String,
    pub stealth_anim_grp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProjectileData {
    pub speed: f32,
    pub radius: f32,
    pub lifespan: f32,
    pub spread: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GunWeaponEntry {
    pub weapon_type: String,
    pub fire_type: String,
    pub target_range: f32,
    pub weapon_range: f32,
    pub model_id1: i32,
    pub model_id2: i32,
    pub slot: i32,
    pub anim_group: String,
    pub ammo_clip: i32,
    pub damage: i32,
    pub fire_offset_x: f32,
    pub fire_offset_y: f32,
    pub fire_offset_z: f32,
    pub skill_level: i32,
    pub req_stat_level: i32,
    pub accuracy: f32,
    pub move_speed: f32,
    pub anim_loop_start: i32,
    pub anim_loop_end: i32,
    pub anim_loop_fire: i32,
    pub anim_loop2_start: i32,
    pub anim_loop2_end: i32,
    pub anim_loop2_fire: i32,
    pub breakout_time: i32,
    pub flags: String,
    pub projectile: Option<ProjectileData>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AimOffsetEntry {
    pub anim_group: String,
    pub aim_x: f32,
    pub aim_z: f32,
    pub duck_x: f32,
    pub duck_z: f32,
    pub reload_a: i32,
    pub reload_b: i32,
    pub crouch_reload_a: i32,
    pub crouch_reload_b: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct WeaponDatFile {
    pub file_path: String,
    pub modloader_path: Option<String>,
    pub loaded_from_modloader: bool,
    pub melee_weapons: Vec<MeleeWeaponEntry>,
    pub gun_weapons: Vec<GunWeaponEntry>,
    pub aim_offsets: Vec<AimOffsetEntry>,
}

impl WeaponDatFile {
    pub fn parse(content: &str, file_path: &str) -> Result<Self, String> {
        let mut file = WeaponDatFile {
            file_path: file_path.to_string(),
            modloader_path: None,
            loaded_from_modloader: false,
            melee_weapons: Vec::new(),
            gun_weapons: Vec::new(),
            aim_offsets: Vec::new(),
        };

        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }

            if trimmed.starts_with('£') {
                let tokens: Vec<&str> = trimmed.split_whitespace().collect();
                if tokens.len() >= 11 {
                    // token 0 is '£'
                    let entry = MeleeWeaponEntry {
                        weapon_type: tokens[1].to_string(),
                        fire_type: tokens[2].to_string(),
                        target_range: tokens[3].parse().unwrap_or(10.0),
                        weapon_range: tokens[4].parse().unwrap_or(1.6),
                        model_id1: tokens[5].parse().unwrap_or(-1),
                        model_id2: tokens[6].parse().unwrap_or(-1),
                        slot: tokens[7].parse().unwrap_or(0),
                        base_combo: tokens[8].to_string(),
                        num_combos: tokens[9].parse().unwrap_or(1),
                        flags: tokens[10].to_string(),
                        stealth_anim_grp: if tokens.len() > 11 {
                            tokens[11].to_string()
                        } else {
                            "null".to_string()
                        },
                    };
                    file.melee_weapons.push(entry);
                }
            } else if trimmed.starts_with('$') {
                let tokens: Vec<&str> = trimmed.split_whitespace().collect();
                if tokens.len() >= 26 {
                    // token 0 is '$'
                    let projectile = if tokens.len() >= 30 {
                        Some(ProjectileData {
                            speed: tokens[26].parse().unwrap_or(0.0),
                            radius: tokens[27].parse().unwrap_or(0.0),
                            lifespan: tokens[28].parse().unwrap_or(0.0),
                            spread: tokens[29].parse().unwrap_or(0.0),
                        })
                    } else {
                        None
                    };

                    let entry = GunWeaponEntry {
                        weapon_type: tokens[1].to_string(),
                        fire_type: tokens[2].to_string(),
                        target_range: tokens[3].parse().unwrap_or(25.0),
                        weapon_range: tokens[4].parse().unwrap_or(30.0),
                        model_id1: tokens[5].parse().unwrap_or(-1),
                        model_id2: tokens[6].parse().unwrap_or(-1),
                        slot: tokens[7].parse().unwrap_or(0),
                        anim_group: tokens[8].to_string(),
                        ammo_clip: tokens[9].parse().unwrap_or(1),
                        damage: tokens[10].parse().unwrap_or(25),
                        fire_offset_x: tokens[11].parse().unwrap_or(0.0),
                        fire_offset_y: tokens[12].parse().unwrap_or(0.0),
                        fire_offset_z: tokens[13].parse().unwrap_or(0.0),
                        skill_level: tokens[14].parse().unwrap_or(1),
                        req_stat_level: tokens[15].parse().unwrap_or(0),
                        accuracy: tokens[16].parse().unwrap_or(1.0),
                        move_speed: tokens[17].parse().unwrap_or(1.0),
                        anim_loop_start: tokens[18].parse().unwrap_or(0),
                        anim_loop_end: tokens[19].parse().unwrap_or(0),
                        anim_loop_fire: tokens[20].parse().unwrap_or(0),
                        anim_loop2_start: tokens[21].parse().unwrap_or(0),
                        anim_loop2_end: tokens[22].parse().unwrap_or(0),
                        anim_loop2_fire: tokens[23].parse().unwrap_or(0),
                        breakout_time: tokens[24].parse().unwrap_or(0),
                        flags: tokens[25].to_string(),
                        projectile,
                    };
                    file.gun_weapons.push(entry);
                }
            } else if trimmed.starts_with('%') {
                let tokens: Vec<&str> = trimmed.split_whitespace().collect();
                if tokens.len() >= 10 {
                    // token 0 is '%'
                    let entry = AimOffsetEntry {
                        anim_group: tokens[1].to_string(),
                        aim_x: tokens[2].parse().unwrap_or(0.0),
                        aim_z: tokens[3].parse().unwrap_or(0.0),
                        duck_x: tokens[4].parse().unwrap_or(0.0),
                        duck_z: tokens[5].parse().unwrap_or(0.0),
                        reload_a: tokens[6].parse().unwrap_or(0),
                        reload_b: tokens[7].parse().unwrap_or(0),
                        crouch_reload_a: tokens[8].parse().unwrap_or(0),
                        crouch_reload_b: tokens[9].parse().unwrap_or(0),
                    };
                    file.aim_offsets.push(entry);
                }
            }
        }

        Ok(file)
    }

    pub fn to_string(&self) -> String {
        let mut out = String::with_capacity(16384);
        out.push_str("#\n# ALL WEAPONS - Generated by GTA Studio\n#-----------------------------------------------\n");
        out.push_str("# MELEE DATA (use £ identifier)\n");
        out.push_str("#-----------------------ranges------modelIds----slot----baseCombo---numCombos---flags---steathanimgrp----\n");
        out.push_str("#\tA\t\t\tB\t\tC\t  D\t\tE\tF\t\tI\t\tJ\t\t\tK\t\t\tL\t\tM\n");

        for m in &self.melee_weapons {
            out.push_str(&format!(
                "£ {:<14}\t{:<10}\t{:<5.1} {:<5.1}\t{:<4} {:<4}\t{:<2}\t\t{:<12}\t{:<3}\t\t\t{:<8}\t{}\n",
                m.weapon_type,
                m.fire_type,
                F(m.target_range),
                F(m.weapon_range),
                m.model_id1,
                m.model_id2,
                m.slot,
                m.base_combo,
                m.num_combos,
                m.flags,
                m.stealth_anim_grp
            ));
        }

        out.push_str("\n#\n# Gun Weapons\n");
        out.push_str("#-------------------------------ranges------modelIds----slot-animgrp----ammo-dam----offset--------------skill---------------loop1--------loop2----break-flags-------old_shot_data-------\n");
        out.push_str("#\tA\t\t\t\tB\t\t\tC\t D\t\tE\tF\t\tI\tJ\t\t\tK\t L\t\tM     N     O\t\tP  Q\tR\tS\t \tT  U  V  \t W  X  Y  Z\t\ta\t\t\tb    c    d      e\n");

        for g in &self.gun_weapons {
            let base_str = format!(
                "$ {:<18}\t{:<12}\t{:<4.1} {:<4.1}\t{:<3} {:<3}\t\t{:<2}\t{:<11}\t{:<4} {:<4}\t{:<5.2} {:<5.2} {:<5.2}\t{:<2} {:<4}\t{:<4.2} {:<4.2}\t {:<2} {:<2} {:<2}\t {:<2} {:<2} {:<2} {:<3}\t{:<10}",
                g.weapon_type,
                g.fire_type,
                F(g.target_range),
                F(g.weapon_range),
                g.model_id1,
                g.model_id2,
                g.slot,
                g.anim_group,
                g.ammo_clip,
                g.damage,
                F(g.fire_offset_x),
                F(g.fire_offset_y),
                F(g.fire_offset_z),
                g.skill_level,
                g.req_stat_level,
                F(g.accuracy),
                F(g.move_speed),
                g.anim_loop_start,
                g.anim_loop_end,
                g.anim_loop_fire,
                g.anim_loop2_start,
                g.anim_loop2_end,
                g.anim_loop2_fire,
                g.breakout_time,
                g.flags
            );

            if let Some(ref proj) = g.projectile {
                out.push_str(&format!(
                    "{}\t{:<4.2} {:<4.2} {:<6.1} {:<4.2}\n",
                    base_str, F(proj.speed), F(proj.radius), F(proj.lifespan), F(proj.spread)
                ));
            } else {
                out.push_str(&base_str);
                out.push('\n');
            }
        }

        out.push_str("\n#\n# Gun Aiming Offsets\n");
        out.push_str("#-------------------AimX----AimZ--------DuckX---DuckZ---RLoad-A/B---CrouchRLoad-A/B--\n");
        out.push_str("#\tA\t\t\t\tB\t\tC\t\t\tD\t\tE\t\tF\tG\t\tH\tI\n");

        for a in &self.aim_offsets {
            out.push_str(&format!(
                "% {:<16}\t{:<4.2}\t{:<4.2}\t\t{:<4.2}\t{:<4.2}\t\t{:<3}\t{:<3}\t\t{:<3}\t{:<3}\n",
                a.anim_group,
                F(a.aim_x),
                F(a.aim_z),
                F(a.duck_x),
                F(a.duck_z),
                a.reload_a,
                a.reload_b,
                a.crouch_reload_a,
                a.crouch_reload_b
            ));
        }

        out.push_str("\nENDWEAPONDATA\n");
        out
    }

    pub fn load_from_file(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read(path).map_err(|e| format!("Falha ao ler {}: {}", path.display(), e))?;
        let text = decode_weapon_bytes(&raw);
        Self::parse(&text, &path.to_string_lossy())
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        let text = self.to_string();
        let bytes = encode_weapon_bytes(&text);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("Falha ao criar diretório {}: {}", parent.display(), e))?;
        }
        std::fs::write(path, bytes).map_err(|e| format!("Falha ao escrever {}: {}", path.display(), e))?;
        Ok(())
    }
}

// ==========================================
// MELEE.DAT STRUCTURES
// ==========================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HitLevelEntry {
    pub level_name: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MeleeAttackMove {
    pub move_type: String, // ATTACK1, ATTACK2, ATTACK3, AGROUND, AMOVING
    pub hit_frame: f32,
    pub chain_frame: f32,
    pub radius: f32,
    pub hit_level: String, // H, L, G, B, HL, LL, GL, N
    pub damage: i32,
    pub hit_anim: i32,
    pub alt_hit_anim: i32,
    pub ground_loop: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MeleeBlockMove {
    pub hit_frame: f32,
    pub chain_frame: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MeleeComboEntry {
    pub name: String,
    pub anim_group: String,
    pub ranges: f32,
    pub attacks: Vec<MeleeAttackMove>,
    pub block: Option<MeleeBlockMove>,
    pub flags: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct MeleeDatFile {
    pub file_path: String,
    pub modloader_path: Option<String>,
    pub loaded_from_modloader: bool,
    pub hit_levels: Vec<HitLevelEntry>,
    pub combos: Vec<MeleeComboEntry>,
}

impl MeleeDatFile {
    pub fn parse(content: &str, file_path: &str) -> Result<Self, String> {
        let mut file = MeleeDatFile {
            file_path: file_path.to_string(),
            modloader_path: None,
            loaded_from_modloader: false,
            hit_levels: Vec::new(),
            combos: Vec::new(),
        };
        let mut in_levels = false;
        let mut cur_combo: Option<MeleeComboEntry> = None;

        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }

            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            let cmd = parts[0].to_uppercase();

            if cmd == "START_LEVELS" {
                in_levels = true;
            } else if cmd == "START_COMBO" {
                if let Some(c) = cur_combo.take() {
                    file.combos.push(c);
                }
                cur_combo = Some(MeleeComboEntry {
                    name: parts.get(1).unwrap_or(&"UNKNOWN").to_string(),
                    anim_group: String::new(),
                    ranges: 1.6,
                    attacks: Vec::new(),
                    block: None,
                    flags: "0x0".to_string(),
                });
            } else if cmd == "END_COMBO" {
                if in_levels {
                    in_levels = false;
                } else if let Some(c) = cur_combo.take() {
                    file.combos.push(c);
                }
            } else if cmd == "END_MELEE_DATA" {
                if let Some(c) = cur_combo.take() {
                    file.combos.push(c);
                }
                break;
            } else if in_levels {
                if parts.len() >= 4 {
                    file.hit_levels.push(HitLevelEntry {
                        level_name: parts[0].to_string(),
                        x: parts[1].parse().unwrap_or(0.0),
                        y: parts[2].parse().unwrap_or(0.7),
                        z: parts[3].parse().unwrap_or(0.0),
                    });
                }
            } else if let Some(ref mut combo) = cur_combo {
                match cmd.as_str() {
                    "ANIMGROUP" => {
                        if parts.len() >= 2 {
                            combo.anim_group = parts[1].to_string();
                        }
                    }
                    "RANGES" => {
                        if parts.len() >= 2 {
                            combo.ranges = parts[1].parse().unwrap_or(1.6);
                        }
                    }
                    "ATTACK1" | "ATTACK2" | "ATTACK3" | "AGROUND" | "AMOVING" => {
                        if parts.len() >= 8 {
                            let ground_loop = if parts.len() >= 9 {
                                parts[8].parse().ok()
                            } else {
                                None
                            };
                            combo.attacks.push(MeleeAttackMove {
                                move_type: parts[0].to_string(),
                                hit_frame: parts[1].parse().unwrap_or(0.0),
                                chain_frame: parts[2].parse().unwrap_or(0.0),
                                radius: parts[3].parse().unwrap_or(0.4),
                                hit_level: parts[4].to_string(),
                                damage: parts[5].parse().unwrap_or(10),
                                hit_anim: parts[6].parse().unwrap_or(1),
                                alt_hit_anim: parts[7].parse().unwrap_or(1),
                                ground_loop,
                            });
                        }
                    }
                    "ABLOCK" => {
                        if parts.len() >= 3 {
                            combo.block = Some(MeleeBlockMove {
                                hit_frame: parts[1].parse().unwrap_or(6.0),
                                chain_frame: parts[2].parse().unwrap_or(100.0),
                            });
                        }
                    }
                    "FLAGS" => {
                        if parts.len() >= 2 {
                            combo.flags = parts[1].to_string();
                        }
                    }
                    _ => {}
                }
            }
        }

        if let Some(c) = cur_combo.take() {
            file.combos.push(c);
        }

        Ok(file)
    }

    pub fn to_string(&self) -> String {
        let mut out = String::with_capacity(8192);
        out.push_str("# MELEE DATA - Generated by GTA Studio\n");
        out.push_str("# AVAILABLE MELEE FLAGS (stored in hex):\n");
        out.push_str("# 1st digit 1:ATTACK_2 2:ATTACK_3 4:GROUND 8:RUNNING f:ALL\n");
        out.push_str("# 2nd digit 1:FALL_1 2:FALL_2 4:FALL_3 8:FALL_GROUND (don't set!!)\n");
        out.push_str("# 3rd digit 1:FALL_RUN 2:BLOCK 4:OWN_IDLE\n");
        out.push_str("# 4th digit 1:NOFALL_1 2:NOFALL_2 4:NOFALL_3\n");
        out.push_str("# HITLEVELS\n# H:HIGH L:LOW G:GROUND B:BEHIND N:NONE\n#\n\n");

        out.push_str("START_LEVELS\n");
        for lvl in &self.hit_levels {
            out.push_str(&format!(
                "\t{:<12}\t{:<5.1}\t{:<5.1}\t{:<5.1}\n",
                lvl.level_name, F(lvl.x), F(lvl.y), F(lvl.z)
            ));
        }
        out.push_str("END_COMBO\n\n");

        for combo in &self.combos {
            out.push_str(&format!("START_COMBO\t{}\n", combo.name));
            out.push_str(&format!("\tANIMGROUP\t{}\n", combo.anim_group));
            out.push_str(&format!("\tRANGES\t\t{:.1}\n", F(combo.ranges)));
            out.push_str("\t#-----------hit-----chain---radius--hitlevel----damage--hit-altHit--groundLoop\n");

            for atk in &combo.attacks {
                if let Some(gl) = atk.ground_loop {
                    out.push_str(&format!(
                        "\t{:<8}\t{:<5.1}\t{:<5.1}\t{:<5.2}\t{:<4}\t\t{:<4}\t{:<2}\t{:<2}\t\t{:.1}\n",
                        atk.move_type,
                        F(atk.hit_frame),
                        F(atk.chain_frame),
                        F(atk.radius),
                        atk.hit_level,
                        atk.damage,
                        atk.hit_anim,
                        atk.alt_hit_anim,
                        F(gl)
                    ));
                } else {
                    out.push_str(&format!(
                        "\t{:<8}\t{:<5.1}\t{:<5.1}\t{:<5.2}\t{:<4}\t\t{:<4}\t{:<2}\t{:<2}\n",
                        atk.move_type,
                        F(atk.hit_frame),
                        F(atk.chain_frame),
                        F(atk.radius),
                        atk.hit_level,
                        atk.damage,
                        atk.hit_anim,
                        atk.alt_hit_anim
                    ));
                }
            }

            if let Some(ref blk) = combo.block {
                out.push_str(&format!(
                    "\tABLOCK\t\t{:<5.1}\t{:<5.1}\n",
                    F(blk.hit_frame), F(blk.chain_frame)
                ));
            }

            out.push_str("\t#----------------\n");
            out.push_str(&format!("\tFLAGS\t\t{}\n", combo.flags));
            out.push_str("END_COMBO\n\n");
        }

        out.push_str("END_MELEE_DATA\n");
        out
    }

    pub fn load_from_file(path: &Path) -> Result<Self, String> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| format!("Falha ao ler {}: {}", path.display(), e))?;
        Self::parse(&content, &path.to_string_lossy())
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        let content = self.to_string();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("Falha ao criar diretório {}: {}", parent.display(), e))?;
        }
        std::fs::write(path, content)
            .map_err(|e| format!("Falha ao escrever {}: {}", path.display(), e))?;
        Ok(())
    }
}

// ==========================================
// UNIT TESTS
// ==========================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_roundtrips_weapon_dat_snippet() {
        let sample = r#"# TEST WEAPONS
£ UNARMED		MELEE	10.0  1.6	-1	-1		0		UNARMED		4			1		null
£ BRASSKNUCKLE	MELEE	10.0  1.6	331	-1		0		UNARMED		4			1		null

$ PISTOL			INSTANT_HIT	25.0 30.0	346	-1		2	colt45		17	 25		0.25  0.05  0.09    0  0	0.75 1.0 	 6 17  6     6 16  6  99	3033
$ GRENADE			PROJECTILE	30.0 40.0	342	-1		8	grenade		1	 75		0.0   0.0   0.0		1  0	1.0	 1.0	 0 99  6	 0 99  8  99	100			0.25 -1.0 800.0	 1.0

% python			0.1		0.5			0.0		0.0		254	633		254	633

ENDWEAPONDATA
"#;

        let parsed = WeaponDatFile::parse(sample, "weapon.dat").expect("parse failed");
        assert_eq!(parsed.melee_weapons.len(), 2);
        assert_eq!(parsed.gun_weapons.len(), 2);
        assert_eq!(parsed.aim_offsets.len(), 1);

        assert_eq!(parsed.melee_weapons[0].weapon_type, "UNARMED");
        assert_eq!(parsed.gun_weapons[0].weapon_type, "PISTOL");
        assert_eq!(parsed.gun_weapons[0].damage, 25);
        assert!(parsed.gun_weapons[0].projectile.is_none());

        assert_eq!(parsed.gun_weapons[1].weapon_type, "GRENADE");
        let proj = parsed.gun_weapons[1].projectile.as_ref().unwrap();
        assert_eq!(proj.speed, 0.25);
        assert_eq!(proj.lifespan, 800.0);

        let serialized = parsed.to_string();
        let reparsed = WeaponDatFile::parse(&serialized, "weapon.dat").expect("reparse failed");
        assert_eq!(reparsed.melee_weapons.len(), 2);
        assert_eq!(reparsed.gun_weapons.len(), 2);
        assert_eq!(reparsed.aim_offsets.len(), 1);
    }

    #[test]
    fn parses_and_roundtrips_melee_dat_snippet() {
        let sample = r#"# TEST MELEE
START_LEVELS
	LEVEL_H		0.0		0.7		0.5
	LEVEL_L		0.0		0.7		0.0
END_COMBO

START_COMBO	UNARMED_1
	ANIMGROUP	melee_1
	RANGES		1.6
	ATTACK1		5.0		10.0	0.4		H			6		5	6
	AGROUND		10.5	20.0	0.4		G			25		4	4		8.5
	ABLOCK		6.0		11.0
	FLAGS		0x60f
END_COMBO

END_MELEE_DATA
"#;

        let parsed = MeleeDatFile::parse(sample, "melee.dat").expect("parse melee failed");
        assert_eq!(parsed.hit_levels.len(), 2);
        assert_eq!(parsed.combos.len(), 1);

        let combo = &parsed.combos[0];
        assert_eq!(combo.name, "UNARMED_1");
        assert_eq!(combo.attacks.len(), 2);
        assert_eq!(combo.attacks[0].move_type, "ATTACK1");
        assert_eq!(combo.attacks[0].damage, 6);
        assert_eq!(combo.attacks[1].move_type, "AGROUND");
        assert_eq!(combo.attacks[1].ground_loop, Some(8.5));
        assert!(combo.block.is_some());
        assert_eq!(combo.flags, "0x60f");

        let serialized = parsed.to_string();
        let reparsed = MeleeDatFile::parse(&serialized, "melee.dat").expect("reparse melee failed");
        assert_eq!(reparsed.hit_levels.len(), 2);
        assert_eq!(reparsed.combos.len(), 1);
    }

    #[test]
    fn parses_real_vanilla_weapon_and_melee_if_present() {
        let w_path = &crate::file_diff::default_documents_gta_dir().join(r"data\weapon.dat");
        if w_path.exists() {
            let parsed_w = WeaponDatFile::load_from_file(w_path).expect("failed parsing vanilla weapon.dat");
            assert_eq!(parsed_w.melee_weapons.len(), 17);
            assert_eq!(parsed_w.gun_weapons.len(), 53);
            assert_eq!(parsed_w.aim_offsets.len(), 21);
        }

        let m_path = &crate::file_diff::default_documents_gta_dir().join(r"data\melee.dat");
        if m_path.exists() {
            let parsed_m = MeleeDatFile::load_from_file(m_path).expect("failed parsing vanilla melee.dat");
            assert_eq!(parsed_m.hit_levels.len(), 7);
            assert_eq!(parsed_m.combos.len(), 13);
        }
    }
}
