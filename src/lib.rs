//! Teyvat Equipment for Horizon.
//!
//! A port of the 1.21.1 NeoForge mod: 28 weapons (swords, claymores, polearms,
//! catalysts and bows), four armor sets, smithing-table enhancement (materials
//! and weapon-experience levels) and refinement (duplicate weapons up to rank
//! 5, or 2 for five-star weapons), per-weapon attack damage/speed, weapon
//! passives, elemental energy and active skills/bursts, plus tooltip, item bar
//! and model switching for fully upgraded weapons.
mod client;
mod combat;
mod commands;
mod config;
mod defs;
mod effects;
mod recycling;
mod smithing;
mod state;

use mod_api::{prelude::*, *};
use std::sync::Mutex;
use defs::{Passive, WeaponDef};
use state::State;

static WEAPON_KEYS: Mutex<Vec<ItemKey>> = Mutex::new(Vec::new());

fn memo<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

struct WeaponPart {
    def: &'static WeaponDef,
}

fn passive_text(def: &WeaponDef, s: &State) -> String {
    let pct = |v: f32| format!("{:.1}%", v * 100.0);
    match def.passive {
        Passive::None => String::new(),
        Passive::Damage => {
            let cond = match def.condition.unwrap_or("any_target") {
                "target_is_slime_like" => "对史莱姆类敌人",
                "target_in_water_or_rain" | "target_in_water_or_rain_or_thunder" => "目标处于水或雨中时",
                "attacker_health_above_90_percent" => "生命值高于 90% 时",
                _ => "普通攻击时",
            };
            format!("被动：{}伤害提高 {}", cond, pct(def.values[(s.refinement - 1).clamp(0, 4) as usize]))
        }
        Passive::Switch => format!(
            "被动：触发后下一次命中伤害提高 {}（持续 {} 秒，冷却 {} 秒）",
            pct(def.values[(s.refinement - 1).clamp(0, 4) as usize]),
            def.duration as f64 / 20.0,
            def.cooldown as f64 / 20.0
        ),
        Passive::ParticleHeal => format!(
            "被动：命中时有概率回复 {} 最大生命值",
            pct(def.values[(s.refinement - 1).clamp(0, 4) as usize])
        ),
        Passive::CritHeal | Passive::BlackSword => format!(
            "被动：暴击时回复 {} 最大生命值（冷却 {} 秒）",
            pct(def.crit_values[(s.refinement - 1).clamp(0, 4) as usize]),
            def.cooldown as f64 / 20.0
        ),
    }
}

#[mod_api::horizon_part]
impl ItemPart for WeaponPart {
    fn tooltip(&self, _host: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        let def = self.def;
        let state = State::read(event.stack, def);
        let stars = format!(
            "{}{}",
            "★".repeat(def.stars as usize),
            "☆".repeat((5usize).saturating_sub(def.stars as usize))
        );
        event.lines.push((Text::literal(format!("{}  {} 星", stars, def.stars)), 0xfff2c94c));
        event.lines.push((Text::literal(format!("精炼 {} 阶 / {}", state.refinement, def.max_refinement)), 0xff56d6e8));
        let enh = if state.enhancement >= def.max_enhancement {
            format!("强化 +{}（已满级）", state.enhancement)
        } else {
            format!(
                "强化 +{}（经验 {}/{}）",
                state.enhancement,
                state.xp,
                state::xp_for_level(state.enhancement)
            )
        };
        event.lines.push((Text::literal(enh), 0xffe9c46a));

        let passive = passive_text(def, &state);
        if !passive.is_empty() {
            event.lines.push((Text::literal(passive), 0xffbbbbbb));
        }

        if let Some(ability) = def.ability {
            event.lines.push((
                Text::literal(format!("元素能量：{:.0} / {:.0}", state.energy, def.capacity)),
                0xff7fe7ff,
            ));
            event.lines.push((
                Text::literal(format!(
                    "{} · 右键施放元素战技（{} 秒），潜行右键施放元素爆发（{} 能量，{} 秒）",
                    combat::ability_label(ability),
                    def.skill_cooldown as f64 / 20.0,
                    def.burst_cost,
                    def.burst_cooldown as f64 / 20.0
                )),
                0xffaaaaaa,
            ));
            event.lines.push((Text::literal("命中敌人回复元素能量，拾取经验可为武器累积强化经验。"), 0xff888888));
        } else {
            event.lines.push((Text::literal("在锻造台：武器 + 强化材料提升强化等级；同名武器可提升精炼等级。"), 0xff888888));
        }
    }

