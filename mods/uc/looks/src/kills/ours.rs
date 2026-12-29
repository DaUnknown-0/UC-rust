//! The scenes of the roles of this mod.
use super::stage::*;
use super::Cast;
use uc_base::prelude::*;
use uc_base::{asset, fx::{self, lerp}, ports::Scene};

static BANG: Cue = art::sound("tesla_discharge");
static BOOM: Cue = art::sound("maniac_explosion");
static ZAP: Cue = Cue::new("saboteur_zap", asset!("saboteur_zap.ogg"));
static GURGLE: Cue = Cue::new("poisoner_poison", asset!("poisoner_poison.ogg"));
static VANISH: Cue = Cue::new("shade_vanish", asset!("shade_vanish.ogg"));
static MAUL: Cue = Cue::new("werewolf_kill", asset!("werewolf_kill.ogg"));
static SWALLOW: Cue = Cue::new("pelican_swallow", asset!("pelican_swallow.ogg"));

const METAL: Color = Color::rgb(0.86, 0.90, 0.98);
const TEAL: Color = Color::rgb(0.32, 0.86, 0.82);
pub fn boom() { BOOM.play(1.0) }

pub fn build(s: &mut Stage, c: &Cast) {
    match c.scene {
        Scene::Tesla => {
            s.seconds = 1.5;
            s.killer = s.fig(c.killer, false, -4.2, FLOOR, 10);
            s.victim = s.fig(c.victim, true, 4.2, FLOOR, 10);
            s.a = s.hidden(BOLT_A.get(), 0.0, 0.05, 20, 1.0).glow();
            s.b = s.hidden(BOLT_B.get(), 0.0, 0.05, 20, 1.0).glow();
            s.particles(6, fx::spark(), Color::rgb(0.55, 0.92, 1.0), 30, true);
        }
        Scene::SaboteurTask => {
            s.seconds = 1.55;
            s.victim = s.fig(c.victim, false, -0.9, -0.4, 10);
            s.a = s.pic(CONSOLE.get(), 1.15, -0.25, 12, 1.05);
            s.b = s.hidden(BOLT_A.get(), 0.2, -0.1, 20, 0.45).glow();
            s.particles(7, fx::spark(), Color::rgb(1.0, 0.85, 0.35), 30, true);
        }
        Scene::Poisoner => {
            s.seconds = 1.7;
            s.victim = s.fig(c.victim, false, 0.0, -0.45, 10);
            s.a = s.pic(VIAL.get(), 1.6, 2.6, 14, 0.8);
            s.particles(9, fx::dot(), Color::rgb(0.45, 0.95, 0.45), 30, true);
        }
        Scene::Shade => {
            s.seconds = 1.7;
            s.killer = s.fig(c.killer, false, -1.35, 0.25, 8);
            s.victim = s.fig(c.victim, true, 0.6, -0.4, 10);
            s.a = s.pic(SHADOW.get(), 0.6, -3.6, 14, 2.2);
            s.particles(6, fx::smoke(), Color::rgb(0.45, 0.3, 0.7), 16, false);
        }
        Scene::ManiacBomb => {
            s.seconds = 1.5;
            s.victim = s.fig(c.victim, true, 1.1, -0.4, 10);
            s.a = s.pic(BOMB.get(), -1.1, 3.2, 12, 1.0);
            s.b = s.hidden(BURST.get(), -0.6, -0.2, 40, 0.3);
            s.particles(8, fx::smoke(), Color::rgb(0.45, 0.45, 0.5), 35, false);
        }
        Scene::WerewolfMaul => {
            s.seconds = 1.7;
            s.victim = s.fig(c.victim, true, 4.2, FLOOR, 10);
            s.a = s.pic(WOLF.get(), -4.6, 0.1, 20, 1.35);
            s.b = s.hidden(CLAW.get(), 0.0, 0.0, 24, 1.1);
            s.c = s.hidden(BLOOD.get(), 2.2, -1.35, 6, 1.6);
            s.particles(7, fx::dot(), Color::rgb(0.62, 0.08, 0.1), 30, false);
        }
        Scene::SilverBolt => {
            s.seconds = 1.7;
            s.killer = s.fig(c.killer, false, -4.2, FLOOR, 10);
            s.victim = s.fig(c.victim, true, 4.2, FLOOR, 10);
            s.a = s.pic(SILVER.get(), -4.2, 0.05, 22, 0.75).glow();
            s.a.tint(METAL);
            s.b = s.hidden(BURST.get(), 2.4, 0.05, 24, 0.35).glow();
            s.particles(7, fx::spark(), METAL, 30, true);
        }
        _ => {
            s.seconds = 1.6;
            s.victim = s.fig(c.victim, false, 0.4, FLOOR, 10);
            s.a = s.pic(PELICAN.get(), -5.2, 0.15, 20, 1.5);
            s.a.tint(TEAL);
            s.b = s.hidden(BURST.get(), 0.4, -0.1, 8, 0.5);
            s.particles(6, fx::dot(), TEAL, 30, true);
        }
    }
}
pub fn play(scene: Scene) -> fn(&Stage, f32, f32) {
    match scene { Scene::Tesla => tesla, Scene::SaboteurTask => console, Scene::Poisoner => poison, Scene::Shade => shade, Scene::ManiacBomb => bomb, Scene::WerewolfMaul => maul, Scene::SilverBolt => silver, _ => pelican }
}

