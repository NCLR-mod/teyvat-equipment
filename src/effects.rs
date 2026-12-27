//! Custom skill entities, particles, sounds and scheduled ability effects.
use mod_api::*;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use crate::defs;
use crate::state::State;

pub static P_CRIT: OnceLock<ParticleKey> = OnceLock::new();
pub static P_HEART: OnceLock<ParticleKey> = OnceLock::new();
pub static P_ENCHANT: OnceLock<ParticleKey> = OnceLock::new();
pub static P_SWEEP: OnceLock<ParticleKey> = OnceLock::new();
pub static P_SNOWFLAKE: OnceLock<ParticleKey> = OnceLock::new();
pub static P_SPARK: OnceLock<ParticleKey> = OnceLock::new();
pub static P_CLOUD: OnceLock<ParticleKey> = OnceLock::new();
pub static P_SPLASH: OnceLock<ParticleKey> = OnceLock::new();
pub static P_END_ROD: OnceLock<ParticleKey> = OnceLock::new();
pub static P_SOUL: OnceLock<ParticleKey> = OnceLock::new();
pub static P_FLASH: OnceLock<ParticleKey> = OnceLock::new();
pub static P_WITCH: OnceLock<ParticleKey> = OnceLock::new();
pub static P_RAIN: OnceLock<ParticleKey> = OnceLock::new();
pub static P_EXPLOSION: OnceLock<ParticleKey> = OnceLock::new();
pub static P_WIND_GUST: OnceLock<ParticleKey> = OnceLock::new();
pub static P_JADE_BOOM: OnceLock<ParticleKey> = OnceLock::new();
pub static P_TOME_BOOM: OnceLock<ParticleKey> = OnceLock::new();

pub fn register_particles(r: &mut dyn Registrar) {
    let _ = P_CRIT.set(r.particle_key("minecraft:crit"));
    let _ = P_HEART.set(r.particle_key("minecraft:heart"));
    let _ = P_ENCHANT.set(r.particle_key("minecraft:enchant"));
    let _ = P_SWEEP.set(r.particle_key("minecraft:sweep_attack"));
    let _ = P_SNOWFLAKE.set(r.particle_key("minecraft:snowflake"));
    let _ = P_SPARK.set(r.particle_key("minecraft:electric_spark"));
    let _ = P_CLOUD.set(r.particle_key("minecraft:cloud"));
    let _ = P_SPLASH.set(r.particle_key("minecraft:splash"));
    let _ = P_END_ROD.set(r.particle_key("minecraft:end_rod"));
    let _ = P_SOUL.set(r.particle_key("minecraft:soul"));
    let _ = P_FLASH.set(r.particle_key("minecraft:flash"));
    let _ = P_WITCH.set(r.particle_key("minecraft:witch"));
    let _ = P_RAIN.set(r.particle_key("minecraft:rain"));
    let _ = P_EXPLOSION.set(r.particle_key("minecraft:explosion"));
    let _ = P_WIND_GUST.set(r.particle_key("teyvat_equipment:wind_gust"));
    let _ = P_JADE_BOOM.set(r.particle_key("teyvat_equipment:jade_sonic_boom"));
    let _ = P_TOME_BOOM.set(r.particle_key("teyvat_equipment:tome_sonic_boom"));
}

/// Custom entity types declared for the Java mod's visual/functional entities.
pub const ENTITY_KINDS: &[&str] = &[
    "elemental_particle",
    "raiden_effect",
    "sourcewater_droplet",
    "ice_lotus",
    "ice_pearl",
    "pines_sword",
    "freedom_wind",
    "frostflake_storm",
    "bake_kurage",
    "tea_chair",
];

pub fn register_entities(r: &mut dyn Registrar) {
    for kind in ENTITY_KINDS {
        let _ = r.declare_general_entity(
            kind,
            GeneralEntityCategory::Misc,
            0.25,
            0.25,
            GeneralSavePolicy::NoSave,
            true,
            8,
            1,
            1,
            &[],
        );
    }
}

pub fn fx(level: LevelRef, host: &mut dyn ServerHost, key: &OnceLock<ParticleKey>, at: [f64; 3], spread: [f64; 3], count: i32) {
    if let Some(particle) = key.get().copied() {
        let options = ParticleOptions::simple(particle);
        let _ = level.send_particles(host, &options, None, at, spread, 0.05, count);
    }
}

