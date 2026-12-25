#!/usr/bin/env python3
"""Generate Horizon item definitions, modern item-model files and Rust weapon tables from the Java mod data."""
import json, pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
JAVA = ROOT.parent / "teyvat-equipment" / "src" / "main" / "resources"
DEFS = JAVA / "data" / "teyvat_equipment" / "weapon_definitions"
ITEM_DIR = ROOT / "data" / "teyvat_equipment" / "horizon" / "item"
ASSET_ITEMS = ROOT / "assets" / "teyvat_equipment" / "items"
ITEM_DIR.mkdir(parents=True, exist_ok=True)
ASSET_ITEMS.mkdir(parents=True, exist_ok=True)

ARMOR = {
    "mora": ("iron", 15),
    "cor_lapis": ("iron", 15),
    "noctilucous_jade": ("iron", 15),
    "primogem": ("netherite", 37),
}
ARMOR_PARTS = {
    "helmet": ("helmet", "head", 11),
    "chestplate": ("chestplate", "chest", 16),
    "leggings": ("leggings", "legs", 15),
    "boots": ("boots", "feet", 13),
}

def write_json(path, obj):
    path.write_text(json.dumps(obj, indent=1, ensure_ascii=False) + "\n")

def model_ref(model):
    return {"type": "minecraft:model", "model": f"teyvat_equipment:item/{model}"}

def bow_model(prefix):
    entries = []
    for threshold, n in ((0.15, 1), (0.45, 2), (0.7, 3), (0.9, 3)):
        entries.append({"threshold": threshold, "model": model_ref(f"{prefix}_pulling_{n}")})
    return {
        "type": "minecraft:condition",
        "property": "minecraft:using_item",
        "on_true": {
            "type": "minecraft:range_dispatch",
            "property": "minecraft:use_duration",
            "scale": 0.05,
            "entries": entries,
            "fallback": model_ref(f"{prefix}_pulling_0"),
        },
        "on_false": model_ref(prefix),
    }

def full_model(base, upgraded, bow=False):
    normal = bow_model(base) if bow else model_ref(base)
    if upgraded == base:
        return normal
    top = bow_model(upgraded) if bow else model_ref(upgraded)
    return {
        "type": "minecraft:condition",
        "property": "teyvat_equipment:fully_upgraded",
        "on_true": top,
        "on_false": normal,
    }

def gen_weapon(name, d):
    family = d["animation_family"]
    template = "minecraft:bow" if family == "bow" else "minecraft:iron_sword"
    dmg = float(d["attack_damage"]) - 1.0
    spd = float(d["attack_speed"]) - 4.0
    mods = [{
        "type": "minecraft:attack_damage",
        "id": "minecraft:base_attack_damage",
        "amount": dmg,
        "operation": "add_value",
        "slot": "mainhand",
    }]
    if spd != 0.0:
        mods.append({
            "type": "minecraft:attack_speed",
            "id": "minecraft:base_attack_speed",
            "amount": spd,
            "operation": "add_value",
            "slot": "mainhand",
        })
    reach = 0.0
    if family == "polearm":
        reach = 2.0 if d["stars"] >= 5 else 1.5
    elif family == "claymore" and d["stars"] >= 5:
        reach = 1.0
    if reach:
        mods.append({
            "type": "minecraft:entity_interaction_range",
            "id": "teyvat_equipment:reach",
            "amount": reach,
            "operation": "add_value",
            "slot": "mainhand",
        })
    comps = {
        "minecraft:item_model": f"teyvat_equipment:{name}",
        "minecraft:attribute_modifiers": mods,
        "minecraft:unbreakable": {"show_in_tooltip": False},
        "!minecraft:repairable": {},
    }
    write_json(ITEM_DIR / f"{name}.json", {"template": template, "components": comps, "max_stack_size": 1})
    write_json(ASSET_ITEMS / f"{name}.json", {"model": full_model(name, f"{name}_s", family == "bow")})

def gen_visual(name):
    write_json(ITEM_DIR / f"{name}.json", {
        "template": "minecraft:stick",
        "components": {"minecraft:item_model": f"teyvat_equipment:{name}"},
        "max_stack_size": 1,
    })
    write_json(ASSET_ITEMS / f"{name}.json", {"model": model_ref(name)})

def gen_armor():
    for name, (base, mult) in ARMOR.items():
        for part, (model_part, slot, dur) in ARMOR_PARTS.items():
            item_id = f"{name}_{part}"
            write_json(ITEM_DIR / f"{item_id}.json", {
                "template": f"minecraft:{base}_{model_part}",
                "components": {
                    "minecraft:item_model": f"teyvat_equipment:{item_id}",
                    "minecraft:equippable": {"slot": slot, "asset_id": f"teyvat_equipment:{name}"},
                    "minecraft:max_damage": mult * dur,
                    "!minecraft:repairable": {},
                },
                "max_stack_size": 1,
            })
            write_json(ASSET_ITEMS / f"{item_id}.json", {"model": model_ref(item_id)})

