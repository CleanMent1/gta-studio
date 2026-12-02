//! GTA San Andreas `shopping.dat` & `carmods.dat` parser, serializer, and vehicle association engine.
//!
//! # Format Specifications:
//! `shopping.dat` controls the price and player stats impact of all purchasable items
//! across San Andreas, divided into two master sections:
//!
//! 1. `section prices` ... `end`
//!    Subsections:
//!    - `CarMods`: `<name> <nametag> <stat1> <val1> <stat2> <val2> <price>`
//!    - `Clothes`: `<texture_name> <nametag> <model_name> <type> <stat1> <val1> <stat2> <val2> <price>`
//!    - `Haircuts`: `<texture_name> <nametag> <model_name> <type> <stat1> <val1> <stat2> <val2> <price>`
//!    - `Tattoos`: `<texture_name> <nametag> <type1> <type2> <stat1> <val1> <stat2> <val2> <price>`
//!    - `Food`: `<name> <nametag> <stat1> <val1> <stat2> <val2> <price>`
//!    - `Weapons`: `<weapontype> <nametag> <ammo> <stat1> <val1> <stat2> <val2> <price>`
//!    - `Furniture`, `Gifts`, `Property` (optional/empty in vanilla)
//!
//! 2. `section shops` ... `end`
//!    Defines each world store's inventory:
//!    - `CSchp` (Binco), `CSsprt` (ProLaps), `LACS1` (SubUrban), `clothgp` (Zip), `Csdesgn` (Victim), `Csexl` (Didier Sachs), `uniform`
//!    - `ammun1` .. `ammun5` (Ammu-Nation stores)
//!    - `tattoo` .. `tatto3` (Tattoo parlors in LS, SF, LV)
//!    - `barbers` .. `barber3` (Barbershops)
//!    - `FDchick`, `FDpiza`, `FDburg`, `FDrest` (Restaurants and fast food)
//!    - `carmod1` (TransFender), `carmod2` (Loco Low Co), `carmod3` (Wheel Arch Angels)
//!
//! `carmods.dat` defines compatibility between vehicles and modification parts:
//! - `link`: bilateral pairs (e.g. left and right side skirts: `wg_l_b_ssk, wg_r_b_ssk`)
//! - `mods`: `<vehicle_name>, <part1>, <part2>, ...`
//! - `wheel`: `<class_id>, <wheel1>, <wheel2>, ...`

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShoppingItemKind {
    /// "carmod" (sem underline), o nome que a tela e o MCP usam; o snake_case daria "car_mod".
    #[serde(rename = "carmod")]
    CarMod,
    Cloth,
    Haircut,
    Tattoo,
    Food,
    Weapon,
    Furniture,
    Gifts,
    Property,
    Custom,
}

impl ShoppingItemKind {
    pub fn as_section_str(&self) -> &'static str {
        match self {
            Self::CarMod => "CarMods",
            Self::Cloth => "Clothes",
            Self::Haircut => "Haircuts",
            Self::Tattoo => "Tattoos",
            Self::Food => "Food",
            Self::Weapon => "Weapons",
            Self::Furniture => "Furniture",
            Self::Gifts => "Gifts",
            Self::Property => "Property",
            Self::Custom => "Custom",
        }
    }

    pub fn from_section_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "carmods" => Self::CarMod,
            "clothes" => Self::Cloth,
            "haircuts" => Self::Haircut,
            "tattoos" => Self::Tattoo,
            "food" => Self::Food,
            "weapons" => Self::Weapon,
            "furniture" => Self::Furniture,
            "gifts" => Self::Gifts,
            "property" => Self::Property,
            _ => Self::Custom,
        }
    }
}

/// An individual purchasable item defined in `section prices`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShoppingItem {
    pub kind: ShoppingItemKind,
    pub name: String,
    pub nametag: String,
    pub model_name: Option<String>,
    pub item_type_id: Option<i32>,
    pub item_type_id2: Option<String>,
    pub ammo: Option<u32>,
    pub stat1_name: String,
    pub stat1_val: i32,
    pub stat2_name: String,
    pub stat2_val: i32,
    pub price: u32,
}

/// An individual shop catalog defined in `section shops`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShopSection {
    pub name: String,
    pub comment: Option<String>,
    pub shop_type: String,
    pub items: Vec<String>,
}

