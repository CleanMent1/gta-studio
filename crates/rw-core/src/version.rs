use serde::{Deserialize, Serialize};

/// Unpacked RenderWare library version (e.g. 3.6.0.3 build 0xFFFF for GTA SA PC).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RwVersion {
    pub major: u8,
    pub minor: u8,
    pub revision: u8,
    pub binary_revision: u8,
    pub build: u16,
}

impl RwVersion {
    pub const GTA3_PC: Self = Self::new(3, 1, 0, 1, 0xFFFF);
    pub const GTA3_PC_3302: Self = Self::new(3, 3, 0, 2, 0xFFFF);
    pub const GTAVC_PC: Self = Self::new(3, 4, 0, 3, 0xFFFF);
    pub const GTASA_PC: Self = Self::new(3, 6, 0, 3, 0xFFFF);
    pub const RW_SDK_3702: Self = Self::new(3, 7, 0, 2, 0xFFFF);

    pub const fn new(
        major: u8,
        minor: u8,
        revision: u8,
        binary_revision: u8,
        build: u16,
    ) -> Self {
        Self {
            major,
            minor,
            revision,
            binary_revision,
            build,
        }
    }

    /// Unpack a 32-bit RenderWare library ID stamp from a binary chunk header.
    pub fn from_raw(raw: u32) -> Self {
        if (raw & 0xFFFF_0000) == 0 {
            // Legacy RW 3.0.0.0 .. 3.1.0.0 encoding (e.g., 0x00000310 -> 3.1.0.0)
            let ver = raw << 8;
            Self {
                major: ((ver >> 16) & 0xF) as u8,
                minor: ((ver >> 12) & 0xF) as u8,
                revision: ((ver >> 8) & 0xF) as u8,
                binary_revision: (ver & 0x3F) as u8,
                build: 0,
            }
        } else {
            let ver = (((raw >> 14) & 0x3FF00) + 0x30000) | ((raw >> 16) & 0x3F);
            let build = (raw & 0xFFFF) as u16;
            Self {
                major: ((ver >> 16) & 0xF) as u8,
                minor: ((ver >> 12) & 0xF) as u8,
                revision: ((ver >> 8) & 0xF) as u8,
                binary_revision: (ver & 0x3F) as u8,
                build,
            }
        }
    }

    /// Pack into the 32-bit RenderWare library ID stamp written in chunk headers.
    pub fn to_raw(self) -> u32 {
        let ver: u32 = ((self.major as u32) << 16)
            | ((self.minor as u32) << 12)
            | ((self.revision as u32) << 8)
            | ((self.binary_revision as u32) & 0x3F);

        if ver <= 0x31000 {
            ver >> 8
        } else {
            (((ver - 0x30000) & 0x3FF00) << 14)
                | ((ver & 0x3F) << 16)
                | (self.build as u32)
        }
    }

    /// Format as standard RenderWare dotted string (e.g. `"3.6.0.3"`).
    pub fn display_string(self) -> String {
        format!(
            "{}.{}.{}.{}",
            self.major, self.minor, self.revision, self.binary_revision
        )
    }

    /// Parse from `"3.6.0.3"` string with an optional build number (default `0xFFFF`).
    pub fn parse_str(s: &str, build: u16) -> Option<Self> {
        let parts: Vec<&str> = s.trim().split('.').collect();
        if parts.len() != 4 {
            return None;
        }
        Some(Self {
            major: parts[0].parse().ok()?,
            minor: parts[1].parse().ok()?,
            revision: parts[2].parse().ok()?,
            binary_revision: parts[3].parse().ok()?,
            build,
        })
    }

    /// Infer the most likely GTA PC game preset for UI display.
    pub fn guess_game_preset(self, platform_id: u32) -> &'static str {
        let ver = ((self.major as u32) << 16)
            | ((self.minor as u32) << 12)
            | ((self.revision as u32) << 8)
            | (self.binary_revision as u32);
        match (platform_id, ver) {
            (9, 0x35000..=0x36003) => "GTA San Andreas (PC)",
            (8, 0x34000..=0x34003) => "GTA Vice City (PC)",
            (8, 0x30000..=0x33F3F) => "GTA III (PC)",
            (8 | 9, 0x37000..=0x37F3F) => "RenderWare 3.7 SDK (PC)",
            (9, _) => "Direct3D 9 (Custom)",
            (8, _) => "Direct3D 8 (Custom)",
            _ => "Custom RenderWare",
        }
    }
}

/// Built-in game version presets (matching Magic.TXD's versionsets.dat for PC v1).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameVersionPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub platform: &'static str,
    pub platform_id: u32,
    pub rw_version: RwVersion,
    pub rw_version_str: String,
    pub rw_version_hex: String,
}

pub fn pc_version_presets() -> Vec<GameVersionPreset> {
    let entries = [
        ("gta_sa_pc", "GTA San Andreas", "D3D9", 9, RwVersion::GTASA_PC),
        ("gta_vc_pc", "GTA Vice City", "D3D8", 8, RwVersion::GTAVC_PC),
        ("gta3_pc", "GTA III (3.1.0.1)", "D3D8", 8, RwVersion::GTA3_PC),
        ("gta3_pc_3302", "GTA III (3.3.0.2)", "D3D8", 8, RwVersion::GTA3_PC_3302),
        ("rw_37_d3d9", "RenderWare 3.7 SDK (D3D9)", "D3D9", 9, RwVersion::RW_SDK_3702),
        ("rw_37_d3d8", "RenderWare 3.7 SDK (D3D8)", "D3D8", 8, RwVersion::RW_SDK_3702),
    ];
    entries
        .into_iter()
        .map(|(id, name, platform, platform_id, rw_version)| GameVersionPreset {
            id,
            name,
            platform,
            platform_id,
            rw_version,
            rw_version_str: rw_version.display_string(),
            rw_version_hex: format!("0x{:08X}", rw_version.to_raw()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_unpack_known_gta_versions() {
        assert_eq!(RwVersion::GTASA_PC.to_raw(), 0x1803_FFFF);
        assert_eq!(RwVersion::from_raw(0x1803_FFFF), RwVersion::GTASA_PC);

        assert_eq!(RwVersion::GTAVC_PC.to_raw(), 0x1003_FFFF);
        assert_eq!(RwVersion::from_raw(0x1003_FFFF), RwVersion::GTAVC_PC);

        assert_eq!(RwVersion::GTA3_PC.to_raw(), 0x0401_FFFF);
        assert_eq!(RwVersion::from_raw(0x0401_FFFF), RwVersion::GTA3_PC);

        assert_eq!(RwVersion::GTA3_PC_3302.to_raw(), 0x0C02_FFFF);
        assert_eq!(RwVersion::from_raw(0x0C02_FFFF), RwVersion::GTA3_PC_3302);

        let legacy = RwVersion::from_raw(0x0000_0310);
        assert_eq!(legacy.display_string(), "3.1.0.0");
        assert_eq!(legacy.to_raw(), 0x0000_0310);
    }
}