pub fn sound(host: &mut dyn ServerHost, level: LevelRef, name: &str, at: [f64; 3], vol: f32, pitch: f32) {
    let _ = level.play_sound(host, name, at, SoundSource::Players, vol, pitch);
}

pub fn damage_around(host: &mut dyn ServerHost, owner: Option<EntityRef>, level: LevelRef, centre: [f64; 3], radius: f64, damage: f32) -> i32 {
    let min = [centre[0] - radius, centre[1] - radius, centre[2] - radius];
    let max = [centre[0] + radius, centre[1] + radius, centre[2] + radius];
    let Some(entities) = level.entities_in(host, min, max) else { return 0 };
    let mut hits = 0;
    for entity in entities {
        if Some(entity) == owner || entity.is_alive(host) != Some(true) || host.living(entity).is_none() { continue; }
        let Some(pos) = entity.position(host) else { continue };
        let d2 = (pos[0]-centre[0]).powi(2) + (pos[1]-centre[1]).powi(2) + (pos[2]-centre[2]).powi(2);
        if d2 > radius * radius { continue; }
        let _ = entity.hurt(host, "minecraft:player_attack", damage, owner, owner);
        hits += 1;
    }
    hits
}

#[derive(Clone)]
struct EntityState {
    kind: String,
    owner: Option<u128>,
    owner_entity: Option<EntityRef>,
    power: f32,
    born: i64,
    life: i64,
    center: [f64; 3],
}

static STATES: OnceLock<Mutex<HashMap<u32, EntityState>>> = OnceLock::new();
fn states() -> &'static Mutex<HashMap<u32, EntityState>> {
    STATES.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn summon(
    host: &mut dyn ServerHost,
    level: LevelRef,
    owner: Option<PlayerRef>,
    kind: &str,
    pos: [f64; 3],
    power: f32,
    life: i64,
) -> Option<EntityRef> {
    let dim = level.dimension().id(host)?;
    let mut nbt = Compound::new();
    nbt.insert("NoGravity".into(), Tag::Byte(1));
    let id = host.summon(&dim, &format!("teyvat_equipment:{kind}"), pos, nbt)?;
    let now = level.game_time(host).unwrap_or(0);
    let owner_uuid = owner.map(|p| p.uuid());
    let owner_entity = owner.map(|p| p.entity());
    states().lock().unwrap_or_else(|e| e.into_inner()).insert(id, EntityState {
        kind: kind.to_owned(),
        owner: owner_uuid,
        owner_entity,
        power,
        born: now,
        life,
        center: pos,
    });
    let _ = id;
    level.entities_in(host, [pos[0]-1.0,pos[1]-1.0,pos[2]-1.0], [pos[0]+1.0,pos[1]+1.0,pos[2]+1.0])
        .and_then(|list| list.into_iter().find(|e| e.id() == id))
}

fn grant_owner_energy(host: &mut dyn ServerHost, owner: Option<PlayerRef>, amount: f64) {
    let Some(player) = owner else { return };
    let Some(living) = host.living(player.entity()) else { return };
    let Some(mut stack) = living.hand_item(host, Hand::Main) else { return };
    let Some(def) = defs::by_id(&stack.item().id(host)) else { return };
    let mut st = State::read(&stack, def);
    if st.energy >= f64::from(def.capacity) { return; }
    st.energy = (st.energy + amount).min(f64::from(def.capacity));
    if st.write(&mut stack, def) {
        crate::combat::write_hand(host, player, Hand::Main, stack);
    }
}

