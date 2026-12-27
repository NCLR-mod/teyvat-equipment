//! Client rendering and key input:
//! - multi-part 3D entity models with per-entity animations (baked from cubes /
//!   textured quads, matching the Java renderers' shapes and motion),
//! - animated 4x4 sprite-sheet billboards for elemental_particle / water droplet,
//! - real item-model rendering for the summoned Pines Sword,
//! - R / G skill keys injected into the vanilla use-item path.
use mod_api::*;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::collections::HashMap;

use crate::effects::ENTITY_KINDS;

static SWORD_KEYS: OnceLock<Mutex<HashMap<String, ItemKey>>> = OnceLock::new();

pub fn remember_weapon_key(id: &str, key: ItemKey) {
    SWORD_KEYS.get_or_init(|| Mutex::new(HashMap::new()))
        .lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_owned(), key);
}

fn sword_key(id: &str) -> Option<ItemKey> {
    SWORD_KEYS.get()?.lock().ok()?.get(id).copied()
}

fn solid_cube(draw: &mut dyn BlockEntityDrawContext, from: [f32; 3], to: [f32; 3], tint: u32) -> bool {
    let f = CubeFace::new("minecraft:block/white_concrete");
    draw.cube(from, to, [Some(f), Some(f), Some(f), Some(f), Some(f), Some(f)], tint)
}

fn textured_cube(draw: &mut dyn BlockEntityDrawContext, from: [f32; 3], to: [f32; 3], sprite: &str, tint: u32) -> bool {
    let f = CubeFace::new(sprite);
    draw.cube(from, to, [Some(f), Some(f), Some(f), Some(f), Some(f), Some(f)], tint)
}

fn billboard_plane(w: f32, h: f32) -> [[f32; 3]; 4] {
    let hw = w * 0.5;
    [[-hw, h, 0.0], [-hw, 0.0, 0.0], [hw, 0.0, 0.0], [hw, h, 0.0]]
}

/// Animated 4x4 sprite-sheet billboard (EnergyParticleRenderer /
/// SourcewaterDropletRenderer: frames 0..3 or 4..7, stepping every 4 ticks).
struct SpriteSheetRenderer {
    sprite: &'static str,
    frame_start: usize,
    size: f32,
    tint: u32,
}

impl EntityRenderer for SpriteSheetRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let frame = self.frame_start + (entity.age as usize / 4) % 4;
        let col = (frame % 4) as f32;
        let row = (frame / 4) as f32;
        // 4x4 sheet: each frame is 4 texels of 16.
        let uv = [col * 4.0, row * 4.0, col * 4.0 + 4.0, row * 4.0 + 4.0];
        let w = self.size * 0.5;
        let plane = [[-w, self.size, 0.0], [-w, 0.0, 0.0], [w, 0.0, 0.0], [w, self.size, 0.0]];
        draw.push();
        draw.translate([0.0, -self.size * 0.35, 0.0]);
        let a = draw.quad(self.sprite, plane, uv, self.tint);
        draw.rotate_about([0.0, 1.0, 0.0], 90.0, [0.0, 0.0, 0.0]);
        let b = draw.quad(self.sprite, plane, uv, self.tint);
        draw.pop();
        if !a && !b { Err("sprite sheet quad refused".into()) } else { Ok(()) }
    }
}

/// End-crystal style nested rotating shells (IcePearlRenderer).
struct IcePearlRenderer;

impl EntityRenderer for IcePearlRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let age = entity.age;
        let bob = (age * 0.12).sin() * 0.07;
        draw.push();
        draw.translate([0.0, bob + 0.55, 0.0]);
        draw.scale([1.35, 1.35, 1.35]);
        for layer in 0..3 {
            let scale = [1.0f32, 0.72, 0.45][layer];
            let tint = [0x79DFFFu32, 0x8FE8FF, 0xEAFBFF][layer];
            draw.push();
            draw.scale([scale, scale, scale]);
            draw.rotate_about([0.0, 1.0, 0.0], age * 3.0 + layer as f32 * 37.0, [0.0, 0.0, 0.0]);
            draw.rotate_about([0.7071, 0.0, 0.7071], 60.0, [0.0, 0.0, 0.0]);
            textured_cube(draw, [-0.28, -0.28, -0.28], [0.28, 0.28, 0.28], "teyvat_equipment:entity/ice_lotus_crystal", tint);
            draw.rotate_about([0.0, 0.0, 1.0], 45.0, [0.0, 0.0, 0.0]);
            textured_cube(draw, [-0.2, -0.2, -0.2], [0.2, 0.2, 0.2], "teyvat_equipment:entity/ice_lotus_crystal", tint);
            draw.pop();
        }
        // Core crystal.
        draw.scale([0.24, 0.24, 0.24]);
        draw.rotate_about([0.0, 1.0, 0.0], -age * 5.0, [0.0, 0.0, 0.0]);
        textured_cube(draw, [-0.3, -0.3, -0.3], [0.3, 0.3, 0.3], "teyvat_equipment:entity/ice_lotus_crystal", 0xFFEAFBFF);
        draw.pop();
        Ok(())
    }
}