    fn use_item(&self, host: HostSide<'_>, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let def = self.def;
        if def.ability.is_none() {
            return None;
        }
        let HostSide::Server(server) = host else {
            return Some(InteractionResult::Success);
        };
        let Some(player) = server.player(event.player) else {
            return Some(InteractionResult::SuccessServer);
        };
        let burst = player
            .entity()
            .is_crouching(server)
            .unwrap_or(false);
        if combat::cast(server, player, event.hand, event.stack, def, burst) {
            Some(InteractionResult::SuccessServer)
        } else {
            None
        }
    }

    fn hurt_enemy(&self, host: &mut dyn ServerHost, event: &mut HurtEnemyEvent<'_>) {
        combat::hurt_enemy(host, event);
    }

    fn item_bar(&self, _host: &dyn ClientHost, event: &mut ItemBarEvent<'_>) {
        let def = self.def;
        if def.ability.is_none() {
            return;
        }
        let state = State::read(event.stack, def);
        let ratio = (state.energy / f64::from(def.capacity.max(1.0))).clamp(0.0, 1.0) as f32;
        let width = (ratio * 13.0).round().clamp(0.0, 13.0) as i32;
        let colour = if ratio >= 1.0 { 0xfff2c94c } else { 0xff4cc9f0 };
        *event.bar = Some((width, colour));
    }
}

pub(crate) fn def_for_key(key: ItemKey) -> Option<&'static WeaponDef> {
    let keys = memo(&WEAPON_KEYS);
    keys.iter()
        .position(|k| *k == key)
        .and_then(|i| defs::WEAPONS.get(i))
}