/// Drives one teyvat_equipment custom entity (called from the server tick scan;
/// wasm mods cannot attach EntityPart tick hooks directly).
pub fn tick_one(host: &mut dyn ServerHost, entity: EntityRef, kind: &str) {
    let id = entity.id();
    let now = entity.level(host).and_then(|l| l.game_time(host)).unwrap_or(0);
    let pos = entity.position(host).unwrap_or([0.0, 0.0, 0.0]);
    let level = entity.level(host);
    let mut remove = false;
    {
        let mut map = states().lock().unwrap_or_else(|e| e.into_inner());
        let st = map.entry(id).or_insert_with(|| EntityState {
            kind: kind.to_owned(),
            owner: None,
            owner_entity: None,
            power: 1.0,
            born: now,
            life: 60,
            center: pos,
        });
        let age = now - st.born;
        st.center = pos;
        let owner_p = st.owner.and_then(|u| host.player(u));
        let owner_e = st.owner_entity;
        let lvl = level;
        let power = st.power;
        if let Some(level) = lvl {
            match kind {
                "elemental_particle" => {
                    if age % 4 == 0 && !matches!(age, 0) {
                        fx(level, host, &P_SPARK, [pos[0], pos[1] + 0.4, pos[2]], [0.15, 0.15, 0.15], 2);
                        if age == 20 {
                            grant_owner_energy(host, owner_p, 5.0);
                            sound(host, level, "teyvat_equipment:elemental_particle_absorb", pos, 0.5, 1.2);
                            remove = true;
                        }
                    }
                }
                "raiden_effect" => {
                    if age == 2 {
                        damage_around(host, owner_e, level, pos, 4.5, 4.0 * power);
                        fx(level, host, &P_FLASH, pos, [0.3, 0.3, 0.3], 4);
                        sound(host, level, "minecraft:entity.lightning_bolt.thunder", pos, 1.0, 1.0);
                    }
                    if age % 10 == 0 { fx(level, host, &P_SPARK, pos, [0.5, 0.5, 0.5], 3); }
                    if age > 12 { remove = true; }
                }
                "ice_pearl" => {
                    fx(level, host, &P_SNOWFLAKE, pos, [0.2, 0.2, 0.2], 3);
                    if age == 20 {
                        damage_around(host, owner_e, level, pos, 4.0, 3.0 * power);
                        fx(level, host, &P_SNOWFLAKE, pos, [0.8, 0.8, 0.8], 18);
                        sound(host, level, "minecraft:entity.glass_break", pos, 0.9, 1.3);
                        sound(host, level, "teyvat_equipment:frost_wind", pos, 0.9, 1.0);
                        remove = true;
                    }
                }
                "ice_lotus" => {
                    if age % 8 == 0 {
                        fx(level, host, &P_SNOWFLAKE, [pos[0], pos[1] + 0.5, pos[2]], [0.6, 0.4, 0.6], 4);
                        grant_owner_energy(host, owner_p, 2.0);
                    }
                    if age > 120 { remove = true; }
                }
                "pines_sword" => {
                    fx(level, host, &P_CLOUD, pos, [0.4, 0.4, 0.4], 2);
                    if age == 8 {
                        damage_around(host, owner_e, level, pos, 3.5, 2.5 * power);
                        fx(level, host, &P_SWEEP, pos, [0.6, 0.4, 0.6], 12);
                        sound(host, level, "minecraft:block.amethyst_block.chime", pos, 1.0, 0.8);
                        remove = true;
                    }
                }
                "freedom_wind" => {
                    if age % 6 == 0 {
                        fx(level, host, &P_CLOUD, pos, [1.0, 0.5, 1.0], 6);
                        damage_around(host, owner_e, level, pos, 4.5, 1.0 * power);
                    }
                    if age > 30 { remove = true; }
                }
                "sourcewater_droplet" => {
                    fx(level, host, &P_SPLASH, pos, [0.2, 0.2, 0.2], 3);
                    if age == 16 {
                        grant_owner_energy(host, owner_p, 4.0);
                        if let Some(p) = owner_p {
                            if let Some(living) = host.living(p.entity()) {
                                if let Some(mh) = living.max_health(host) { let _ = living.heal(host, mh * 0.05); }
                            }
                        }
                        remove = true;
                    }
                }
                "frostflake_storm" => {
                    if age % 5 == 0 {
                        fx(level, host, &P_SNOWFLAKE, pos, [1.2, 0.8, 1.2], 8);
                        damage_around(host, owner_e, level, pos, 3.0, 0.8 * power);
                    }
                    if age > 60 { remove = true; }
                }
                "bake_kurage" => {
                    if age % 10 == 0 { fx(level, host, &P_HEART, [pos[0], pos[1] + 0.4, pos[2]], [0.4, 0.3, 0.4], 2); }
                    if age > 80 { remove = true; }
                }
                "tea_chair" => {
                    if age > 600 { remove = true; }
                }
                _ => { if age > 60 { remove = true; } }
            }
        }
        if remove { map.remove(&id); }
    }
    if remove { let _ = entity.remove(host, RemovalReason::Discarded); }
}