/// Squid-styled Bake-Kurage: mantle + 8 two-segment animated tentacles.
struct BakeKurageRenderer;

impl EntityRenderer for BakeKurageRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let age = entity.age;
        let pulse = ((age * 0.3).sin() * 0.5 + 0.5).max(0.0);
        let bob = (age * 0.10).sin() * 0.05 + pulse * 0.08;
        draw.push();
        draw.translate([0.0, 0.34 + bob, 0.0]);
        draw.rotate_about([0.0, 1.0, 0.0], age * 2.5, [0.0, 0.0, 0.0]);
        draw.scale([0.42, 0.42, 0.42]);
        let sprite = "teyvat_equipment:entity/bake_kurage";
        // Mantle (body) plus head dome, tinted warm glow.
        textured_cube(draw, [-5.0, 0.0, -5.0], [5.0, 10.0, 5.0], sprite, 0xFFFFFF);
        textured_cube(draw, [-3.5, 10.0, -3.5], [3.5, 14.0, 3.5], sprite, 0xFFF0D0);
        // Eight tentacles, each two hinged segments swinging with age.
        for i in 0..8 {
            let angle = i as f32 * std::f32::consts::TAU / 8.0;
            let sx = angle.cos();
            let sz = angle.sin();
            draw.push();
            draw.rotate_about([0.0, 1.0, 0.0], i as f32 * 45.0, [0.0, 0.0, 0.0]);
            let swing = (age * 0.25 + i as f32 * 0.7).sin() * 10.0;
            draw.rotate_about([1.0, 0.0, 0.0], swing, [0.0, 0.0, 0.0]);
            textured_cube(draw, [-1.2, -6.0, 3.5], [1.2, 0.0, 6.0], sprite, 0xFFFFFF);
            draw.rotate_about([1.0, 0.0, 0.0], swing * 1.6, [0.0, -6.0, 0.0]);
            textured_cube(draw, [-1.0, -12.0, 3.8], [1.0, -6.0, 5.8], sprite, 0xFFE8D0);
            draw.pop();
            let _ = (sx, sz);
        }
        draw.pop();
        Ok(())
    }
}

/// Sandrone Tea Chair: seat, backrest, armrests, four legs, rotating inner ring
/// and tea tray, with the Java model's startup bounce and idle sway.
struct TeaChairRenderer;

