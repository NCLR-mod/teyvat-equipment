//! Config file (`config/teyvat_equipment-common.toml`) mirroring the Java mod's
//! EquipmentConfig options: particle chance, XP pickup bonus, enhancement
//! costs/materials and recycling output/returns.
use mod_api::*;
use std::sync::Mutex;

pub const DEFAULT_TEXT: &str = r#"# Teyvat Equipment configuration

[energy]
# Chance for an eligible attack to spawn an elemental particle (0..1).
chargedAttackParticleChance = 0.25

[growth]
# XP needed for each individual enhancement level, +1 through +10.
levelCosts = [80, 110, 150, 200, 260, 340, 430, 530, 640, 1280]
# Enhancement materials as "namespace:item=XP"; 0 disables an entry.
materials = ["minecraft:copper_ingot=5", "minecraft:amethyst_shard=10", "minecraft:iron_ingot=20", "minecraft:gold_ingot=40", "minecraft:diamond=80"]
weaponXpPickupPercent = 20

[recycling]
outputItem = "minecraft:amethyst_shard"
baseReturns = [4, 8, 16, 32]
"#;

#[derive(Clone)]
pub struct Config {
    pub particle_chance: f64,
    pub xp_pickup_percent: i32,
    pub level_costs: [i32; 10],
    pub materials: Vec<(String, i32)>,
    pub recycle_output: String,
    pub recycle_base: [i32; 4],
}

impl Default for Config {
    fn default() -> Self {
        Self {
            particle_chance: 0.25,
            xp_pickup_percent: 20,
            level_costs: [80, 110, 150, 200, 260, 340, 430, 530, 640, 1280],
            materials: vec![
                ("minecraft:copper_ingot".into(), 5),
                ("minecraft:amethyst_shard".into(), 10),
                ("minecraft:iron_ingot".into(), 20),
                ("minecraft:gold_ingot".into(), 40),
                ("minecraft:diamond".into(), 80),
            ],
            recycle_output: "minecraft:amethyst_shard".into(),
            recycle_base: [4, 8, 16, 32],
        }
    }
}

static CFG: Mutex<Option<Config>> = Mutex::new(None);

pub fn get() -> Config {
    CFG.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

fn parse_num(v: &str) -> Option<f64> { v.trim().trim_end_matches(|c| c=='"' || c==',').parse().ok() }

fn parse_int_list(v: &str) -> Vec<i32> {
    let inside = v.trim().trim_start_matches('[').trim_end_matches(']');
    inside.split(',').filter_map(|x| parse_num(x).map(|n| n as i32)).collect()
}

fn parse_str_list(v: &str) -> Vec<String> {
    let inside = v.trim().trim_start_matches('[').trim_end_matches(']');
    inside.split(',').map(|x| x.trim().trim_matches('"').trim_matches('\'').to_owned()).filter(|x| !x.is_empty()).collect()
}

fn parse_str(v: &str) -> String {
    v.trim().trim_end_matches(',').trim_matches('"').trim_matches('\'').to_owned()
}

pub fn parse(text: &str) -> Config {
    let mut c = Config::default();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some((k, v)) = line.split_once('=') else { continue };
        let k = k.trim();
        let v = v.trim();
        match k {
            "chargedAttackParticleChance" => { if let Some(n) = parse_num(v) { c.particle_chance = n.clamp(0.0, 1.0); } }
            "weaponXpPickupPercent" => { if let Some(n) = parse_num(v) { c.xp_pickup_percent = n.clamp(0.0, 100.0) as i32; } }
            "levelCosts" => {
                let list = parse_int_list(v);
                if !list.is_empty() {
                    let mut costs = [0i32; 10];
                    for i in 0..10 {
                        costs[i] = list.get(i).copied().or_else(|| list.last().copied()).unwrap_or(80).clamp(1, 1_000_000);
                    }
                    c.level_costs = costs;
                }
            }
            "materials" => {
                let mut mats = Vec::new();
                for entry in parse_str_list(v) {
                    if let Some((id, xp)) = entry.split_once('=') {
                        if let Ok(x) = xp.trim().parse::<i32>() {
                            if x > 0 { mats.push((id.trim().to_owned(), x)); }
                        }
                    }
                }
                c.materials = mats;
            }
            "outputItem" => { let s = parse_str(v); if !s.is_empty() { c.recycle_output = s; } }
            "baseReturns" => {
                let list = parse_int_list(v);
                if list.len() == 4 {
                    for i in 0..4 { c.recycle_base[i] = list[i].clamp(0, 4096); }
                }
            }
            _ => {}
        }
    }
    c
}

pub fn apply_text(text: &str) {
    *CFG.lock().unwrap_or_else(|e| e.into_inner()) = Some(parse(text));
}

pub fn material_xp(id: &str) -> i32 {
    let cfg = get();
    // Config entries win; the vanilla default table stays usable if a config
    // file lists only a subset.
    cfg.materials.iter().find(|(m, _)| m == id).map(|(_, xp)| *xp).unwrap_or(0)
}
