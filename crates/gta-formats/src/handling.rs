//! Parser, serializer, and data models for `data/handling.cfg`.
//!
//! GTA San Andreas vehicle physics definitions:
//! - Standard vehicle entries (cars, trucks, bikes, planes, helis): mass, engine, transmission, brakes, suspension, flags.
//! - Bike-specific physics (`!`): lean angles, wheelie & stoppie physics, stability.
//! - Flying-specific physics (`$`): thrust, pitch, yaw, roll, lift, wind resistance.
//! - Boat-specific physics (`%`): aquatic thrust, aquaplaning, wave response.
//! - Animation groups (`^`): door timing and entry/exit animation blends.

use crate::float_fmt::F;
use serde::{Deserialize, Serialize};

/// Cleanly parse a float token, ignoring accidental trailing letters (e.g. Rockstar's `0.1s` typo in RCRAIDER).
pub fn parse_handling_float(token: &str) -> Result<f32, String> {
    let cleaned = token.trim_end_matches(|c: char| !c.is_ascii_digit() && c != '.' && c != '-');
    cleaned.parse::<f32>().map_err(|e| format!("Falha ao converter '{token}' para f32: {e}"))
}

/// Standard vehicle physics record (cars, trucks, bikes, planes, boats, helis).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VehicleHandlingEntry {
    pub vehicle_identifier: String,
    pub f_mass: f32,
    pub f_turn_mass: f32,
    pub f_drag_mult: f32,
    pub centre_of_mass_x: f32,
    pub centre_of_mass_y: f32,
    pub centre_of_mass_z: f32,
    pub n_percent_submerged: i32,
    pub f_traction_multiplier: f32,
    pub f_traction_loss: f32,
    pub f_traction_bias: f32,
    pub transmission_gears: u32,
    pub transmission_max_velocity: f32,
    pub transmission_engine_acceleration: f32,
    pub transmission_engine_inertia: f32,
    pub transmission_drive_type: String, // "F", "R", "4"
    pub transmission_engine_type: String, // "P", "D", "E"
    pub f_brake_deceleration: f32,
    pub f_brake_bias: f32,
    pub b_abs: u8,
    pub f_steering_lock: f32,
    pub f_suspension_force_level: f32,
    pub f_suspension_damping_level: f32,
    pub f_suspension_high_spd_com_damp: f32,
    pub f_suspension_upper_limit: f32,
    pub f_suspension_lower_limit: f32,
    pub f_suspension_bias: f32,
    pub f_suspension_anti_dive: f32,
    pub f_seat_offset_distance: f32,
    pub f_collision_damage_multiplier: f32,
    pub n_monetary_value: u32,
    pub model_flags: String, // Hex string
    pub handling_flags: String, // Hex string
    pub front_lights: u8,
    pub rear_lights: u8,
    pub anim_group: i32,
}

/// Bike-specific handling record (lines prefixed with `!`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BikeHandlingEntry {
    pub vehicle_identifier: String,
    pub lean_fwd_com: f32,
    pub lean_fwd_force: f32,
    pub lean_bak_com: f32,
    pub lean_back_force: f32,
    pub max_lean: f32,
    pub full_anim_lean: f32,
    pub des_lean: f32,
    pub speed_steer: f32,
    pub slip_steer: f32,
    pub no_player_com_z: f32,
    pub wheelie_ang: f32,
    pub stoppie_ang: f32,
    pub wheelie_steer: f32,
    pub wheelie_stab_mult: f32,
    pub stoppie_stab_mult: f32,
}

/// Flying-specific handling record (lines prefixed with `$`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FlyingHandlingEntry {
    pub vehicle_identifier: String,
    pub thrust: f32,
    pub thrust_fall_off: f32,
    pub yaw: f32,
    pub yaw_stab: f32,
    pub side_slip: f32,
    pub roll: f32,
    pub roll_stab: f32,
    pub pitch: f32,
    pub pitch_stab: f32,
    pub form_lift: f32,
    pub attack_lift: f32,
    pub gear_up_r: f32,
    pub gear_down_l: f32,
    pub wind_mult: f32,
    pub move_res: f32,
    pub turn_res_x: f32,
    pub turn_res_y: f32,
    pub turn_res_z: f32,
    pub speed_res_x: f32,
    pub speed_res_y: f32,
    pub speed_res_z: f32,
}