impl EntityRenderer for TeaChairRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let age = entity.age;
        let startup = (age / 20.0).min(1.0);
        let bounce = if startup < 0.25 { (startup / 0.25) * std::f32::consts::PI * 0.08 } else { 0.0 };
        draw.push();
        draw.translate([0.0, (age * 0.16).sin() * 0.025, 0.0]);
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - entity.yaw, [0.0, 0.0, 0.0]);
        draw.scale([1.0, 1.0, 1.0]);
        let wood = 0x8B5A2B;
        let light = 0xD9B98C;
        let gold = 0xE8C86A;
        let dark = 0x5C3A1E;
        // Four legs.
        for (x0, z0) in [(-0.42f32, -0.42f32), (0.28, -0.42), (-0.42, 0.28), (0.28, 0.28)] {
            solid_cube(draw, [x0, 0.0, z0], [x0 + 0.14, 0.52 + bounce, z0 + 0.14], dark);
        }
        // Seat slab and cushion.
        solid_cube(draw, [-0.48, 0.52 + bounce, -0.48], [0.48, 0.62 + bounce, 0.48], wood);
        solid_cube(draw, [-0.42, 0.62 + bounce, -0.42], [0.42, 0.70 + bounce, 0.42], light);
        // Backrest frame and two slats.
        solid_cube(draw, [-0.48, 0.60 + bounce, -0.52], [0.48, 1.70 + bounce, -0.44], wood);
        solid_cube(draw, [-0.38, 1.02 + bounce, -0.46], [0.38, 1.20 + bounce, -0.36], gold);
        solid_cube(draw, [-0.32, 1.32 + bounce, -0.46], [0.32, 1.50 + bounce, -0.36], light);
        // Armrests.
        let sway = (age * 0.08).sin() * 0.02;
        solid_cube(draw, [-0.52, 0.96 + bounce, -0.44], [-0.36, 1.04 + bounce + sway, 0.44], wood);
        solid_cube(draw, [0.36, 0.96 + bounce, -0.44], [0.52, 1.04 + bounce - sway, 0.44], wood);
        // Rotating inner ring + tea tray (the authored hexadecagon track).
        draw.push();
        draw.translate([0.0, 1.74 + bounce, 0.0]);
        draw.rotate_about([0.0, 1.0, 0.0], age * 30.0, [0.0, 0.0, 0.0]);
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::TAU / 8.0;
            let cx = a.cos() * 0.34;
            let cz = a.sin() * 0.34;
            solid_cube(draw, [cx - 0.06, -0.03, cz - 0.06], [cx + 0.06, 0.03, cz + 0.06], gold);
        }
        solid_cube(draw, [-0.14, -0.04, -0.14], [0.14, 0.04, 0.14], 0x8FB8C8);
        draw.pop();
        draw.pop();
        Ok(())
    }
}

/// Pines Sword: renders the actual sword item model (ice_vortex_blade /
/// lightfall_blade) standing in the ground and oscillating like the Java renderer.
struct PinesSwordRenderer;

impl EntityRenderer for PinesSwordRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let age = entity.age;
        let key = sword_key("ice_vortex_blade").or_else(|| sword_key("lightfall_blade"));
        let Some(key) = key else { return Ok(()) };
        let Some(stack) = ItemStack::new(key, 1) else { return Ok(()) };
        draw.push();
        draw.translate([0.0, 0.9 + (age * 0.1).sin() * 0.05, 0.0]);
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - entity.yaw + (age * 2.0).sin() * 8.0, [0.0, 0.0, 0.0]);
        draw.rotate_about([0.0, 0.0, 1.0], 135.0 + (age * 0.2).sin() * 4.0, [0.0, 0.0, 0.0]);
        let s = 1.25 + (age * 0.3).sin() * 0.06;
        draw.scale([s, s, s]);
        draw.item(&stack, ItemDisplayContext::None, Some(entity.yaw), entity.id as i32);
        draw.pop();
        Ok(())
    }
}

/// Raiden resolve wheel: rotating ground ring, eight orbiting nodes, storm-eye
/// billboard and vertical electro pillars.
struct RaidenEffectRenderer;

impl EntityRenderer for RaidenEffectRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let age = entity.age;
        let pulse = 1.0 + (age * 0.35).sin() * 0.08;
        draw.push();
        draw.translate([0.0, 0.15, 0.0]);
        // Horizontal resolve base ring (quad lying flat), rotating.
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], age * 40.0, [0.0, 0.0, 0.0]);
        draw.rotate_about([1.0, 0.0, 0.0], 90.0, [0.0, 0.0, 0.0]);
        let ring = [[-1.1, 1.1, 0.0], [-1.1, -1.1, 0.0], [1.1, -1.1, 0.0], [1.1, 1.1, 0.0]];
        draw.quad("teyvat_equipment:effect/raiden_resolve_ring", ring, [0.0, 0.0, 16.0, 16.0], 0xFFFFFF);
        draw.pop();
        // Eight nodes around the ring.
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::TAU / 8.0 + age * 0.12;
            let r = 0.94;
            let cx = a.cos() * r;
            let cz = a.sin() * r;
            let size = 0.13 * pulse;
            draw.push();
            draw.translate([cx, 0.12 + (age * 0.3 + i as f32).sin() * 0.05, cz]);
            draw.rotate_about([0.0, 1.0, 0.0], age * 50.0, [0.0, 0.0, 0.0]);
            textured_cube(draw, [-size, -size, -size], [size, size, size], "teyvat_equipment:effect/raiden_resolve_nodes", 0xE0C0FF);
            draw.pop();
        }
        // Vertical electro pillars (cubes) with pulsing height.
        let h = 1.1 + (age * 0.5).sin() * 0.25;
        solid_cube(draw, [-0.08, 0.0, -0.08], [0.08, h, 0.08], 0xB070FF);
        solid_cube(draw, [-0.05, 0.0, 0.6], [0.05, h * 0.7, 0.7], 0xD8A0FF);
        solid_cube(draw, [-0.05, 0.0, -0.7], [0.05, h * 0.7, -0.6], 0x8A50FF);
        // Storm eye billboards at the centre, crossed.
        let eye = [[-0.44, 0.88, 0.0], [-0.44, 0.0, 0.0], [0.44, 0.0, 0.0], [0.44, 0.88, 0.0]];
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], -age * 25.0, [0.0, 0.0, 0.0]);
        draw.quad("teyvat_equipment:effect/raiden_stormy_eye", eye, [0.0, 0.0, 16.0, 16.0], 0xFFFFFF);
        draw.rotate_about([0.0, 1.0, 0.0], 90.0, [0.0, 0.0, 0.0]);
        draw.quad("teyvat_equipment:effect/raiden_stormy_eye", eye, [3.0, 3.0, 13.0, 13.0], 0xFFFFFF);
        draw.pop();
        draw.pop();
        Ok(())
    }
}

