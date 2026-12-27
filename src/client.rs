//! Client-side rendering: billboard/quad renderers for the mod's custom entities
//! and item render properties.
use mod_api::*;
use std::sync::Arc;

use crate::effects::ENTITY_KINDS;

/// Draws a textured crossed billboard (two perpendicular planes) or a tinted
/// colored quad, centred on the entity and gently bobbing with its age.
struct QuadRenderer {
    sprite: &'static str,
    tint: u32,
    width: f32,
    height: f32,
}

impl EntityRenderer for QuadRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let bob = (entity.age * 0.15).sin() * 0.06;
        draw.push();
        draw.translate([0.0, bob, 0.0]);
        draw.rotate_about([0.0, 1.0, 0.0], entity.yaw, [0.0, 0.0, 0.0]);
        let w = self.width * 0.5;
        let h = self.height;
        // Plane in XY spanning (-w..w) x (0..h).
        let plane = [
            [-w, h, 0.0],
            [-w, 0.0, 0.0],
            [w, 0.0, 0.0],
            [w, h, 0.0],
        ];
        let uv = [0.0, 0.0, 16.0, 16.0];
        let a = draw.quad(self.sprite, plane, uv, self.tint);
        draw.rotate_about([0.0, 1.0, 0.0], 90.0, [0.0, 0.0, 0.0]);
        let b = draw.quad(self.sprite, plane, uv, self.tint);
        draw.pop();
        if !a && !b { return Err("quad draw refused".into()); }
        Ok(())
    }
}

fn renderer_for(kind: &str) -> Arc<dyn EntityRenderer> {
    let r = match kind {
        "elemental_particle" => QuadRenderer { sprite: "teyvat_equipment:entity/elemental_particle", tint: 0xFFFFFF, width: 0.28, height: 0.28 },
        "bake_kurage" => QuadRenderer { sprite: "teyvat_equipment:entity/bake_kurage", tint: 0xFFFFFF, width: 0.7, height: 0.7 },
        "tea_chair" => QuadRenderer { sprite: "teyvat_equipment:entity/sandrone_tea_chair", tint: 0xFFFFFF, width: 0.9, height: 0.9 },
        "ice_lotus" => QuadRenderer { sprite: "teyvat_equipment:item/ice_lotus_crystal", tint: 0xFFFFFF, width: 0.6, height: 0.6 },
        "ice_pearl" => QuadRenderer { sprite: "minecraft:item/snowball", tint: 0xFFFFFF, width: 0.35, height: 0.35 },
        "pines_sword" => QuadRenderer { sprite: "teyvat_equipment:item/song_of_broken_pines", tint: 0xFFFFFF, width: 0.5, height: 1.1 },
        "sourcewater_droplet" => QuadRenderer { sprite: "minecraft:item/water_bottle", tint: 0xFFFFFF, width: 0.35, height: 0.45 },
        "frostflake_storm" => QuadRenderer { sprite: "teyvat_equipment:entity/ice_lotus_crystal", tint: 0xFFFFFF, width: 1.0, height: 1.0 },
        "freedom_wind" => QuadRenderer { sprite: "minecraft:block/white_concrete", tint: 0xA8F0D0, width: 1.1, height: 1.1 },
        "raiden_effect" => QuadRenderer { sprite: "minecraft:block/white_concrete", tint: 0xC080FF, width: 0.8, height: 1.6 },
        _ => QuadRenderer { sprite: "minecraft:block/white_concrete", tint: 0xFFFFFF, width: 0.4, height: 0.4 },
    };
    Arc::new(r)
}

pub fn register_renderers(event: &mut RegisterEntityRenderersEvent<'_>) {
    for kind in ENTITY_KINDS {
        event.renderers.register(format!("teyvat_equipment:{kind}"), renderer_for(kind));
    }
}