/// Boat-specific handling record (lines prefixed with `%`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BoatHandlingEntry {
    pub vehicle_identifier: String,
    pub thrust_y: f32,
    pub thrust_z: f32,
    pub thrust_app_z: f32,
    pub aq_plane_force: f32,
    pub aq_plane_limit: f32,
    pub aq_plane_offset: f32,
    pub wave_audio_mult: f32,
    pub move_res_x: f32,
    pub move_res_y: f32,
    pub move_res_z: f32,
    pub turn_res_x: f32,
    pub turn_res_y: f32,
    pub turn_res_z: f32,
    pub behind_cam_height: f32,
}

/// Animation group timing record (lines prefixed with `^`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnimGroupEntry {
    pub group_id: i32,
    pub raw_line: String,
}

/// Complete parsed `data/handling.cfg` file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandlingFile {
    pub file_path: String,
    pub modloader_path: Option<String>,
    pub loaded_from_modloader: bool,
    pub header_comments: Vec<String>,
    pub vehicles: Vec<VehicleHandlingEntry>,
    pub bikes: Vec<BikeHandlingEntry>,
    pub flying: Vec<FlyingHandlingEntry>,
    pub boats: Vec<BoatHandlingEntry>,
    pub anim_groups: Vec<AnimGroupEntry>,
    pub other_lines: Vec<String>,
}