/// Frostflake storm: rotating six-armed frost crystal made of cubes + orbiting
/// snowflake shards.
struct FrostStormRenderer;

impl EntityRenderer for FrostStormRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let age = entity.age;
        draw.push();
        draw.translate([0.0, 0.9, 0.0]);
        draw.rotate_about([0.0, 1.0, 0.0], age * 12.0, [0.0, 0.0, 0.0]);
        draw.rotate_about([1.0, 0.0, 0.0], 35.0, [0.0, 0.0, 0.0]);
        for i in 0..6 {
            draw.push();
            draw.rotate_about([0.0, 1.0, 0.0], i as f32 * 60.0, [0.0, 0.0, 0.0]);
            solid_cube(draw, [-0.06, -0.06, 0.0], [0.06, 0.06, 0.9], 0xBFEFFF);
            solid_cube(draw, [0.55, -0.05, -0.05], [0.7, 0.05, 0.05], 0xE0F8FF);
            solid_cube(draw, [0.32, -0.28, -0.04], [0.42, -0.18, 0.04], 0xE0F8FF);
            solid_cube(draw, [0.32, 0.18, -0.04], [0.42, 0.28, 0.04], 0xE0F8FF);
            draw.pop();
        }
        // Orbiting snowflake shards.
        for i in 0..6 {
            let a = i as f32 * std::f32::consts::TAU / 6.0 - age * 0.2;
            let r = 1.15;
            let y = (age * 0.15 + i as f32).sin() * 0.25;
            draw.push();
            draw.translate([a.cos() * r, y, a.sin() * r]);
            draw.rotate_about([0.0, 1.0, 0.0], age * 90.0, [0.0, 0.0, 0.0]);
            let p = billboard_plane(0.22, 0.22);
            draw.quad("teyvat_equipment:entity/ice_lotus_crystal", p, [0.0, 0.0, 16.0, 16.0], 0xBFEFFF);
            draw.rotate_about([0.0, 1.0, 0.0], 90.0, [0.0, 0.0, 0.0]);
            draw.quad("teyvat_equipment:entity/ice_lotus_crystal", p, [0.0, 0.0, 16.0, 16.0], 0xBFEFFF);
            draw.pop();
        }
        draw.pop();
        Ok(())
    }
}

/// Freedom-Sworn wind swirl: three stacked counter-rotating rings of cubes
/// spiralling upward.
struct WindSwirlRenderer;

impl EntityRenderer for WindSwirlRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let age = entity.age;
        draw.push();
        draw.translate([0.0, 0.35, 0.0]);
        for ring in 0..3 {
            let r = 0.55 + ring as f32 * 0.28;
            let speed = if ring % 2 == 0 { 1.0 } else { -0.8 };
            let y = ring as f32 * 0.32 + (age * 0.2 + ring as f32).sin() * 0.1;
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0 + age * 0.15 * speed * (1.0 + ring as f32 * 0.3);
                let cx = a.cos() * r;
                let cz = a.sin() * r;
                let size = 0.07 + (i % 2) as f32 * 0.03;
                solid_cube(draw, [cx - size, y - 0.05, cz - size], [cx + size, y + 0.05, cz + size], if ring % 2 == 0 { 0xA8F0D0 } else { 0xE0FFF0 });
            }
        }
        draw.pop();
        Ok(())
    }
}