/// In-memory representation of `shopping.dat`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShoppingDatFile {
    pub prices: Vec<ShoppingItem>,
    pub shops: Vec<ShopSection>,
}

/// Linked bilateral parts from `carmods.dat` `link` section.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CarmodLink {
    pub part_a: String,
    pub part_b: String,
}

/// Vehicle mod compatibility row from `carmods.dat` `mods` section.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CarmodVehicle {
    pub vehicle_name: String,
    pub parts: Vec<String>,
}

/// Wheel class row from `carmods.dat` `wheel` section.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CarmodWheel {
    pub class_id: u32,
    pub wheels: Vec<String>,
}

/// In-memory representation of `carmods.dat`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CarmodsFile {
    pub links: Vec<CarmodLink>,
    pub mods: Vec<CarmodVehicle>,
    pub wheels: Vec<CarmodWheel>,
}

impl CarmodsFile {
    /// Builds an inverted map of `part_name -> Vec<vehicle_name>`.
    ///
    /// Correctly resolves:
    /// 1. Direct parts on vehicles
    /// 2. Bilateral linked parts (e.g., `wg_r_b_ssk` <-> `wg_l_b_ssk`)
    /// 3. Wheel classes (`wheel_sr1`, `wheel_lr1`, etc.) mapped to all vehicles supporting wheels in that class
    /// 4. Universal upgrades like `stereo` and `hydralics` mapped to all moddable vehicles
    pub fn build_part_to_vehicles_map(&self) -> HashMap<String, Vec<String>> {
        let mut map: HashMap<String, HashSet<String>> = HashMap::new();

        // 1. Direct vehicle parts
        for row in &self.mods {
            let veh = row.vehicle_name.to_ascii_lowercase();
            for p in &row.parts {
                let p_clean = p.trim().to_ascii_lowercase();
                if !p_clean.is_empty() {
                    map.entry(p_clean).or_default().insert(veh.clone());
                }
            }
        }

        // 2. Resolve bilateral links
        for link in &self.links {
            let a = link.part_a.trim().to_ascii_lowercase();
            let b = link.part_b.trim().to_ascii_lowercase();

            let mut combined = HashSet::new();
            if let Some(s) = map.get(&a) {
                combined.extend(s.iter().cloned());
            }
            if let Some(s) = map.get(&b) {
                combined.extend(s.iter().cloned());
            }

            if !combined.is_empty() {
                map.entry(a).or_default().extend(combined.iter().cloned());
                map.entry(b).or_default().extend(combined);
            }
        }

        // 3. Wheel classes
        // In GTA SA:
        // class 0: Normal / TransFender cars
        // class 1: Street Racers (Wheel Arch Angels)
        // class 2: Lowriders (Loco Low Co)
        // Let's identify which cars belong to which tuning class:
        let lowrider_cars: HashSet<&'static str> = [
            "blade", "broadway", "remingtn", "savanna", "slamvan", "tahoma", "tornado", "voodoo",
        ]
        .into_iter()
        .collect();

        let street_racer_cars: HashSet<&'static str> =
            ["elegy", "flash", "jester", "stratum", "sultan", "uranus"]
                .into_iter()
                .collect();

        let all_moddable_cars: Vec<String> =
            self.mods.iter().map(|m| m.vehicle_name.to_ascii_lowercase()).collect();

        for w_row in &self.wheels {
            for wheel in &w_row.wheels {
                let wheel_clean = wheel.trim().to_ascii_lowercase();
                let entry = map.entry(wheel_clean).or_default();
                match w_row.class_id {
                    1 => {
                        // Street racers
                        for &sr in &street_racer_cars {
                            entry.insert(sr.to_string());
                        }
                    }
                    2 => {
                        // Lowriders
                        for &lr in &lowrider_cars {
                            entry.insert(lr.to_string());
                        }
                    }
                    _ => {
                        // Normal cars (TransFender)
                        for car in &all_moddable_cars {
                            if !lowrider_cars.contains(car.as_str())
                                && !street_racer_cars.contains(car.as_str())
                            {
                                entry.insert(car.clone());
                            }
                        }
                    }
                }
            }
        }

        // 4. Universal upgrades (`stereo`, `hydralics`)
        let universal = ["stereo", "hydralics", "hydraulics"];
        for u in universal {
            let entry = map.entry(u.to_string()).or_default();
            for car in &all_moddable_cars {
                entry.insert(car.clone());
            }
        }