/// Parse a raw `handling.cfg` content string into `HandlingFile`.
pub fn parse_handling_cfg(content: &str, file_path: &str) -> Result<HandlingFile, String> {
    let mut header_comments = Vec::new();
    let mut vehicles = Vec::new();
    let mut bikes = Vec::new();
    let mut flying = Vec::new();
    let mut boats = Vec::new();
    let mut anim_groups = Vec::new();
    let mut other_lines = Vec::new();

    let mut inside_header = true;

    for raw_line in content.lines() {
        let line = raw_line.trim();

        if line.is_empty() {
            if inside_header {
                header_comments.push(raw_line.to_string());
            }
            continue;
        }

        if line.starts_with(';') {
            if inside_header {
                header_comments.push(raw_line.to_string());
            } else {
                other_lines.push(raw_line.to_string());
            }
            continue;
        }

        // Once we hit data, we are past header
        inside_header = false;

        if line.starts_with('!') {
            // Bike data: `! ID lean_fwd_com ...` (17 tokens)
            let tokens: Vec<&str> = line.split_whitespace().collect();
            if tokens.len() >= 17 {
                let id = tokens[1].to_string();
                let b = BikeHandlingEntry {
                    vehicle_identifier: id,
                    lean_fwd_com: parse_handling_float(tokens[2])?,
                    lean_fwd_force: parse_handling_float(tokens[3])?,
                    lean_bak_com: parse_handling_float(tokens[4])?,
                    lean_back_force: parse_handling_float(tokens[5])?,
                    max_lean: parse_handling_float(tokens[6])?,
                    full_anim_lean: parse_handling_float(tokens[7])?,
                    des_lean: parse_handling_float(tokens[8])?,
                    speed_steer: parse_handling_float(tokens[9])?,
                    slip_steer: parse_handling_float(tokens[10])?,
                    no_player_com_z: parse_handling_float(tokens[11])?,
                    wheelie_ang: parse_handling_float(tokens[12])?,
                    stoppie_ang: parse_handling_float(tokens[13])?,
                    wheelie_steer: parse_handling_float(tokens[14])?,
                    wheelie_stab_mult: parse_handling_float(tokens[15])?,
                    stoppie_stab_mult: parse_handling_float(tokens[16])?,
                };
                bikes.push(b);
            } else {
                other_lines.push(raw_line.to_string());
            }
            continue;
        }

        if line.starts_with('$') {
            // Flying data: `$ ID thrust ...` (23 tokens)
            let tokens: Vec<&str> = line.split_whitespace().collect();
            if tokens.len() >= 23 {
                let id = tokens[1].to_string();
                let f = FlyingHandlingEntry {
                    vehicle_identifier: id,
                    thrust: parse_handling_float(tokens[2])?,
                    thrust_fall_off: parse_handling_float(tokens[3])?,
                    yaw: parse_handling_float(tokens[4])?,
                    yaw_stab: parse_handling_float(tokens[5])?,
                    side_slip: parse_handling_float(tokens[6])?,
                    roll: parse_handling_float(tokens[7])?,
                    roll_stab: parse_handling_float(tokens[8])?,
                    pitch: parse_handling_float(tokens[9])?,
                    pitch_stab: parse_handling_float(tokens[10])?,
                    form_lift: parse_handling_float(tokens[11])?,
                    attack_lift: parse_handling_float(tokens[12])?,
                    gear_up_r: parse_handling_float(tokens[13])?,
                    gear_down_l: parse_handling_float(tokens[14])?,
                    wind_mult: parse_handling_float(tokens[15])?,
                    move_res: parse_handling_float(tokens[16])?,
                    turn_res_x: parse_handling_float(tokens[17])?,
                    turn_res_y: parse_handling_float(tokens[18])?,
                    turn_res_z: parse_handling_float(tokens[19])?,
                    speed_res_x: parse_handling_float(tokens[20])?,
                    speed_res_y: parse_handling_float(tokens[21])?,
                    speed_res_z: parse_handling_float(tokens[22])?,
                };
                flying.push(f);
            } else {
                other_lines.push(raw_line.to_string());
            }
            continue;
        }

        if line.starts_with('%') {
            // Boat data: `% ID thrust_y ...` (16 tokens)
            let tokens: Vec<&str> = line.split_whitespace().collect();
            if tokens.len() >= 16 {
                let id = tokens[1].to_string();
                let b = BoatHandlingEntry {
                    vehicle_identifier: id,
                    thrust_y: parse_handling_float(tokens[2])?,
                    thrust_z: parse_handling_float(tokens[3])?,
                    thrust_app_z: parse_handling_float(tokens[4])?,
                    aq_plane_force: parse_handling_float(tokens[5])?,
                    aq_plane_limit: parse_handling_float(tokens[6])?,
                    aq_plane_offset: parse_handling_float(tokens[7])?,
                    wave_audio_mult: parse_handling_float(tokens[8])?,
                    move_res_x: parse_handling_float(tokens[9])?,
                    move_res_y: parse_handling_float(tokens[10])?,
                    move_res_z: parse_handling_float(tokens[11])?,
                    turn_res_x: parse_handling_float(tokens[12])?,
                    turn_res_y: parse_handling_float(tokens[13])?,
                    turn_res_z: parse_handling_float(tokens[14])?,
                    behind_cam_height: parse_handling_float(tokens[15])?,
                };
                boats.push(b);
            } else {
                other_lines.push(raw_line.to_string());
            }
            continue;
        }

        if line.starts_with('^') {
            // Anim group data: `^ id ...`
            let tokens: Vec<&str> = line.split_whitespace().collect();
            let gid = if tokens.len() >= 2 {
                tokens[1].parse::<i32>().unwrap_or(-1)
            } else {
                -1
            };
            anim_groups.push(AnimGroupEntry {
                group_id: gid,
                raw_line: raw_line.to_string(),
            });
            continue;
        }

        // Standard vehicle record (expected 36 tokens)
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() >= 36 {
            let v = VehicleHandlingEntry {
                vehicle_identifier: tokens[0].to_string(),
                f_mass: parse_handling_float(tokens[1])?,
                f_turn_mass: parse_handling_float(tokens[2])?,
                f_drag_mult: parse_handling_float(tokens[3])?,
                centre_of_mass_x: parse_handling_float(tokens[4])?,
                centre_of_mass_y: parse_handling_float(tokens[5])?,
                centre_of_mass_z: parse_handling_float(tokens[6])?,
                n_percent_submerged: tokens[7].parse::<i32>().unwrap_or(85),
                f_traction_multiplier: parse_handling_float(tokens[8])?,
                f_traction_loss: parse_handling_float(tokens[9])?,
                f_traction_bias: parse_handling_float(tokens[10])?,
                transmission_gears: tokens[11].parse::<u32>().unwrap_or(5),
                transmission_max_velocity: parse_handling_float(tokens[12])?,
                transmission_engine_acceleration: parse_handling_float(tokens[13])?,
                transmission_engine_inertia: parse_handling_float(tokens[14])?,
                transmission_drive_type: tokens[15].to_uppercase(),
                transmission_engine_type: tokens[16].to_uppercase(),
                f_brake_deceleration: parse_handling_float(tokens[17])?,
                f_brake_bias: parse_handling_float(tokens[18])?,
                b_abs: tokens[19].parse::<u8>().unwrap_or(0),
                f_steering_lock: parse_handling_float(tokens[20])?,
                f_suspension_force_level: parse_handling_float(tokens[21])?,
                f_suspension_damping_level: parse_handling_float(tokens[22])?,
                f_suspension_high_spd_com_damp: parse_handling_float(tokens[23])?,
                f_suspension_upper_limit: parse_handling_float(tokens[24])?,
                f_suspension_lower_limit: parse_handling_float(tokens[25])?,
                f_suspension_bias: parse_handling_float(tokens[26])?,
                f_suspension_anti_dive: parse_handling_float(tokens[27])?,
                f_seat_offset_distance: parse_handling_float(tokens[28])?,
                f_collision_damage_multiplier: parse_handling_float(tokens[29])?,
                n_monetary_value: tokens[30].parse::<u32>().unwrap_or(10000),
                model_flags: tokens[31].to_uppercase(),
                handling_flags: tokens[32].to_uppercase(),
                front_lights: tokens[33].parse::<u8>().unwrap_or(0),
                rear_lights: tokens[34].parse::<u8>().unwrap_or(0),
                anim_group: tokens[35].parse::<i32>().unwrap_or(0),
            };
            vehicles.push(v);
        } else {
            other_lines.push(raw_line.to_string());
        }
    }

    Ok(HandlingFile {
        file_path: file_path.to_string(),
        modloader_path: None,
        loaded_from_modloader: false,
        header_comments,
        vehicles,
        bikes,
        flying,
        boats,
        anim_groups,
        other_lines,
    })
}