def rust_str(v):
    return "Some(" + json.dumps(v) + ")" if v is not None else "None"

def gen_defs(defs):
    rows = []
    for name, d in defs.items():
        timing = d.get("timing") or {}
        ability = d.get("ability")
        aid = ability.split(":", 1)[1] if ability else None
        bonus = d.get("attack_damage_bonus") or {}
        switch = d.get("weapon_switch_bonus") or {}
        crit = d.get("critical_hit_healing") or {}
        heal = d.get("particle_heal_ratios") or []
        bvals = bonus.get("refinement_bonuses") or []
        svals = switch.get("refinement_bonuses") or []
        cvals = crit.get("refinement_ratios") or []
        hvals = heal
        passive = "Passive::None"
        vals = [0.0] * 5
        cond = "None"
        dur = 0
        cd = 0
        if bvals:
            passive = "Passive::Damage"
            vals = bvals
            cond = f"Some({json.dumps(bonus.get('condition'))})"
        elif svals:
            passive = "Passive::Switch"
            vals = svals
            dur = int(switch.get("duration_ticks", 0))
            cd = int(switch.get("cooldown_ticks", 0))
        elif cvals:
            passive = "Passive::CritHeal" if (d.get("attack_damage_bonus") and False) else "Passive::CritHeal"
            vals = cvals
            cd = int(crit.get("cooldown_ticks", 0))
        elif hvals:
            passive = "Passive::ParticleHeal"
            vals = hvals
        # black sword has both a damage bonus and critical healing; append crit as extra fields
        if crit and bvals:
            passive = "Passive::BlackSword"
            cd = int(crit.get("cooldown_ticks", 0))
            vals = bvals
            cvals_out = cvals
        else:
            cvals_out = [0.0] * 5
        rows.append(
            "    WeaponDef { id: %s, family: Family::%s, stars: %d, max_enhancement: %d, max_refinement: %d, "
            "attack_damage: %.1f, attack_speed: %.1f, ability: %s, capacity: %.1f, burst_cost: %.1f, "
            "skill_cooldown: %d, burst_cooldown: %d, passive: %s, condition: %s, values: [%s], crit_values: [%s], duration: %d, cooldown: %d },"
            % (
                json.dumps(name), d["animation_family"].capitalize() if d["animation_family"] != "bow" else "Bow",
                int(d["stars"]), int(d["max_enhancement"]), int(d["max_refinement"]),
                float(d["attack_damage"]), float(d["attack_speed"]), rust_str(aid),
                float(timing.get("capacity", 0)), float(timing.get("burst_cost", 0)),
                int(timing.get("skill_cooldown_ticks", 0)), int(timing.get("burst_cooldown_ticks", 0)),
                passive, cond,
                ", ".join(f"{float(v):.5f}" for v in vals + [0.0] * (5 - len(vals))),
                ", ".join(f"{float(v):.5f}" for v in cvals_out + [0.0] * (5 - len(cvals_out))),
                dur, cd,
            )
        )
    src = '''// Generated by tools/gen_content.py from the Java mod's weapon_definitions/*.json.
#![allow(clippy::all)]

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Family { Sword, Claymore, Polearm, Catalyst, Bow }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Passive { None, Damage, Switch, ParticleHeal, CritHeal, BlackSword }

pub struct WeaponDef {
    pub id: &'static str,
    pub family: Family,
    pub stars: u8,
    pub max_enhancement: i32,
    pub max_refinement: i32,
    pub attack_damage: f32,
    pub attack_speed: f32,
    pub ability: Option<&'static str>,
    pub capacity: f32,
    pub burst_cost: f32,
    pub skill_cooldown: i64,
    pub burst_cooldown: i64,
    pub passive: Passive,
    pub condition: Option<&'static str>,
    pub values: [f32; 5],
    pub crit_values: [f32; 5],
    pub duration: i64,
    pub cooldown: i64,
}

pub const WEAPONS: &[WeaponDef] = &[
''' + "\n".join(rows) + "\n];\n\n" + '''pub fn by_id(id: &str) -> Option<&'static WeaponDef> {
    let short = id.strip_prefix("teyvat_equipment:")?;
    WEAPONS.iter().find(|d| d.id == short)
}

pub fn by_key(short: &str) -> Option<&'static WeaponDef> {
    WEAPONS.iter().find(|d| d.id == short)
}
'''
    (ROOT / "src" / "defs.rs").write_text(src)

def main():
    names = json.loads((DEFS / "index.json").read_text())
    defs = {}
    for name in names:
        d = json.loads((DEFS / f"{name}.json").read_text())
        defs[name] = d
        gen_weapon(name, d)
    for name in ("ice_vortex_blade", "lightfall_blade", "dream_one_visual"):
        gen_visual(name)
    gen_armor()
    gen_defs(defs)
    print(f"generated {len(list(ITEM_DIR.glob('*.json')))} items and {len(defs)} weapon defs")

if __name__ == "__main__":
    main()