fn tesla(s: &Stage, t: f32, exit: f32) {
    let come = out(t, 0.0, 0.18);
    s.killer.at(lerp(-4.2, -2.3, come), FLOOR);
    s.killer.alpha(come * exit);
    let zaps = (0.3..0.72).contains(&t);
    s.hit(t, 0.3, 0.12, 0.12);
    if zaps { s.shake(0.035); }
    if t >= 0.28 { s.sound(1, || BANG.play(1.0)); }
    s.fly(t, (0.16, 0.015), (0.72, 0.0), |i, _| ([-1.75 + s.jitter(0.12), -0.35 + i as f32 * 0.11 + s.jitter(0.1)], 0.5 + 0.45 * pingpong(t * 23.0 + i as f32), 0.85 * exit));
    if zaps {
        let first = flicker(18.0);
        s.a.alpha(if first { 0.95 } else { 0.0 });
        s.b.alpha(if first { 0.0 } else { 0.95 });
        let high = 0.9 + s.jitter(0.12);
        s.a.stretch(0.86, high);
        s.b.stretch(0.86, high);
        s.flash.alpha(0.28 + 0.22 * pingpong(engine::time() * 14.0));
        s.victim.tint(if flicker(22.0) { Color::WHITE } else { s.victim.color }, exit);
        s.victim.at(2.3 + s.jitter(0.07), FLOOR + s.jitter(0.06));
        return;
    }
    s.a.alpha(0.0);
    s.b.alpha(0.0);
    if t < 0.3 {
        s.victim.at(lerp(4.2, 2.3, come), FLOOR);
        s.victim.alpha(come);
        s.flash.alpha(0.0);
    } else {
        s.victim.toward(Color::rgb(0.16, 0.15, 0.17), 0.85, exit);
        s.victim.fall(soft(t, 0.72, 0.95), 2.3, 0.35, 76.0);
        s.flash.alpha(fade(0.5, 2.2, t - 0.72));
    }
}
fn console(s: &Stage, t: f32, exit: f32) {
    let come = out(t, 0.0, 0.2);
    s.victim.alpha(come * exit);
    s.a.alpha(come * exit);
    if t < 0.5 { s.victim.at(lerp(-2.6, -0.9, come), -0.4 + 0.05 * (t * 26.0).sin()); }
    if (0.42..0.62).contains(&t) {
        s.a.tint(Color::WHITE.lerp(Color::rgb(1.0, 0.35, 0.3), pingpong(seg(t, 0.42, 0.62) * 4.0)));
        s.a.at(1.15 + s.jitter(0.03), -0.25);
    }
    let zaps = (0.62..0.78).contains(&t);
    s.hit(t, 0.62, 0.14, 0.12);
    if t >= 0.6 { s.sound(1, || ZAP.play(0.9)); }
    s.b.alpha(if !zaps { 0.0 } else if flicker(20.0) { 0.95 } else { 0.4 });
    if zaps {
        s.flash.alpha(0.45 * (1.0 - seg(t, 0.62, 0.78)));
        s.victim.tint(if flicker(24.0) { Color::WHITE } else { s.victim.color }, exit);
    }
    s.fly(t, (0.63, 0.008), (0.98, 0.0), |i, k| {
        let ((x, y), r) = (s.away(i, 0.5), 0.25 + out(k, 0.0, 1.0) * 1.5);
        ([0.35 + x * r, -0.15 + y * r - 0.6 * k * k], 0.8 - 0.5 * k, (1.0 - k) * exit)
    });
    if t >= 0.78 {
        let k = out(t, 0.78, 1.0);
        s.victim.tint(s.victim.color, exit);
        s.victim.at(-0.9 - 2.6 * k, -0.4 + 0.7 * k - 1.1 * k * k);
        s.victim.turn(-72.0 * k);
    }
}
fn poison(s: &Stage, t: f32, exit: f32) {
    let come = out(t, 0.0, 0.18);
    if t < 0.42 {
        let pour = soft(t, 0.1, 0.34);
        s.a.at(lerp(1.6, 0.55, pour), lerp(2.6, 1.35, pour));
        s.a.turn(118.0 * pour);
        s.a.alpha(come * exit);
    } else {
        let gone = seg(t, 0.42, 0.58);
        s.a.at(0.55 + 2.6 * gone * gone, 1.35 + 1.4 * gone);
        s.a.alpha((1.0 - gone) * exit);
    }
    if t >= 0.3 { s.sound(1, || GURGLE.play(0.8)); }
    let sick = soft(t, 0.32, 0.8);
    s.victim.toward(Color::rgb(0.4, 0.85, 0.42), 0.72 * sick, come.min(exit));
    if t < 0.8 { s.victim.turn((t * 21.0).sin() * 7.0 * sick * (1.0 - seg(t, 0.6, 0.86) * 0.6)); }
    else {
        let f = soft(t, 0.8, 0.97);
        s.victim.turn(84.0 * f);
        s.victim.at(0.3 * f, -0.45 - 0.6 * f);
    }
    s.fly(t, (0.3, 0.05), (0.62, 0.05), |i, k| ([-0.55 + (i % 3) as f32 * 0.5 + s.jitter(0.02), -0.7 + k * 2.1], 0.35 + 0.5 * k, arc(k, 0.0, 1.0) * 0.85 * exit));
    s.hit(t, 0.9, 0.08, 0.04);
}
fn shade(s: &Stage, t: f32, exit: f32) {
    s.dim.alpha((s.dim.seen() + 0.1 * soft(t, 0.0, 0.12)).min(0.92));
    let loom = soft(t, 0.05, 0.35);
    s.killer.scale(1.25 + 0.15 * loom);
    s.killer.body.tint(Color::new(0.05, 0.04, 0.09, 0.92 * loom * exit));
    s.killer.visor.tint(Color::new(0.55, 0.35, 0.95, 0.9 * loom * exit));
    if t >= 0.2 { s.sound(1, || VANISH.play(0.7)); }
    s.hit(t, 0.5, 0.12, 0.06);
    s.a.at(0.6, lerp(-3.6, -1.35, soft(t, 0.2, 0.5)) - 2.4 * soft(t, 0.85, 1.0));
    s.a.stretch(2.2 + 0.06 * (t * 19.0).sin(), 2.2);
    s.a.alpha(exit);
    let sink = soft(t, 0.5, 0.88);
    s.victim.at(0.6, -0.4 - 2.1 * sink);
    s.victim.turn(10.0 * arc(sink, 0.0, 1.0));
    s.victim.alpha((1.0 - sink * sink) * exit);
    s.fly(t, (0.45, 0.06), (0.85, 0.04), |i, k| ([0.6 + (k * 6.0 + i as f32 * 2.1).sin() * (0.4 + 0.12 * i as f32), -1.3 + k * 2.3], 0.5 + 0.7 * k, arc(k, 0.0, 1.0) * 0.5 * exit));
}
/// The burst, the flash and the smoke of a bomb. `at`: when, `turn`: how far the burst turns, `wide`: how big it gets.
#[allow(clippy::too_many_arguments)]
pub fn blast(s: &Stage, t: f32, exit: f32, at: f32, ends: f32, (turn, wide): (f32, f32), (x, y): (f32, f32), (far, flat, rise, grow): (f32, f32, f32, f32)) {
    s.sound(1, boom);
    s.a.alpha(0.0);
    let k = seg(t, at, ends);
    s.b.scale(lerp(0.3, wide, out(t, at, ends)));
    s.b.turn(turn * k);
    s.b.alpha((1.0 - seg(k, 0.75, 1.0)) * exit);
    s.flash.alpha(fade(0.85, 2.4, t - at));
    s.fly(t, (at + 0.02, 0.02), (1.0, 0.0), |i, k| {
        let ((dx, dy), r) = (s.away(i, 0.0), 0.3 + out(k, 0.0, 1.0) * far);
        ([x + dx * r, y + dy * r * flat + rise * k], 0.9 + grow * k, (1.0 - k) * 0.75 * exit)
    });
}
fn bomb(s: &Stage, t: f32, exit: f32) {
    let come = out(t, 0.0, 0.18);
    s.victim.alpha(come * if t < 0.92 { 1.0 } else { exit });
    s.hit(t, 0.58, 0.2, 0.2);
    if t < 0.58 {
        s.victim.at(1.1 + s.jitter(0.03 * seg(t, 0.3, 0.58)), -0.4);
        s.a.at(-1.1, lerp(3.2, -0.75, drop(t, 0.08, 0.34)));
        let panic = seg(t, 0.34, 0.58);
        s.a.scale(1.0 + 0.08 * (panic * 26.0).sin() * panic);
        s.a.tint(Color::WHITE.lerp(Color::rgb(1.0, 0.55, 0.5), pingpong(panic * 6.0) * panic).alpha(come));
        return;
    }
    blast(s, t, exit, 0.58, 0.9, (40.0, 3.4), (-0.6, -0.2), (1.9, 0.75, 0.35, 1.6));
    let k = out(t, 0.6, 1.0);
    s.victim.at(1.1 + 3.6 * k, -0.4 + 1.5 * k - 2.2 * k * k);
    s.victim.turn(-660.0 * k);
}
fn maul(s: &Stage, t: f32, exit: f32) {
    s.dim.alpha((s.dim.seen() + 0.12 * soft(t, 0.0, 0.12)).min(0.94));
    let come = out(t, 0.0, 0.18);
    let bitten = t >= 0.52;
    s.hit(t, 0.52, 0.16, 0.16);
    let lunge = soft(t, 0.14, 0.52);
    s.a.at(lerp(-4.6, 1.05, lunge) - 3.2 * soft(t, 0.66, 1.0), 0.1 + 0.06 * (t * 17.0).sin());
    let size = lerp(0.85, 1.45, lunge);
    s.a.stretch(size, size * if bitten { 0.86 } else { 1.0 });
    s.a.alpha((come * 1.4).min(1.0) * exit);
    if t >= 0.5 { s.sound(1, || MAUL.play(0.8)); }
    let (slash, eased) = (seg(t, 0.5, 0.64), out(t, 0.5, 0.64));
    s.b.at(1.9, -0.1);
    s.b.turn(lerp(-38.0, 22.0, eased));
    s.b.scale(lerp(0.75, 1.5, eased));
    s.b.alpha(if slash > 0.0 { 0.95 * (1.0 - slash) } else { 0.0 });
    if bitten {
        s.flash.alpha(fade(0.62, 3.2, t - 0.52));
        s.victim.toward(Color::rgb(0.45, 0.1, 0.12), 0.55, exit);
        s.victim.fall(soft(t, 0.54, 0.82), 2.2, 0.4, -88.0);
    } else {
        s.victim.at(lerp(4.2, 2.2, come), FLOOR);
        s.victim.alpha(come * exit);
    }
    s.fly(t, (0.52, 0.012), (0.9, 0.0), |i, k| {
        let ((x, y), r) = (s.away(i, 0.9), 0.2 + out(k, 0.0, 1.0) * 1.7);
        ([2.2 + x * r, -0.15 + y * r * 0.7 - 1.3 * k * k], 0.55 - 0.3 * k, (1.0 - k) * 0.9 * exit)
    });
    let bloom = soft(t, 0.62, 0.9);
    s.c.at(2.55, -1.15);
    s.c.scale(1.0 + 0.8 * bloom);
    s.c.alpha(0.9 * bloom * exit);
}
fn silver(s: &Stage, t: f32, exit: f32) {
    let come = out(t, 0.0, 0.18);
    let x = lerp(-4.2, -2.35, come);
    let fired = t >= 0.42;
    s.killer.at(x - if fired { 0.14 * arc(t, 0.42, 0.5) } else { 0.0 }, FLOOR);
    s.killer.alpha(come * exit);
    if fired { s.sound(1, || tor_sound("pursuerBlank")); }
    s.hit(t, 0.6, 0.12, 0.12);
    let fly = out(t, 0.42, 0.62);
    s.a.at(if fired { lerp(x + 0.9, 2.25, fly) } else { x + 0.9 }, 0.05);
    s.a.stretch(0.75 + 0.45 * fly, 0.75 - 0.12 * fly);
    s.a.alpha(if fired { 1.0 - seg(t, 0.58, 0.66) } else { 0.85 * come } * exit);
    let hit = seg(t, 0.6, 0.78);
    s.b.at(2.3, 0.02);
    s.b.scale(lerp(0.3, 1.8, out(t, 0.6, 0.78)));
    s.b.alpha(if hit > 0.0 { (1.0 - hit) * exit } else { 0.0 });
    s.fly(t, (0.6, 0.015), (0.95, 0.0), |i, k| {
        let ((x, y), r) = (s.away(i, 0.3), 0.2 + out(k, 0.0, 1.0) * 1.35);
        ([2.3 + x * r, 0.02 + y * r - 0.8 * k * k], 0.8 - 0.5 * k, (1.0 - k) * exit)
    });
    if t < 0.6 {
        s.victim.alpha(come * exit);
        return s.victim.at(lerp(4.2, 2.6, come), FLOOR);
    }
    s.flash.alpha(fade(0.55, 3.0, t - 0.6));
    let jerk = out(t, 0.6, 0.68);
    s.victim.fall(soft(t, 0.68, 0.94), 2.6 + 0.4 * jerk, 0.25, -84.0);
    s.victim.toward(METAL, if t < 0.7 { 1.0 - jerk } else { 0.0 }, exit);
}
fn pelican(s: &Stage, t: f32, exit: f32) {
    let come = out(t, 0.0, 0.18);
    let (sweep, snap) = (soft(t, 0.1, 0.48), out(t, 0.48, 0.58));
    s.hit(t, 0.48, 0.12, 0.1);
    s.a.at(lerp(-5.2, -0.55, sweep) - 4.4 * soft(t, 0.72, 1.0), 0.15 - 0.25 * snap);
    s.a.stretch(lerp(1.15, 1.6, sweep), lerp(1.6, 0.95, snap));
    s.a.alpha((come * 1.5).min(1.0) * exit);
    if t >= 0.48 { s.sound(1, || SWALLOW.play(0.8)); }
    let gulp = seg(t, 0.5, 0.78);
    s.b.at(0.4, -0.1);
    s.b.scale(lerp(0.4, 2.3, out(t, 0.5, 0.78)));
    s.b.alpha(if gulp > 0.0 { 0.55 * (1.0 - gulp) * exit } else { 0.0 });
    if t >= 0.5 { s.flash.alpha(fade(0.3, 1.6, t - 0.5)); }
    if t < 0.48 {
        s.victim.at(0.4, FLOOR + 0.05 * (t * 12.0).sin() * (1.0 - seg(t, 0.4, 0.5)));
        s.victim.alpha(come * exit);
    } else {
        let eaten = soft(t, 0.48, 0.74);
        s.victim.scale(1.0 - 0.75 * eaten);
        s.victim.at(0.4 - 0.5 * eaten, FLOOR + 0.2 * eaten);
        s.victim.turn(24.0 * eaten);
        s.victim.alpha((1.0 - eaten) * exit);
    }
    s.fly(t, (0.54, 0.05), (0.9, 0.02), |i, k| ([0.05 + (i % 3) as f32 * 0.42 + s.jitter(0.04), -0.6 + k * 1.9], 0.3 + 0.45 * k, arc(k, 0.0, 1.0) * 0.7 * exit));
}