/// Serialize a `HandlingFile` struct back into standard `handling.cfg` format.
pub fn serialize_handling_cfg(file: &HandlingFile) -> String {
    let mut out = String::with_capacity(32768);

    // Headers
    if !file.header_comments.is_empty() {
        for h in &file.header_comments {
            out.push_str(h);
            out.push('\n');
        }
    } else {
        out.push_str("; GTA Studio Generated handling.cfg\n");
    }

    // Vehicle column header guide
    out.push_str(";\n");
    out.push_str("; name       mass     turnmass  drag   centreofmass  boy traction           transmission            brakes       steer  suspension       suslines        antidive   seat col  cost      mflags      hflags      lights\n");
    out.push_str("; A          B         C        D      F   G    H    I   J    K    L    M N     O    P Q  R      S     T U    V      a    b     c     d    e     f    g          aa   ab   ac        af          ag          ah ai aj\n");
    out.push_str(";\n");

    // Standard vehicles
    for v in &file.vehicles {
        out.push_str(&format!(
            "{:<12} {:>8.1} {:>10.1} {:>5.1} {:>6.1} {:>4.2} {:>5.2} {:>3} {:>5.2} {:>4.2} {:>4.2} {:>2} {:>5.1} {:>4.1} {:>4.1} {} {} {:>5.2} {:>5.2} {} {:>4.1} {:>4.2} {:>5.2} {:>4.1} {:>5.2} {:>5.2} {:>4.2} {:>4.2} {:>5.2} {:>4.2} {:>6} {:>10} {:>10} {:>2} {:>2} {:>2}\n",
            v.vehicle_identifier,
            F(v.f_mass),
            F(v.f_turn_mass),
            F(v.f_drag_mult),
            F(v.centre_of_mass_x),
            F(v.centre_of_mass_y),
            F(v.centre_of_mass_z),
            v.n_percent_submerged,
            F(v.f_traction_multiplier),
            F(v.f_traction_loss),
            F(v.f_traction_bias),
            v.transmission_gears,
            F(v.transmission_max_velocity),
            F(v.transmission_engine_acceleration),
            F(v.transmission_engine_inertia),
            v.transmission_drive_type,
            v.transmission_engine_type,
            F(v.f_brake_deceleration),
            F(v.f_brake_bias),
            v.b_abs,
            F(v.f_steering_lock),
            F(v.f_suspension_force_level),
            F(v.f_suspension_damping_level),
            F(v.f_suspension_high_spd_com_damp),
            F(v.f_suspension_upper_limit),
            F(v.f_suspension_lower_limit),
            F(v.f_suspension_bias),
            F(v.f_suspension_anti_dive),
            F(v.f_seat_offset_distance),
            F(v.f_collision_damage_multiplier),
            v.n_monetary_value,
            v.model_flags,
            v.handling_flags,
            v.front_lights,
            v.rear_lights,
            v.anim_group
        ));
    }

    // Boats
    if !file.boats.is_empty() {
        out.push_str(";\n;------- boats (%)\n;\n");
        for b in &file.boats {
            out.push_str(&format!(
                "%\t{:<12}\t{:.2}\t{:.2}\t{:.2}\t{:.1}\t{:.2}\t{:.2}\t{:.1}\t{:.2}\t{:.3}\t{:.3}\t{:.2}\t{:.3}\t{:.2}\t{:.1}\n",
                b.vehicle_identifier,
                F(b.thrust_y),
                F(b.thrust_z),
                F(b.thrust_app_z),
                F(b.aq_plane_force),
                F(b.aq_plane_limit),
                F(b.aq_plane_offset),
                F(b.wave_audio_mult),
                F(b.move_res_x),
                F(b.move_res_y),
                F(b.move_res_z),
                F(b.turn_res_x),
                F(b.turn_res_y),
                F(b.turn_res_z),
                F(b.behind_cam_height)
            ));
        }
    }

    // Bikes
    if !file.bikes.is_empty() {
        out.push_str(";\n;------- bikes (!)\n;\n");
        for b in &file.bikes {
            out.push_str(&format!(
                "!\t{:<12}\t{:.2}\t{:.2}\t{:.2}\t{:.3}\t{:.1}\t{:.1}\t{:.3}\t{:.2}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.3}\t{:.1}\t{:.1}\n",
                b.vehicle_identifier,
                F(b.lean_fwd_com),
                F(b.lean_fwd_force),
                F(b.lean_bak_com),
                F(b.lean_back_force),
                F(b.max_lean),
                F(b.full_anim_lean),
                F(b.des_lean),
                F(b.speed_steer),
                F(b.slip_steer),
                F(b.no_player_com_z),
                F(b.wheelie_ang),
                F(b.stoppie_ang),
                F(b.wheelie_steer),
                F(b.wheelie_stab_mult),
                F(b.stoppie_stab_mult)
            ));
        }
    }

    // Flying
    if !file.flying.is_empty() {
        out.push_str(";\n;------- flying ($)\n;\n");
        for f in &file.flying {
            out.push_str(&format!(
                "$\t{:<12}\t{:.2}\t{:.2}\t{:.5}\t{:.3}\t{:.2}\t{:.3}\t{:.3}\t{:.4}\t{:.4}\t{:.3}\t{:.2}\t{:.1}\t{:.1}\t{:.1}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.1}\t{:.1}\t{:.1}\n",
                f.vehicle_identifier,
                F(f.thrust),
                F(f.thrust_fall_off),
                F(f.yaw),
                F(f.yaw_stab),
                F(f.side_slip),
                F(f.roll),
                F(f.roll_stab),
                F(f.pitch),
                F(f.pitch_stab),
                F(f.form_lift),
                F(f.attack_lift),
                F(f.gear_up_r),
                F(f.gear_down_l),
                F(f.wind_mult),
                F(f.move_res),
                F(f.turn_res_x),
                F(f.turn_res_y),
                F(f.turn_res_z),
                F(f.speed_res_x),
                F(f.speed_res_y),
                F(f.speed_res_z)
            ));
        }
    }

    // Anim Groups
    if !file.anim_groups.is_empty() {
        out.push_str(";\n;------- anim groups (^)\n;\n");
        for a in &file.anim_groups {
            out.push_str(&a.raw_line);
            out.push('\n');
        }
    }

    out.push_str("; the end\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_serializes_handling_snippet() {
        let snippet = r#"; Test handling
LANDSTAL     1700.0    5008.3   2.5	   0.0 0.0 -0.3  85  0.75 0.85 0.5  	5 160.0 25.0 20.0 4 D 	6.2   0.60 0 35.0  	2.4  0.08  0.0   0.28 -0.14 0.5  0.25		0.27 0.23 25000 	20			500002		0  1	0
INFERNUS     1400.0    2725.3   1.5    0.0 0.0 -0.25 70  0.70 0.8  0.50 	5 240.0 30.0 10.0 4 P 	11.0  0.51 0 30.0  	1.2  0.19  0.0   0.25 -0.10 0.5  0.4		0.37 0.72 95000 	40002004	C04000		1  1	1
!	BIKE		0.35	0.15	0.34	0.10	45.0	38.0	0.93	0.70	0.5		0.1		35.0	-40.0	-0.009	0.7		0.6
%	PREDATOR	0.79	0.5		0.6		7.0		0.60	-1.9	4.0			0.8		0.998	0.998		0.85	0.98	0.97	4.0
$	SEAPLANE	0.5		0.40	-0.00006  0.002	 0.10	0.002	-0.002	0.0002	0.0020	0.020	0.15	1.0	 1.0  0.2		1.0		0.998	0.998	0.995		20.0	50.0  	20.0
^	0		0		0		0		0		0		0		0		0		0		0		0		0		0		0		0		0		0		0		0		0		0.5		0.0		-0.5		-0.3		0.3		0.41		0.8		0.3		0.45		0.06		0.43		0.20	0.43		0
"#;

        let parsed = parse_handling_cfg(snippet, "test/handling.cfg").expect("Should parse snippet");
        assert_eq!(parsed.vehicles.len(), 2);
        assert_eq!(parsed.vehicles[0].vehicle_identifier, "LANDSTAL");
        assert_eq!(parsed.vehicles[0].f_mass, 1700.0);
        assert_eq!(parsed.vehicles[0].transmission_drive_type, "4");
        assert_eq!(parsed.vehicles[0].transmission_engine_type, "D");
        assert_eq!(parsed.vehicles[1].vehicle_identifier, "INFERNUS");
        assert_eq!(parsed.vehicles[1].transmission_max_velocity, 240.0);

        assert_eq!(parsed.bikes.len(), 1);
        assert_eq!(parsed.bikes[0].vehicle_identifier, "BIKE");

        assert_eq!(parsed.boats.len(), 1);
        assert_eq!(parsed.boats[0].vehicle_identifier, "PREDATOR");

        assert_eq!(parsed.flying.len(), 1);
        assert_eq!(parsed.flying[0].vehicle_identifier, "SEAPLANE");

        assert_eq!(parsed.anim_groups.len(), 1);

        let serialized = serialize_handling_cfg(&parsed);
        let roundtripped = parse_handling_cfg(&serialized, "test/handling.cfg").expect("Should re-parse");
        assert_eq!(roundtripped.vehicles.len(), 2);
        assert_eq!(roundtripped.bikes.len(), 1);
        assert_eq!(roundtripped.boats.len(), 1);
        assert_eq!(roundtripped.flying.len(), 1);
        assert_eq!(roundtripped.anim_groups.len(), 1);
    }

    #[test]
    fn parses_real_vanilla_handling_if_present() {
        let vanilla_path = &crate::file_diff::default_documents_gta_dir().join(r"data\handling.cfg");
        if !vanilla_path.exists() {
            return;
        }

        let content = std::fs::read_to_string(vanilla_path).expect("Read real handling.cfg");
        let parsed = parse_handling_cfg(&content, vanilla_path.to_str().unwrap()).expect("Parse vanilla handling.cfg");

        assert_eq!(parsed.vehicles.len(), 210, "Vanilla handling.cfg must have exactly 210 vehicles");
        assert_eq!(parsed.bikes.len(), 13, "Vanilla handling.cfg must have 13 bike lines");
        assert_eq!(parsed.flying.len(), 24, "Vanilla handling.cfg must have 24 flying lines");
        assert_eq!(parsed.boats.len(), 12, "Vanilla handling.cfg must have 12 boat lines");
        assert_eq!(parsed.anim_groups.len(), 30, "Vanilla handling.cfg must have 30 anim group lines");

        // Verify RCRAIDER typo 0.1s parsed correctly as 0.1 for wind_mult
        let rcraider = parsed.flying.iter().find(|f| f.vehicle_identifier == "RCRAIDER").expect("RCRAIDER present");
        assert!((rcraider.wind_mult - 0.1).abs() < 0.001);
    }
}