        // Convert HashSet to sorted Vec
        let mut result = HashMap::new();
        for (part, mut cars) in map {
            let mut list: Vec<String> = cars.drain().collect();
            list.sort();
            result.insert(part, list);
        }

        result
    }

    /// Retrieve compatible vehicles for a given part name.
    pub fn get_compatible_vehicles(&self, part_name: &str) -> Vec<String> {
        let part_lower = part_name.trim().to_ascii_lowercase();
        let map = self.build_part_to_vehicles_map();
        map.get(&part_lower).cloned().unwrap_or_default()
    }
}

/// Parse `shopping.dat` text.
pub fn parse_shopping_dat(content: &str) -> Result<ShoppingDatFile, String> {
    let mut file = ShoppingDatFile::default();
    let mut in_master_prices = false;
    let mut in_master_shops = false;
    let mut current_price_kind: Option<ShoppingItemKind> = None;
    let mut current_shop: Option<ShopSection> = None;

    for line in content.lines() {
        let (code, comment) = split_comment(line);
        let trimmed_code = code.trim();
        if trimmed_code.is_empty() {
            continue;
        }

        let parts: Vec<&str> = trimmed_code.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }

        if parts[0].eq_ignore_ascii_case("section") {
            if parts.len() < 2 {
                continue;
            }
            let sec_name = parts[1];
            if sec_name.eq_ignore_ascii_case("prices") {
                in_master_prices = true;
                in_master_shops = false;
            } else if sec_name.eq_ignore_ascii_case("shops") {
                in_master_shops = true;
                in_master_prices = false;
            } else if in_master_prices {
                current_price_kind = Some(ShoppingItemKind::from_section_str(sec_name));
            } else if in_master_shops {
                current_shop = Some(ShopSection {
                    name: sec_name.to_string(),
                    comment: comment.map(|c| c.trim().to_string()),
                    shop_type: String::new(),
                    items: Vec::new(),
                });
            }
            continue;
        }

        if parts[0].eq_ignore_ascii_case("end") {
            if let Some(shop) = current_shop.take() {
                file.shops.push(shop);
            } else if current_price_kind.is_some() {
                current_price_kind = None;
            } else if in_master_prices {
                in_master_prices = false;
            } else if in_master_shops {
                in_master_shops = false;
            }
            continue;
        }

        if in_master_shops {
            if let Some(ref mut shop) = current_shop {
                if parts[0].eq_ignore_ascii_case("type") && parts.len() >= 2 {
                    shop.shop_type = parts[1].to_string();
                } else if parts[0].eq_ignore_ascii_case("item") && parts.len() >= 2 {
                    shop.items.push(parts[1].to_string());
                }
            }
            continue;
        }

        if in_master_prices {
            let Some(kind) = current_price_kind else {
                continue;
            };

            match kind {
                ShoppingItemKind::CarMod => {
                    // bnt_b_sc_l BMBLBS respect 0 sexy 0 150
                    if parts.len() >= 7 {
                        file.prices.push(ShoppingItem {
                            kind,
                            name: parts[0].to_string(),
                            nametag: parts[1].to_string(),
                            model_name: None,
                            item_type_id: None,
                            item_type_id2: None,
                            ammo: None,
                            stat1_name: parts[2].to_string(),
                            stat1_val: parts[3].parse().unwrap_or(0),
                            stat2_name: parts[4].to_string(),
                            stat2_val: parts[5].parse().unwrap_or(0),
                            price: parts[6].parse().unwrap_or(0),
                        });
                    }
                }
                ShoppingItemKind::Cloth => {
                    // player_torso TORSO torso 0 respect 5 sexy 20 0
                    if parts.len() >= 9 {
                        file.prices.push(ShoppingItem {
                            kind,
                            name: parts[0].to_string(),
                            nametag: parts[1].to_string(),
                            model_name: Some(parts[2].to_string()),
                            item_type_id: parts[3].parse().ok(),
                            item_type_id2: None,
                            ammo: None,
                            stat1_name: parts[4].to_string(),
                            stat1_val: parts[5].parse().unwrap_or(0),
                            stat2_name: parts[6].to_string(),
                            stat2_val: parts[7].parse().unwrap_or(0),
                            price: parts[8].parse().unwrap_or(0),
                        });
                    }
                }
                ShoppingItemKind::Haircut => {
                    // player_face HEAD head 1 respect 5 sexy 15 50
                    if parts.len() >= 9 {
                        file.prices.push(ShoppingItem {
                            kind,
                            name: parts[0].to_string(),
                            nametag: parts[1].to_string(),
                            model_name: Some(parts[2].to_string()),
                            item_type_id: parts[3].parse().ok(),
                            item_type_id2: None,
                            ammo: None,
                            stat1_name: parts[4].to_string(),
                            stat1_val: parts[5].parse().unwrap_or(0),
                            stat2_name: parts[6].to_string(),
                            stat2_val: parts[7].parse().unwrap_or(0),
                            price: parts[8].parse().unwrap_or(0),
                        });
                    }
                }
                ShoppingItemKind::Tattoo => {
                    // 4weed 4WEED 4 - respect 1 sexy 2 50
                    if parts.len() >= 9 {
                        file.prices.push(ShoppingItem {
                            kind,
                            name: parts[0].to_string(),
                            nametag: parts[1].to_string(),
                            model_name: None,
                            item_type_id: parts[2].parse().ok(),
                            item_type_id2: Some(parts[3].to_string()),
                            ammo: None,
                            stat1_name: parts[4].to_string(),
                            stat1_val: parts[5].parse().unwrap_or(0),
                            stat2_name: parts[6].to_string(),
                            stat2_val: parts[7].parse().unwrap_or(0),
                            price: parts[8].parse().unwrap_or(0),
                        });
                    }
                }
                ShoppingItemKind::Food => {
                    // burgerlow BURLOW calories 20 - - 2
                    if parts.len() >= 7 {
                        file.prices.push(ShoppingItem {
                            kind,
                            name: parts[0].to_string(),
                            nametag: parts[1].to_string(),
                            model_name: None,
                            item_type_id: None,
                            item_type_id2: None,
                            ammo: None,
                            stat1_name: parts[2].to_string(),
                            stat1_val: parts[3].parse().unwrap_or(0),
                            stat2_name: parts[4].to_string(),
                            stat2_val: parts[5].parse().unwrap_or(0),
                            price: parts[6].parse().unwrap_or(0),
                        });
                    }
                }
                ShoppingItemKind::Weapon => {
                    // pistol PISTOL 30 respect 0 sexy 0 200
                    if parts.len() >= 8 {
                        file.prices.push(ShoppingItem {
                            kind,
                            name: parts[0].to_string(),
                            nametag: parts[1].to_string(),
                            model_name: None,
                            item_type_id: None,
                            item_type_id2: None,
                            ammo: parts[2].parse().ok(),
                            stat1_name: parts[3].to_string(),
                            stat1_val: parts[4].parse().unwrap_or(0),
                            stat2_name: parts[5].to_string(),
                            stat2_val: parts[6].parse().unwrap_or(0),
                            price: parts[7].parse().unwrap_or(0),
                        });
                    }
                }
                _ => {}
            }
        }
    }

    Ok(file)
}