#[derive(Clone, Copy, PartialEq)]
pub enum TaskKind { Nova, Rain, HealField, PinesPulse, FrostStorm, WindVortex, TomeBeam, Thunder }

#[derive(Clone)]
struct Task {
    due: i64,
    dimension: String,
    owner: Option<PlayerRef>,
    owner_entity: Option<EntityRef>,
    ability: &'static str,
    kind: TaskKind,
    center: [f64; 3],
    radius: f64,
    damage: f32,
    heal: f32,
    pulses: u8,
    interval: i64,
    facing: [f64; 2],
}

static TASKS: OnceLock<Mutex<Vec<Task>>> = OnceLock::new();
fn tasks() -> &'static Mutex<Vec<Task>> {
    TASKS.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn schedule(host: &mut dyn ServerHost, level: LevelRef, owner: PlayerRef, ability: &'static str, kind: TaskKind, center: [f64; 3], radius: f64, damage: f32, heal: f32, pulses: u8, interval: i64) {
    let Some(dimension) = level.dimension().id(host) else { return };
    let now = level.game_time(host).unwrap_or(0);
    let r = owner.entity().rotation(host).unwrap_or([0.0, 0.0]);
    let facing = [f64::from(r[0]), f64::from(r[1])];
    tasks().lock().unwrap_or_else(|e| e.into_inner()).push(Task {
        due: now + interval,
        dimension,
        owner: Some(owner),
        owner_entity: Some(owner.entity()),
        ability,
        kind,
        center,
        radius,
        damage,
        heal,
        pulses,
        interval,
        facing,
    });
}

pub fn pending_lines() -> Vec<String> {
    tasks().lock().unwrap_or_else(|e| e.into_inner()).iter()
        .map(|t| format!("{} | due tick {}", t.ability, t.due))
        .collect()
}