#[derive(Default)]
pub struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn item_attribute_modifier(&self, event: &mut ItemAttributeModifierEvent<'_>) {
        if !memo(&WEAPON_KEYS).contains(&event.stack.item()) {
            return;
        }
        let mut damage = None;
        let mut speed = None;
        for entry in event.modifiers.iter() {
            let name = entry.modifier.id.to_string();
            if name == "minecraft:base_attack_damage" {
                damage = Some(entry.modifier.amount);
            } else if name == "minecraft:base_attack_speed" {
                speed = Some(entry.modifier.amount);
            }
        }
        let Some(base_damage) = damage else { return };
        // The stack's data gives the growth; the definition id is not needed for
        // the universal formula, and Song of Broken Pines' speed growth is the
        // only exceptional case (recognised by its 10 base damage / 1.0 speed).
        let data = state::custom_data(event.stack);
        let read = |key: &str, default: i64| -> i64 {
            match data.get(&key.into()) {
                Some(Tag::Int(v)) => i64::from(*v),
                Some(Tag::Long(v)) => *v,
                _ => default,
            }
        };
        let enhancement = read(state::K_ENH, 0).max(0) as f64;
        let refinement = read(state::K_REF, 1).max(1) as f64;
        let add = 0.5 * enhancement + 2.0 * (refinement - 1.0);
        if add == 0.0 {
            return;
        }
        let attack_id = Identifier::parse("minecraft:attack_damage").unwrap();
        let mod_id = Identifier::parse("minecraft:base_attack_damage").unwrap();
        event.modifiers.replace(
            attack_id,
            AttributeModifier::new(mod_id, base_damage + add, AttributeOperation::AddValue),
            EquipmentSlotGroup::MainHand,
        );
        if let Some(base_speed) = speed {
            if (base_damage - 9.0).abs() < 1e-6 && (base_speed + 3.0).abs() < 1e-6 {
                let speed_id = Identifier::parse("minecraft:attack_speed").unwrap();
                let mod_id = Identifier::parse("minecraft:base_attack_speed").unwrap();
                event.modifiers.replace(
                    speed_id,
                    AttributeModifier::new(mod_id, base_speed + 0.1 * enhancement, AttributeOperation::AddValue),
                    EquipmentSlotGroup::MainHand,
                );
            }
        }
    }

    fn item_model_property(&self, host: &dyn ClientHost, event: &mut ItemModelPropertyEvent<'_>) {
        if event.property != "teyvat_equipment:fully_upgraded" {
            return;
        }
        let id = event.stack.item().id(host);
        if let Some(def) = defs::by_id(&id) {
            event.value = State::read(event.stack, def).fully_upgraded(def);
        }
    }

    fn living_incoming_damage(&self, level: &mut dyn LevelRandomHost, event: &mut LivingIncomingDamageEvent<'_>) -> Flow {
        combat::incoming_damage(level, event)
    }

    fn pickup_xp(&self, host: &mut dyn ServerHost, event: &mut PickupXpEvent<'_>) -> Flow {
        combat::pickup_xp(host, event)
    }

    fn prepare_smithing(&self, host: &mut dyn ServerHost, event: &mut PrepareSmithingEvent<'_>) -> Option<ItemStack> {
        smithing::prepare(host, event)
    }

    fn player_item_smithed(&self, host: &mut dyn ServerHost, event: &mut PlayerItemSmithedEvent<'_>) {
        smithing::smithed(host, event);
    }

    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        for def in defs::WEAPONS {
            let full = format!("teyvat_equipment:{}", def.id);
            let key = r.item_key(&full);
            if def.id == "ice_vortex_blade" || def.id == "lightfall_blade" {
                client::remember_weapon_key(def.id, key);
            }
            r.item_part(key, WeaponPart { def });
            let mut keys = memo(&WEAPON_KEYS);
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        effects::register_particles(r);
        effects::register_entities(r);
        // Client key bindings matching the Java mod's skill/burst inputs.
        r.register_key_mapping(
            KeyRegistration::new("skill", "key.keyboard.r")
                .label("key.teyvat_equipment.skill")
                .category("key.teyvat_equipment"),
        );
        r.register_key_mapping(
            KeyRegistration::new("burst", "key.keyboard.g")
                .label("key.teyvat_equipment.burst")
                .category("key.teyvat_equipment"),
        );
    }

    fn register_configs(&self, _host: HostSide, event: &mut RegisterConfigsEvent<'_>) {
        event.configs.push(Config::new("teyvat_equipment", ConfigKind::Common, config::DEFAULT_TEXT));
    }

    fn config_loading(&self, _host: HostSide, event: &mut ConfigLoadingEvent<'_>) {
        if event.config.mod_id == "teyvat_equipment" {
            config::apply_text(&event.config.text);
        }
    }

    fn config_reloading(&self, _host: HostSide, event: &mut ConfigReloadingEvent<'_>) {
        if event.config.mod_id == "teyvat_equipment" {
            config::apply_text(&event.config.text);
        }
    }

    fn register_entity_renderers(&self, _context: &RegistrationContext, event: &mut RegisterEntityRenderersEvent<'_>) {
        client::register_renderers(event);
    }

    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        client::on_input_key(host, event);
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, event: &mut ClientTickPostEvent) {
        client::on_client_tick(host, event);
    }

    fn register_commands(&self, _host: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        commands::register(event.commands);
    }

    fn run_mod_command(&self, host: &mut dyn ServerHost, event: &mut RunModCommandEvent<'_>) -> Flow {
        commands::run(host, event)
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        effects::server_tick(host, event);
        recycling::server_tick(host, event);
    }

}