/// Serialize `ShoppingDatFile` back to standard `shopping.dat` format.
/// An empty stat slot is written as `- -`, the way the game files spell it.
fn sv(name: &str, val: i32) -> String {
    if name == "-" && val == 0 { "-".to_string() } else { val.to_string() }
}

pub fn serialize_shopping_dat(file: &ShoppingDatFile) -> String {
    let mut out = String::with_capacity(48_000);

    out.push_str("#\n# filename: shopping.dat\n");
    out.push_str("# File which has every object's price in it. Generated by GTA Studio.\n#\n\n");
    out.push_str("section prices\n\n");

    let kinds = [
        ShoppingItemKind::CarMod,
        ShoppingItemKind::Cloth,
        ShoppingItemKind::Haircut,
        ShoppingItemKind::Tattoo,
        ShoppingItemKind::Food,
        ShoppingItemKind::Weapon,
        ShoppingItemKind::Furniture,
        ShoppingItemKind::Gifts,
        ShoppingItemKind::Property,
    ];

    for kind in kinds {
        out.push_str(&format!("\tsection {}\n", kind.as_section_str()));

        match kind {
            ShoppingItemKind::CarMod => {
                out.push_str("\t\t#name\t\tnametag\tstats to change\t\tprice\n");
                for item in file.prices.iter().filter(|i| i.kind == kind) {
                    out.push_str(&format!(
                        "\t\t{:<16}\t{:<10}\t{:<10} {:<4}\t{:<10} {:<4}\t{}\n",
                        item.name,
                        item.nametag,
                        item.stat1_name,
                        sv(&item.stat1_name, item.stat1_val),
                        item.stat2_name,
                        sv(&item.stat2_name, item.stat2_val),
                        item.price
                    ));
                }
            }
            ShoppingItemKind::Cloth => {
                out.push_str("\t\t#texturename\t\tnametag\tmodelname\ttype\tstats to change\t\tprice\n");
                for item in file.prices.iter().filter(|i| i.kind == kind) {
                    out.push_str(&format!(
                        "\t\t{:<20}\t{:<10}\t{:<10}\t{:<3}\t{:<10} {:<4}\t{:<10} {:<4}\t{}\n",
                        item.name,
                        item.nametag,
                        item.model_name.as_deref().unwrap_or("-"),
                        item.item_type_id.unwrap_or(0),
                        item.stat1_name,
                        sv(&item.stat1_name, item.stat1_val),
                        item.stat2_name,
                        sv(&item.stat2_name, item.stat2_val),
                        item.price
                    ));
                }
            }
            ShoppingItemKind::Haircut => {
                out.push_str("\t\t#texturename\tnametag\tmodelname\ttype\tstats to change\t\tprice\n");
                for item in file.prices.iter().filter(|i| i.kind == kind) {
                    out.push_str(&format!(
                        "\t\t{:<16}\t{:<10}\t{:<10}\t{:<3}\t{:<10} {:<4}\t{:<10} {:<4}\t{}\n",
                        item.name,
                        item.nametag,
                        item.model_name.as_deref().unwrap_or("head"),
                        item.item_type_id.unwrap_or(1),
                        item.stat1_name,
                        sv(&item.stat1_name, item.stat1_val),
                        item.stat2_name,
                        sv(&item.stat2_name, item.stat2_val),
                        item.price
                    ));
                }
            }
            ShoppingItemKind::Tattoo => {
                out.push_str("\t\t#texturename\tnametag\ttype1\ttype2\tstats to change\t\t\tprice\n");
                for item in file.prices.iter().filter(|i| i.kind == kind) {
                    out.push_str(&format!(
                        "\t\t{:<16}\t{:<10}\t{:<4}\t{:<4}\t{:<10} {:<4}\t{:<10} {:<4}\t{}\n",
                        item.name,
                        item.nametag,
                        item.item_type_id
                            .map(|v| v.to_string())
                            .unwrap_or_else(|| "-".to_string()),
                        item.item_type_id2.as_deref().unwrap_or("-"),
                        item.stat1_name,
                        sv(&item.stat1_name, item.stat1_val),
                        item.stat2_name,
                        sv(&item.stat2_name, item.stat2_val),
                        item.price
                    ));
                }
            }
            ShoppingItemKind::Food => {
                out.push_str("\t\t#name\t\tnametag\tstats to change\t\t\tprice\n");
                for item in file.prices.iter().filter(|i| i.kind == kind) {
                    out.push_str(&format!(
                        "\t\t{:<16}\t{:<10}\t{:<10} {:<4}\t{:<10} {:<4}\t{}\n",
                        item.name,
                        item.nametag,
                        item.stat1_name,
                        sv(&item.stat1_name, item.stat1_val),
                        item.stat2_name,
                        sv(&item.stat2_name, item.stat2_val),
                        item.price
                    ));
                }
            }
            ShoppingItemKind::Weapon => {
                out.push_str("\t\t#weapontype\tnametag\tammo\tstats to change\t\t\tprice\n");
                for item in file.prices.iter().filter(|i| i.kind == kind) {
                    out.push_str(&format!(
                        "\t\t{:<16}\t{:<10}\t{:<5}\t{:<10} {:<4}\t{:<10} {:<4}\t{}\n",
                        item.name,
                        item.nametag,
                        item.ammo.unwrap_or(30),
                        item.stat1_name,
                        sv(&item.stat1_name, item.stat1_val),
                        item.stat2_name,
                        sv(&item.stat2_name, item.stat2_val),
                        item.price
                    ));
                }
            }
            _ => {}
        }

        out.push_str("\tend\n\n");
    }

    out.push_str("end\n\n");
    out.push_str("section shops\n\n");

    for shop in &file.shops {
        let comment_str = shop
            .comment
            .as_deref()
            .map(|c| format!(" # {c}"))
            .unwrap_or_default();
        out.push_str(&format!("\tsection {}{}\n", shop.name, comment_str));
        if !shop.shop_type.is_empty() {
            out.push_str(&format!("\t\ttype {}\n", shop.shop_type));
        }
        for it in &shop.items {
            out.push_str(&format!("\t\titem {}\n", it));
        }
        out.push_str("\tend\n\n");
    }

    out.push_str("end\n");
    out
}