/// Fallback legacy renderer for any remaining kind (colored crystal cube).
struct SimpleCubeRenderer;

impl EntityRenderer for SimpleCubeRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        draw.push();
        draw.translate([0.0, 0.15 + (entity.age * 0.15).sin() * 0.05, 0.0]);
        draw.rotate_about([0.0, 1.0, 0.0], entity.age * 40.0, [0.0, 0.0, 0.0]);
        solid_cube(draw, [-0.15, 0.0, -0.15], [0.15, 0.3, 0.15], 0xC0A0FF);
        draw.pop();
        Ok(())
    }
}

fn renderer_for(kind: &str) -> Arc<dyn EntityRenderer> {
    match kind {
        "elemental_particle" => Arc::new(SpriteSheetRenderer { sprite: "teyvat_equipment:entity/elemental_particle", frame_start: 0, size: 0.45, tint: 0x96DCFF }),
        "sourcewater_droplet" => Arc::new(SpriteSheetRenderer { sprite: "teyvat_equipment:entity/elemental_particle", frame_start: 4, size: 0.55, tint: 0x194BEB }),
        "ice_pearl" => Arc::new(IcePearlRenderer),
        "bake_kurage" => Arc::new(BakeKurageRenderer),
        "tea_chair" => Arc::new(TeaChairRenderer),
        "pines_sword" => Arc::new(PinesSwordRenderer),
        "raiden_effect" => Arc::new(RaidenEffectRenderer),
        "frostflake_storm" => Arc::new(FrostStormRenderer),
        "freedom_wind" => Arc::new(WindSwirlRenderer),
        "ice_lotus" => Arc::new(IceLotusRenderer),
        _ => Arc::new(SimpleCubeRenderer),
    }
}

/// Ice Lotus: six opening crystal petals around a glowing core.
struct IceLotusRenderer;

impl EntityRenderer for IceLotusRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let age = entity.age;
        let open = 25.0 + (age * 0.1).sin() * 12.0;
        draw.push();
        draw.translate([0.0, 0.12, 0.0]);
        draw.rotate_about([0.0, 1.0, 0.0], age * 8.0, [0.0, 0.0, 0.0]);
        for i in 0..6 {
            draw.push();
            draw.rotate_about([0.0, 1.0, 0.0], i as f32 * 60.0, [0.0, 0.0, 0.0]);
            draw.rotate_about([1.0, 0.0, 0.0], open, [0.0, 0.0, 0.0]);
            solid_cube(draw, [-0.07, -0.02, 0.06], [0.07, 0.04, 0.58], 0x9FE8FF);
            solid_cube(draw, [-0.04, -0.02, 0.58], [0.04, 0.04, 0.78], 0xD8F8FF);
            draw.pop();
        }
        solid_cube(draw, [-0.1, 0.0, -0.1], [0.1, 0.18, 0.1], 0xFFF2A0);
        draw.pop();
        Ok(())
    }
}

pub fn register_renderers(event: &mut RegisterEntityRenderersEvent<'_>) {
    for kind in ENTITY_KINDS {
        event.renderers.register(format!("teyvat_equipment:{kind}"), renderer_for(kind));
    }
}

// ---------------- Client key input: R = skill, G = burst --------------------
static RELEASE_SNEAK_AT: AtomicI64 = AtomicI64::new(-1);

fn press_use_with_sneak(host: &mut dyn ClientHost, burst: bool) {
    if burst {
        let _ = host.set_mapping_down("key.sneak", true);
        RELEASE_SNEAK_AT.store(host.millis() as i64 + 150, Ordering::Relaxed);
    }
    let _ = host.click_mapping("key.use");
}

pub fn on_input_key(host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
    if event.action != KeyAction::Press { return; }
    let is_skill = event.key == "key.keyboard.r";
    let is_burst = event.key == "key.keyboard.g";
    if !is_skill && !is_burst { return; }
    press_use_with_sneak(host, is_burst);
}

pub fn on_client_tick(host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
    let due = RELEASE_SNEAK_AT.load(Ordering::Relaxed);
    if due >= 0 && host.millis() as i64 >= due {
        let _ = host.set_mapping_down("key.sneak", false);
        RELEASE_SNEAK_AT.store(-1, Ordering::Relaxed);
    }
}