/// `server_tick`: advances scheduled ability effects for the current dimension.
pub fn server_tick(host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
    let ServerTickPhase::ServerTickEnd { world_running: true } = event.phase else { return };
    // Tick custom entity rows visible around online players.
    for level in host.levels().list_levels() {
        let Some(players) = level.online_players(host) else { continue };
        for p in players {
            let Some(pp) = p.entity().position(host) else { continue };
            let Some(ents) = level.entities_in(host, [pp[0]-32.0, pp[1]-16.0, pp[2]-32.0], [pp[0]+32.0, pp[1]+16.0, pp[2]+32.0]) else { continue };
            for ent in ents {
                let Some(key) = ent.kind(host) else { continue };
                let id = key.id(host);
                if let Some(kind) = id.strip_prefix("teyvat_equipment:") {
                    tick_one(host, ent, kind);
                }
            }
        }
    }
    let mut queue: Vec<Task> = std::mem::take(&mut *tasks().lock().unwrap_or_else(|e| e.into_inner()));
    if queue.is_empty() { return; }
    let levels = host.levels().list_levels();
    let owner = host.players().acting_player();
    let now = levels.first().and_then(|l| l.game_time(host)).unwrap_or(0);
    let mut keep = Vec::new();
    for mut t in queue.drain(..) {
        if t.due > now {
            keep.push(t);
            continue;
        }
        let Some(level) = levels.iter().copied().find(|l| l.dimension().id(host).as_deref() == Some(t.dimension.as_str())) else {
            continue;
        };
        match t.kind {
            TaskKind::Nova => {
                damage_around(host, t.owner_entity, level, t.center, t.radius, t.damage);
                fx(level, host, &P_SNOWFLAKE, t.center, [t.radius*0.4, 0.4, t.radius*0.4], 16);
                sound(host, level, "teyvat_equipment:frost_wind", t.center, 1.0, 0.9);
            }
            TaskKind::Rain => {
                fx(level, host, &P_SNOWFLAKE, t.center, [t.radius*0.5, 0.2, t.radius*0.5], 10);
                damage_around(host, t.owner_entity, level, t.center, t.radius, t.damage);
                if t.pulses % 3 == 0 { sound(host, level, "minecraft:entity.snow_golem.shoot", t.center, 0.6, 1.3); }
            }
            TaskKind::HealField => {
                if let Some(p) = t.owner.and_then(|p| host.player(p.uuid()).or(Some(p))) {
                    if let Some(living) = host.living(p.entity()) {
                        if let Some(mh) = living.max_health(host) { let _ = living.heal(host, mh * t.heal); }
                    }
                    if let Some(pos) = p.entity().position(host) {
                        fx(level, host, &P_HEART, [pos[0], pos[1] + 1.0, pos[2]], [0.8, 0.5, 0.8], 8);
                        fx(level, host, &P_SPLASH, t.center, [t.radius*0.4, 0.3, t.radius*0.4], 12);
                        damage_around(host, t.owner_entity, level, t.center, t.radius, t.damage);
                    }
                }
            }
            TaskKind::PinesPulse => {
                fx(level, host, &P_CLOUD, t.center, [t.radius*0.4, 0.4, t.radius*0.4], 10);
                damage_around(host, t.owner_entity, level, t.center, t.radius, t.damage);
                sound(host, level, "minecraft:block.amethyst_block.chime", t.center, 0.8, 0.9 + (8 - t.pulses) as f32 * 0.03);
            }
            TaskKind::FrostStorm => {
                fx(level, host, &P_SNOWFLAKE, t.center, [t.radius*0.5, 0.6, t.radius*0.5], 18);
                fx(level, host, &P_FLASH, t.center, [0.4, 0.4, 0.4], 2);
                damage_around(host, t.owner_entity, level, t.center, t.radius, t.damage);
                if t.pulses % 2 == 0 { sound(host, level, "minecraft:entity.glass_break", t.center, 0.5, 1.4); }
            }
            TaskKind::WindVortex => {
                fx(level, host, &P_CLOUD, t.center, [t.radius*0.5, 0.8, t.radius*0.5], 14);
                if let Some(key) = P_WIND_GUST.get().copied() {
                    let _ = level.send_particles(host, &ParticleOptions::simple(key), None, t.center, [t.radius*0.5, 0.5, t.radius*0.5], 0.02, 10);
                }
                damage_around(host, t.owner_entity, level, t.center, t.radius, t.damage);
                sound(host, level, "teyvat_equipment:wind_burst", t.center, 0.8, 1.0);
            }
            TaskKind::TomeBeam => {
                let yaw = f64::from(t.facing[0]).to_radians();
                let dir = [-yaw.sin(), 0.0, yaw.cos()];
                for step in 1..=8 {
                    let at = [t.center[0] + dir[0] * step as f64 * 1.5, t.center[1], t.center[2] + dir[2] * step as f64 * 1.5];
                    damage_around(host, t.owner_entity, level, at, 1.3, t.damage);
                    fx(level, host, &P_END_ROD, at, [0.15, 0.15, 0.15], 4);
                    if let Some(key) = P_TOME_BOOM.get().copied() {
                        let _ = level.send_particles(host, &ParticleOptions::simple(key), None, at, [0.2, 0.2, 0.2], 0.0, 1);
                    }
                }
                sound(host, level, "minecraft:entity.warden.sonic_boom", t.center, 1.0, 1.1);
            }
            TaskKind::Thunder => {
                damage_around(host, t.owner_entity, level, t.center, t.radius, t.damage);
                fx(level, host, &P_FLASH, t.center, [0.4, 1.2, 0.4], 10);
                fx(level, host, &P_SPARK, t.center, [0.6, 1.0, 0.6], 16);
                sound(host, level, "minecraft:item.trident.thunder", t.center, 1.0, 1.0);
            }
        }
        t.pulses = t.pulses.saturating_sub(1);
        if t.pulses > 0 {
            t.due = now + t.interval;
            keep.push(t);
        }
    }
    let _ = owner;
    tasks().lock().unwrap_or_else(|e| e.into_inner()).extend(keep);
}