/// Parse `carmods.dat` text.
pub fn parse_carmods_dat(content: &str) -> Result<CarmodsFile, String> {
    let mut file = CarmodsFile::default();
    let mut section: Option<&str> = None;

    for line in content.lines() {
        let (code, _) = split_comment(line);
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }

        if trimmed.eq_ignore_ascii_case("link") {
            section = Some("link");
            continue;
        } else if trimmed.eq_ignore_ascii_case("mods") {
            section = Some("mods");
            continue;
        } else if trimmed.eq_ignore_ascii_case("wheel") {
            section = Some("wheel");
            continue;
        } else if trimmed.eq_ignore_ascii_case("end") {
            section = None;
            continue;
        }

        let Some(sec) = section else {
            continue;
        };

        match sec {
            "link" => {
                let parts: Vec<&str> = trimmed.split(',').map(|s| s.trim()).collect();
                if parts.len() >= 2 {
                    file.links.push(CarmodLink {
                        part_a: parts[0].to_string(),
                        part_b: parts[1].to_string(),
                    });
                }
            }
            "mods" => {
                let parts: Vec<&str> = trimmed
                    .split(',')
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .collect();
                if parts.len() >= 2 {
                    let vehicle_name = parts[0].to_string();
                    let vehicle_parts = parts[1..].iter().map(|s| s.to_string()).collect();
                    file.mods.push(CarmodVehicle {
                        vehicle_name,
                        parts: vehicle_parts,
                    });
                }
            }
            "wheel" => {
                let parts: Vec<&str> = trimmed
                    .split(',')
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .collect();
                if parts.len() >= 2 {
                    if let Ok(class_id) = parts[0].parse::<u32>() {
                        let wheels = parts[1..].iter().map(|s| s.to_string()).collect();
                        file.wheels.push(CarmodWheel { class_id, wheels });
                    }
                }
            }
            _ => {}
        }
    }

    Ok(file)
}

