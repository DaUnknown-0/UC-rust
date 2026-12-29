//! The local player was given a role: a warm flash, a sound and a few sparks around him. The same for every role, so nobody can tell from it which one.
use crate::prelude::*;
use tor::Helpers;

const GOLD: Color = Color::rgb(1.0, 0.82, 0.35);
const PALE: Color = Color::rgb(1.0, 0.97, 0.88);
static SOUND: Cue = Cue::new("uc_reveal", asset!("uc_reveal.ogg"));
pub fn play() {
    let Some(me) = now::me() else { return };
    Helpers::showFlash(GOLD, 0.6, "");
    SOUND.play_private(0.8);
    fx::burst(fx::Burst { name: "UCRevealFx", at: me.GetTruePosition(), count: 14, sprite: |i| if i % 3 == 0 { fx::streak() } else { fx::dot() }, private: true, ..fx::Burst::NONE }, |parts, t, seed| {
        let ease = 1.0 - (1.0 - t) * (1.0 - t);
        for (i, p) in parts.iter().enumerate() {
            let (turn, v) = (fx::hash(seed + i as i32) * std::f32::consts::TAU, fx::hash(seed + i as i32 * 7 + 3));
            let r = 0.10 + ease * (0.55 + 0.35 * v);
            p.at(v3(turn.cos() * r, turn.sin() * r + ease * 0.35, 0.0));
            if i % 3 == 0 { p.turn(turn.to_degrees()); p.stretch(0.30 * (1.0 - t * 0.5), 0.08); } else { p.scale((0.22 + 0.16 * v) * (1.0 - t * 0.4)); }
            p.tint(if i % 3 != 0 && i % 5 == 0 { PALE.alpha((1.0 - t * 3.0).max(0.0)) } else { PALE.lerp(GOLD, v).alpha((1.0 - ease) * 0.9) });
        }
    });
}
