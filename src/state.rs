//! Per-stack weapon growth state, stored in the stack's `minecraft:custom_data`.
use mod_api::{prelude::*, *};
use crate::defs::WeaponDef;

pub const K_ENH: &str = "teyvat_equipment:enhancement";
pub const K_REF: &str = "teyvat_equipment:refinement";
pub const K_XP: &str = "teyvat_equipment:xp";
pub const K_ENERGY: &str = "teyvat_equipment:energy";
pub const K_SKILL_READY: &str = "teyvat_equipment:skill_ready";
pub const K_BURST_READY: &str = "teyvat_equipment:burst_ready";
pub const K_SWITCH_READY: &str = "teyvat_equipment:switch_ready";
pub const K_SWITCH_UNTIL: &str = "teyvat_equipment:switch_until";

pub fn cmp(data: &Compound, key: &str) -> Option<Compound> {
    match data.get(&key.into()) {
        Some(Tag::Compound(v)) => Some(v.clone()),
        _ => None,
    }
}

pub fn custom_data(stack: &ItemStack) -> Compound {
    stack
        .components()
        .and_then(|c| cmp(c.as_nbt(), "minecraft:custom_data"))
        .unwrap_or_default()
}

pub fn apply_custom(stack: &mut ItemStack, data: Compound) -> bool {
    let mut patch = Compound::default();
    patch.insert("minecraft:custom_data".into(), Tag::Compound(data));
    stack.apply_components(&patch).is_ok()
}

fn int(data: &Compound, key: &str) -> i64 {
    match data.get(&key.into()) {
        Some(Tag::Int(v)) => i64::from(*v),
        Some(Tag::Long(v)) => *v,
        Some(Tag::Short(v)) => i64::from(*v),
        Some(Tag::Byte(v)) => i64::from(*v),
        _ => 0,
    }
}

fn float(data: &Compound, key: &str) -> f64 {
    match data.get(&key.into()) {
        Some(Tag::Double(v)) => f64::from_bits(*v),
        Some(Tag::Float(v)) => f64::from(f32::from_bits(*v)),
        Some(Tag::Int(v)) => f64::from(*v),
        Some(Tag::Long(v)) => *v as f64,
        _ => 0.0,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct State {
    pub enhancement: i32,
    pub refinement: i32,
    pub xp: i32,
    pub energy: f64,
    pub skill_ready: i64,
    pub burst_ready: i64,
    pub switch_ready: i64,
    pub switch_until: i64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            enhancement: 0,
            refinement: 1,
            xp: 0,
            energy: 0.0,
            skill_ready: 0,
            burst_ready: 0,
            switch_ready: 0,
            switch_until: 0,
        }
    }
}

impl State {
    pub fn read(stack: &ItemStack, def: &WeaponDef) -> Self {
        let data = custom_data(stack);
        let mut s = Self {
            enhancement: int(&data, K_ENH).clamp(0, i64::from(def.max_enhancement)) as i32,
            refinement: int(&data, K_REF).clamp(1, i64::from(def.max_refinement.max(1))) as i32,
            xp: int(&data, K_XP).clamp(0, i64::from(i32::MAX)) as i32,
            energy: float(&data, K_ENERGY).clamp(0.0, f64::from(def.capacity)),
            skill_ready: int(&data, K_SKILL_READY),
            burst_ready: int(&data, K_BURST_READY),
            switch_ready: int(&data, K_SWITCH_READY),
            switch_until: int(&data, K_SWITCH_UNTIL),
        };
        if s.refinement < 1 {
            s.refinement = 1;
        }
        s
    }

    pub fn write(&self, stack: &mut ItemStack, def: &WeaponDef) -> bool {
        let mut data = custom_data(stack);
        let s = Self {
            enhancement: self.enhancement.clamp(0, def.max_enhancement),
            refinement: self.refinement.clamp(1, def.max_refinement.max(1)),
            xp: self.xp.max(0),
            energy: self.energy.clamp(0.0, f64::from(def.capacity)),
            ..*self
        };
        data.insert(K_ENH.into(), Tag::Int(s.enhancement));
        data.insert(K_REF.into(), Tag::Int(s.refinement));
        data.insert(K_XP.into(), Tag::Int(s.xp));
        data.insert(K_ENERGY.into(), Tag::Double(s.energy.to_bits()));
        data.insert(K_SKILL_READY.into(), Tag::Long(s.skill_ready));
        data.insert(K_BURST_READY.into(), Tag::Long(s.burst_ready));
        data.insert(K_SWITCH_READY.into(), Tag::Long(s.switch_ready));
        data.insert(K_SWITCH_UNTIL.into(), Tag::Long(s.switch_until));
        apply_custom(stack, data)
    }

    pub fn fully_upgraded(&self, def: &WeaponDef) -> bool {
        self.enhancement >= def.max_enhancement && self.refinement >= def.max_refinement
    }

    pub fn bonus_ratio(&self, def: &WeaponDef) -> f64 {
        let index = (self.refinement - 1).clamp(0, 4) as usize;
        f64::from(def.values[index])
    }

    pub fn crit_ratio(&self, def: &WeaponDef) -> f64 {
        let index = (self.refinement - 1).clamp(0, 4) as usize;
        f64::from(def.crit_values[index])
    }
}

/// XP a material adds towards enhancement, from the Java config defaults.
pub fn material_xp(id: &str) -> i32 {
    match id.strip_prefix("minecraft:").unwrap_or(id) {
        "copper_ingot" => 5,
        "amethyst_shard" => 10,
        "iron_ingot" => 20,
        "gold_ingot" => 40,
        "diamond" => 80,
        _ => 0,
    }
}

/// Experience needed to reach the next enhancement level (levels 0 → 1 … 9 → 10).
pub const ENHANCEMENT_COSTS: [i32; 10] = [80, 110, 150, 200, 260, 340, 430, 530, 640, 1280];

pub fn xp_for_level(enhancement: i32) -> i32 {
    if enhancement < 0 {
        return ENHANCEMENT_COSTS[0];
    }
    ENHANCEMENT_COSTS.get(enhancement as usize).copied().unwrap_or(ENHANCEMENT_COSTS[9])
}

/// Adds experience and raises enhancement as far as the XP allows.
pub fn add_xp(state: &mut State, def: &WeaponDef, amount: i32) {
    if state.enhancement >= def.max_enhancement {
        state.xp = 0;
        return;
    }
    state.xp = state.xp.saturating_add(amount.max(0));
    while state.enhancement < def.max_enhancement {
        let need = xp_for_level(state.enhancement);
        if state.xp < need {
            break;
        }
        state.xp -= need;
        state.enhancement += 1;
    }
    if state.enhancement >= def.max_enhancement {
        state.xp = 0;
    }
}

/// Damage added by enhancement and refinement.
pub fn bonus_damage(state: &State) -> f64 {
    0.5 * f64::from(state.enhancement) + 2.0 * f64::from((state.refinement - 1).max(0))
}