fn split_comment(line: &str) -> (&str, Option<&str>) {
    if let Some(idx) = line.find('#') {
        (&line[..idx], Some(&line[idx + 1..]))
    } else {
        (line, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_SHOPPING: &str = r#"
section prices
	section CarMods
		bnt_b_sc_l		BMBLBS		respect 0 	sexy 0		150
		nto_b_tw   		BMBTN		respect 0 	sexy 0		1000
	end
	section Clothes
		player_torso	TORSO		torso		0		respect 5 	sexy 20		0
		vestblack		VESTA		vest		0		respect 2 	sexy 3		10
	end
	section Haircuts
		player_face     HEAD        head        1 		respect 5   sexy 15     50
		baldbeard		BLADBEA		head		1		respect 15  sexy 15     50
	end
	section Tattoos
		4weed			4WEED		4		-		respect 1		sexy 2		50
		5gun			5GUN		5		-		respect 2		sexy 2		50
	end
	section Food
		burgerlow		BURLOW		calories	20	-	-		2
		burger_healthy	BURHEAL		health		40	-	-		5
	end
	section Weapons
		pistol			PISTOL		30		respect 0 		sexy 0		200
		desert_eagle    DEAGLE		15		respect	0		sexy 0		1200
	end
	section Furniture
	end
	section Gifts
	end
	section Property
	end
end

section shops
	section CSchp # BINCO
		type clothes
		item vestblack
	end
	section carmod1 # Normal Cars
		type CarMods
		item bnt_b_sc_l
		item nto_b_tw
	end
	section ammun1
		type weapons
		item pistol
		item desert_eagle
	end
end
"#;

    const SAMPLE_CARMODS: &str = r#"
link
bntl_b_ov, bntr_b_ov
wg_l_b_ssk, wg_r_b_ssk
end

mods
admiral, nto_b_tw, bnt_b_sc_l
banshee, nto_b_tw
end

wheel
0, wheel_gn1, wheel_gn2
end
"#;

    #[test]
    fn test_inspect_real_player_clothes() {
        use crate::ImgArchive;
        let player_img_path = &crate::file_diff::default_documents_gta_dir().join(r"models\player.img");
        if !player_img_path.exists() {
            return;
        }
        let archive = ImgArchive::open(player_img_path).expect("failed to open player.img");
        if let Some(idx) = archive.find_by_name("vest.dff") {
            let bytes = archive.read_entry_bytes(idx).expect("read vest.dff");
            let clump = rw_core::parse_dff(&bytes).expect("parse vest.dff");
            assert!(!clump.geometries.is_empty());
        }
        if let Some(idx) = archive.find_by_name("vestblack.txd") {
            let bytes = archive.read_entry_bytes(idx).expect("read vestblack.txd");
            let txd = rw_core::TexDictionary::from_bytes(&bytes, rw_core::TxdReadOptions::default()).expect("parse vestblack.txd");
            assert!(!txd.textures.is_empty());
            assert_eq!(txd.textures[0].name.to_ascii_lowercase(), "vestblack");
        }
    }
    #[test]
    fn test_parse_and_serialize_shopping() {
        let parsed = parse_shopping_dat(SAMPLE_SHOPPING).expect("Failed to parse sample shopping");
        assert_eq!(parsed.prices.len(), 12);
        assert_eq!(parsed.shops.len(), 3);

        let s = serialize_shopping_dat(&parsed);
        let reparsed = parse_shopping_dat(&s).expect("Failed to reparse serialized shopping");
        assert_eq!(reparsed.prices.len(), 12);
        assert_eq!(reparsed.shops.len(), 3);
        assert_eq!(reparsed.prices[0].name, "bnt_b_sc_l");
        assert_eq!(reparsed.prices[0].price, 150);
        assert_eq!(reparsed.shops[0].name, "CSchp");
        assert_eq!(reparsed.shops[0].items, vec!["vestblack"]);
    }

    #[test]
    fn test_parse_carmods_and_associations() {
        let carmods = parse_carmods_dat(SAMPLE_CARMODS).expect("Failed to parse sample carmods");
        assert_eq!(carmods.links.len(), 2);
        assert_eq!(carmods.mods.len(), 2);
        assert_eq!(carmods.wheels.len(), 1);

        let map = carmods.build_part_to_vehicles_map();
        let vehicles_nto = map.get("nto_b_tw").unwrap();
        assert!(vehicles_nto.contains(&"admiral".to_string()));
        assert!(vehicles_nto.contains(&"banshee".to_string()));

        let vehicles_bnt = map.get("bnt_b_sc_l").unwrap();
        assert_eq!(vehicles_bnt, &vec!["admiral".to_string()]);
    }

    #[test]
    fn carmod_kind_uses_the_name_the_ui_expects() {
        // A tela filtra por "carmod"; com "car_mod" a categoria de tuning aparecia vazia.
        assert_eq!(serde_json::to_string(&ShoppingItemKind::CarMod).unwrap(), "\"carmod\"");
        let back: ShoppingItemKind = serde_json::from_str("\"carmod\"").unwrap();
        assert_eq!(back, ShoppingItemKind::CarMod);
    }

    #[test]
    fn test_parses_real_vanilla_shopping_and_carmods_if_present() {
        let shopping_path = &crate::file_diff::default_documents_gta_dir().join(r"data\shopping.dat");
        let carmods_path = &crate::file_diff::default_documents_gta_dir().join(r"data\carmods.dat");

        if let Ok(content) = std::fs::read_to_string(shopping_path) {
            let parsed = parse_shopping_dat(&content).expect("Failed to parse real vanilla shopping.dat");
            assert!(parsed.prices.len() > 500, "Expected >500 items in prices");
            assert!(parsed.shops.len() >= 20, "Expected >=20 shops");

            let serialized = serialize_shopping_dat(&parsed);
            let reparsed = parse_shopping_dat(&serialized).expect("Failed to reparse serialized vanilla shopping.dat");
            assert_eq!(reparsed.prices.len(), parsed.prices.len());
            assert_eq!(reparsed.shops.len(), parsed.shops.len());
        }

        if let Ok(content) = std::fs::read_to_string(carmods_path) {
            let carmods = parse_carmods_dat(&content).expect("Failed to parse real vanilla carmods.dat");
            assert!(carmods.mods.len() > 50, "Expected >50 cars in carmods.dat");
            let map = carmods.build_part_to_vehicles_map();
            assert!(map.len() > 100, "Expected >100 parts in map");
        }
    }
}
