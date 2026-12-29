//! The scenes of the roles of The Other Roles.
use super::ours::blast;
use super::stage::*;
use super::Cast;
use uc_base::prelude::*;
use uc_base::{asset, fx::{self, lerp}, ports::Scene};

static WHOOSH: Cue = Cue::new("scout_whoosh", asset!("scout_whoosh.ogg"));
static STING: Cue = Cue::new("witness_sting", asset!("witness_sting.ogg"));
static COINS: Cue = Cue::new("collector_pickup", asset!("collector_pickup.ogg"));

const LEFT: f32 = -4.2;
pub fn build(s: &mut Stage, c: &Cast) {
    // Some die without knowing by whom: then there is no killer and nothing that belongs to him
    let killer = |s: &Stage| if c.unknown { Fig::none() } else { s.fig(c.killer, false, LEFT, FLOOR, 10) };
    let victim = |s: &Stage, x: f32| s.fig(c.victim, true, x, FLOOR, 10);
    match c.scene {
        Scene::SheriffShot | Scene::SheriffMisfire => {
            let shot = c.scene == Scene::SheriffShot;
            s.killer = killer(s);
            s.a = s.pic(REVOLVER.get(), LEFT, -0.1, 14, 0.62);
            s.c = s.hidden(STAR.get(), LEFT, 0.75, 15, 0.42);
            if shot {
                s.seconds = 1.65;
                s.victim = victim(s, 4.2);
                s.b = s.hidden(MUZZLE.get(), 0.0, 0.0, 22, 0.9).glow();
                s.particles(6, fx::smoke(), Color::rgb(0.75, 0.75, 0.78), 20, false);
            } else {
                s.seconds = 1.8;
                s.b = s.hidden(BURST.get(), 0.0, 0.0, 22, 0.42);
                s.particles(7, fx::smoke(), Color::rgb(0.35, 0.35, 0.38), 20, false);
            }
        }
        Scene::VampireKill | Scene::VampireBiteDeath => {
            s.seconds = 1.65;
            s.killer = killer(s);
            if c.scene == Scene::VampireKill { s.b = s.hidden(tor_picture("Garlic", 180.0), 1.7, -0.95, 12, 1.15); }
            s.victim = victim(s, 0.45);
            s.a = s.hidden(FANGS.get(), 0.45, 3.0, 20, 1.05);
            s.particles(6, fx::smoke(), Color::rgb(0.45, 0.1, 0.16), 18, false);
        }
        Scene::WarlockKill | Scene::WarlockCurse => {
            s.seconds = 1.65;
            s.killer = killer(s);
            s.victim = victim(s, 0.55);
            s.a = s.hidden(SIGIL.get(), 0.55, -0.95, 8, 1.15).glow();
            s.particles(8, fx::spark(), Color::rgb(0.75, 0.5, 1.0), 24, true);
        }
        Scene::WitchKill | Scene::WitchSpellDeath => {
            s.seconds = 1.7;
            s.victim = victim(s, 2.3);
            s.killer = killer(s);
            if !c.unknown { s.b = s.pic(HAT.get(), LEFT, 0.95, 14, 0.68); }
            s.particles(9, fx::dot(), Color::rgb(0.5, 0.95, 0.45), 24, true);
        }
        Scene::NinjaDash => {
            s.seconds = 1.6;
            s.killer = killer(s);
            s.victim = victim(s, 1.6);
            s.a = s.hidden(KATANA.get(), -6.0, 0.1, 26, 1.15);
            s.b = s.hidden(tor_picture("NinjaTraceW", 120.0), -2.5, FLOOR, 9, 1.0);
            s.particles(6, fx::spark(), Color::rgb(0.9, 0.95, 1.0), 28, true);
        }
        Scene::BomberBomb => {
            s.seconds = 1.6;
            s.victim = victim(s, 0.9);
            s.a = s.hidden(tor_picture("Bomb", 110.0).live().unwrap_or_else(|| BOMB.get()), -4.0, -0.62, 14, 1.0);
            s.b = s.hidden(BURST.get(), -1.3, FLOOR, 40, 0.3);
            s.particles(8, fx::smoke(), Color::rgb(0.45, 0.45, 0.5), 35, false);
        }
        Scene::GuesserShot => {
            s.seconds = 1.5;
            s.victim = s.fig(c.victim, false, 0.0, FLOOR, 10);
            s.a = s.hidden(tor_picture("TargetIcon", 40.0).live().unwrap_or_else(|| RETICLE.get()), 0.0, 0.25, 20, 1.0);
            s.particles(5, fx::spark(), Color::rgb(1.0, 0.4, 0.35), 26, true);
        }
        Scene::ThiefSteal => {
            s.seconds = 1.75;
            s.killer = killer(s);
            s.victim = victim(s, 1.9);
            s.a = s.hidden(CARD.get(), 1.9, 0.1, 24, 0.5);
            s.b = s.pic(MASK.get(), LEFT, 0.55, 14, 0.42);
            s.particles(6, fx::spark(), Color::rgb(1.0, 0.85, 0.4), 26, true);
        }
        Scene::ThiefFail => {
            s.seconds = 1.7;
            s.killer = s.fig(c.killer, false, -0.4, FLOOR, 10);
            s.a = s.hidden(CARD.get(), 1.15, 0.15, 24, 0.5);
            s.b = s.pic(MASK.get(), -0.4, 0.55, 14, 0.42);
            s.particles(5, fx::smoke(), Color::rgb(0.55, 0.55, 0.6), 20, false);
        }
        Scene::JackalClaw => {
            s.seconds = 1.5;
            s.killer = killer(s);
            s.victim = victim(s, 1.4);
            s.a = s.hidden(CLAW.get(), 1.4, 0.15, 24, 0.95);
            s.b = s.hidden(CLAW.get(), 1.5, 0.05, 24, 0.8).flip();
            for p in [&s.a, &s.b] { p.tint(Color::new(0.45, 0.95, 0.85, 0.0)); }
            s.particles(6, fx::spark(), Color::rgb(0.5, 1.0, 0.9), 28, true);
        }
        _ => {
            s.seconds = 1.8;
            s.killer = killer(s);
            s.victim = victim(s, 1.7);
            s.a = s.pic(WANTED.get(), -2.0, 4.0, 12, 0.85);
            s.third = s.fig(c.victim, false, -2.0, 3.4, 13);
            s.third.scale(0.52);
            s.particles(7, COIN.get(), Color::WHITE, 30, false);
        }
    }
}
pub fn play(scene: Scene) -> fn(&Stage, f32, f32) {
    match scene {
        Scene::SheriffShot => sheriff, Scene::SheriffMisfire => misfire, Scene::VampireKill | Scene::VampireBiteDeath => vampire, Scene::WarlockKill | Scene::WarlockCurse => warlock,
        Scene::WitchKill | Scene::WitchSpellDeath => witch, Scene::NinjaDash => ninja, Scene::BomberBomb => bomber, Scene::GuesserShot => guesser, Scene::ThiefSteal => steal,
        Scene::ThiefFail => caught, Scene::JackalClaw => jackal, _ => bounty,
    }
}

/// The Sheriff takes aim: his weapon and his star move with him.
fn aims(s: &Stage, t: f32, x: f32, a: f32, b: f32, seen: f32) {
    let aim = soft(t, a, b);
    s.a.at(x + 1.05, -0.28 + 0.28 * aim);
    s.a.turn(-24.0 * (1.0 - aim));
    s.a.alpha(seen);
}
fn sheriff(s: &Stage, t: f32, exit: f32) {
    let come = out(t, 0.0, 0.18);
    let x = lerp(LEFT, -2.3, come);
    s.killer.at(x - 0.12 * arc(t, 0.46, 0.52), FLOOR);
    s.killer.alpha(come * exit);
    s.c.at(x + 0.05, 0.78 + 0.03 * (t * 9.0).sin());
    s.c.tint(Color::WHITE.lerp(Color::rgb(1.0, 1.0, 0.75), arc(t, 0.2, 0.34)).alpha(come * exit));
    aims(s, t, x, 0.16, 0.36, come * exit);
    s.hit(t, 0.46, 0.12, 0.14);
    s.fly(t, (0.5, 0.05), (0.95, 0.0), |_, k| ([x + 2.05 + 0.25 * k + s.jitter(0.03), 0.05 + 0.8 * k], 0.5 + 0.9 * k, (1.0 - k) * 0.5 * exit));
    if t < 0.46 {
        s.victim.alpha(come * exit);
        return s.victim.at(lerp(4.2, 2.4, come), FLOOR);
    }
    s.sound(1, || tor_sound("pursuerBlank"));
    s.b.at(x + 2.05, 0.02);
    s.b.scale(0.55 + 0.75 * out(t, 0.46, 0.56));
    s.b.alpha(1.0 - seg(t, 0.46, 0.62));
    s.flash.alpha(fade(0.55, 2.6, t - 0.46));
    let jerk = out(t, 0.46, 0.54);
    s.victim.fall(soft(t, 0.56, 0.85), 2.4 + 0.35 * jerk, 0.25, -80.0);
    s.victim.toward(Color::WHITE, 1.0 - jerk, exit);
}
fn misfire(s: &Stage, t: f32, exit: f32) {
    let come = out(t, 0.0, 0.18);
    let x = lerp(LEFT, -0.7, come);
    s.hit(t, 0.5, 0.14, 0.14);
    s.c.alpha(come * exit);
    s.fly(t, (0.54, 0.04), (0.98, 0.0), |_, k| ([x + 1.05 + s.jitter(0.06) + 0.2 * k, 0.05 + k], 0.6 + 1.1 * k, (1.0 - k) * 0.6 * exit));
    if t < 0.5 {
        s.killer.at(x, FLOOR);
        s.killer.alpha(come * exit);
        s.c.at(x + 0.05, 0.78);
        return aims(s, t, x, 0.2, 0.4, come * exit);
    }
    s.sound(1, || tor_sound("pursuerBlank"));
    s.b.at(x + 1.05, 0.0);
    s.b.scale(0.3 + 0.5 * out(t, 0.5, 0.62));
    s.b.alpha(1.0 - seg(t, 0.5, 0.68));
    s.flash.alpha(fade(0.5, 2.4, t - 0.5));
    let tumble = into(t, 0.52, 0.85);
    s.a.at(x + 1.05 + 1.6 * tumble, -2.6 * tumble * tumble);
    s.a.turn(520.0 * tumble);
    s.a.alpha((1.0 - seg(t, 0.78, 0.92)) * exit);
    let (sway, fall) = (seg(t, 0.52, 0.72), soft(t, 0.72, 0.95));
    s.killer.tint(if t < 0.6 && flicker(22.0) { Color::WHITE } else { s.killer.color }, exit);
    s.killer.at(x + 0.08 * (sway * 18.0).sin() * (1.0 - fall) - 0.4 * fall, FLOOR - 0.5 * fall);
    s.killer.turn(6.0 * (sway * 14.0).sin() * (1.0 - fall) + 85.0 * fall);
    let lost = into(t, 0.6, 0.9);
    s.c.at(x + 0.05 + 0.5 * lost, 0.78 - 2.7 * lost);
    s.c.turn(260.0 * lost);
}
fn vampire(s: &Stage, t: f32, exit: f32) {
    let come = out(t, 0.0, 0.18);
    let lunge = out(t, 0.05, 0.3);
    s.killer.at(lerp(LEFT, -0.75, lunge), FLOOR);
    s.killer.alpha((come + lunge).min(1.0) * exit);
    s.b.alpha(come * 0.95 * exit);
    s.b.turn(if (0.5..0.75).contains(&t) { 14.0 * (seg(t, 0.5, 0.75) * 16.0).sin() } else { 0.0 });
    s.hit(t, 0.46, 0.1, 0.08);
    if t >= 0.44 { s.sound(1, || tor_sound("vampireBite")); }
    let (down, bite) = (soft(t, 0.3, 0.46), out(t, 0.46, 0.54));
    s.a.at(0.45, lerp(3.0, 0.55, down) - 0.35 * bite);
    s.a.scale(1.05 - 0.12 * bite);
    s.a.alpha(if down > 0.0 { (1.0 - seg(t, 0.62, 0.74)) * exit } else { 0.0 });
    if t > 0.46 { s.flash.alpha(fade(0.3, 1.8, t - 0.46)); }
    s.victim.toward(Color::rgb(0.72, 0.75, 0.82), 0.8 * soft(t, 0.5, 0.8), exit);
    s.victim.fall(soft(t, 0.74, 0.95), 0.45, 0.3, 80.0);
    s.fly(t, (0.5, 0.05), (0.9, 0.0), |i, k| ([0.45 + (k * 9.0 + i as f32 * 2.3).sin() * 0.5, 0.3 + 1.6 * k], 0.45 + 0.4 * k, arc(k, 0.0, 1.0) * 0.55 * exit));
}
fn warlock(s: &Stage, t: f32, exit: f32) {
    let come = out(t, 0.0, 0.18);
    s.killer.at(lerp(LEFT, -2.4, come), FLOOR);
    s.killer.alpha(come * exit);
    if t >= 0.24 { s.sound(1, || tor_sound("warlockCurse")); }
    s.a.turn(360.0 * t);
    s.a.alpha(soft(t, 0.24, 0.42) * (0.75 + 0.25 * (t * 21.0).sin()) * exit);
    s.a.scale(1.15 + 0.06 * (t * 13.0).sin());
    s.fly(t, (0.4, 0.04), (0.85, 0.02), |i, k| ([0.55 + s.away(i, k * 5.0).0 * 0.85 * (1.0 - 0.4 * k), -0.9 + 2.1 * k], 0.7 - 0.3 * k, arc(k, 0.0, 1.0) * 0.85 * exit));
    s.hit(t, 0.45, 0.14, 0.06);
    let (grip, sink) = (soft(t, 0.45, 0.7), soft(t, 0.68, 0.95));
    s.victim.toward(Color::rgb(0.36, 0.2, 0.55), 0.75 * grip, (1.0 - sink * sink) * exit);
    s.victim.at(0.55 + 0.05 * (t * 40.0).sin() * grip * (1.0 - sink), FLOOR - 1.5 * sink);
    s.victim.turn(8.0 * (t * 30.0).sin() * grip * (1.0 - sink));
}
fn witch(s: &Stage, t: f32, exit: f32) {
    let come = out(t, 0.0, 0.18);
    let x = lerp(LEFT, -2.3, come);
    s.killer.at(x, FLOOR);
    s.killer.alpha(come * exit);
    s.b.at(x - 0.05, 0.92);
    s.b.turn(-18.0 * arc(soft(t, 0.3, 0.42), 0.0, 1.0));
    s.b.alpha(come * exit);
    if t >= 0.3 { s.sound(1, || tor_sound("witchSpell")); }
    s.hit(t, 0.6, 0.1, 0.08);
    s.fly(t, (0.32, 0.035), (0.62, 0.035), |_, k| { let up = arc(k, 0.0, 1.0); ([lerp(x + 0.6, 2.3, k), -0.1 + 1.1 * up + s.jitter(0.04)], 0.6 + 0.25 * up, 0.9 * exit) });
    if t > 0.6 { s.flash.alpha(fade(0.3, 1.6, t - 0.6)); }
    s.victim.toward(Color::rgb(0.4, 0.9, 0.4), 0.7 * soft(t, 0.6, 0.82), exit);
    let fall = soft(t, 0.76, 0.95);
    s.victim.fall(fall, lerp(4.2, 2.3, come), 0.3, 82.0);
    if (0.6..0.72).contains(&t) { s.victim.at(2.3, FLOOR + 0.22 * arc(t, 0.6, 0.72)); }
}
fn ninja(s: &Stage, t: f32, exit: f32) {
    s.dim.alpha((s.dim.seen() + 0.08 * soft(t, 0.0, 0.12)).min(0.9));
    let come = out(t, 0.0, 0.16);
    s.victim.alpha(come * exit);
    s.b.alpha(0.0);
    if t < 0.3 {
        s.killer.at(lerp(LEFT, -2.5, come), FLOOR);
        s.killer.alpha(come);
    } else if t < 0.52 {
        s.killer.alpha(0.0);
        s.b.alpha(0.55 * (1.0 - seg(t, 0.3, 0.52)) * exit);
    } else {
        s.killer.at(3.3, FLOOR);
        s.killer.alpha((seg(t, 0.52, 0.58) * 2.0).min(1.0) * exit);
    }
    if t >= 0.3 { s.sound(1, || WHOOSH.play(0.7)); }
    if t >= 0.5 { s.sound(2, || WHOOSH.play(0.5)); }
    s.hit(t, 0.32, 0.18, 0.05);
    s.hit(t, 0.72, 0.1, 0.08);
    if (0.32..0.5).contains(&t) {
        let up = arc(t, 0.32, 0.5);
        s.a.at(lerp(-5.5, 5.5, out(t, 0.32, 0.5)), 0.05);
        s.a.stretch(1.15 + 0.7 * up, 1.15);
        s.a.alpha(0.95);
        s.flash.alpha(0.18 * up);
    } else { s.a.alpha(0.0); }
    s.fly(t, (0.34, 0.02), (0.6, 0.0), |i, k| { let up = arc(k, 0.0, 1.0); ([-3.5 + i as f32 * 1.35, 0.05 + s.jitter(0.05)], 0.5 + 0.4 * up, up * 0.8 * exit) });
    s.victim.fall(soft(t, 0.72, 0.92), 1.6, -0.3, -84.0);
}
fn bomber(s: &Stage, t: f32, exit: f32) {
    s.hit(t, 0.6, 0.2, 0.2);
    s.victim.alpha(out(t, 0.0, 0.16) * if t < 0.92 { 1.0 } else { exit });
    if t >= 0.6 {
        blast(s, t, exit, 0.6, 0.9, (-35.0, 3.2), (-0.55, -0.4), (1.8, 0.7, 0.4, 1.5));
        let k = out(t, 0.62, 1.0);
        s.victim.at(0.9 + 0.9 * k, FLOOR + 4.4 * k - 1.4 * k * k);
        return s.victim.turn(560.0 * k);
    }
    s.victim.at(0.9 + s.jitter(0.02 * seg(t, 0.4, 0.6)), FLOOR);
    let roll = out(t, 0.04, 0.34);
    let x = lerp(-4.0, -0.55, roll);
    s.a.at(x, -0.62);
    s.a.turn(-540.0 * roll);
    s.a.alpha((seg(t, 0.04, 0.12) * 2.0).min(1.0));
    // the fuse
    let panic = seg(t, 0.34, 0.6);
    for (i, p) in s.bits.iter().take(3).enumerate() {
        p.at(x + 0.28 + s.jitter(0.05), -0.1 + s.jitter(0.05));
        p.scale(0.35 + 0.3 * pingpong(t * (14.0 + 22.0 * panic) + i as f32));
        p.alpha(if panic > 0.0 { 0.9 } else { 0.45 });
    }
}
fn guesser(s: &Stage, t: f32, exit: f32) {
    let come = out(t, 0.0, 0.14);
    s.victim.alpha(come * exit);
    if t >= 0.1 { s.sound(1, || STING.play(0.8)); }
    let locked = soft(t, 0.08, 0.42);
    s.a.scale(lerp(3.4, 1.05, locked));
    s.a.turn(90.0 * (1.0 - locked));
    let blinks = (0.46..0.62).contains(&t) && !flicker(12.0);
    let (white, seen) = if blinks { (0.25, 0.35) } else { (1.0, 1.0) };
    s.a.tint(Color::new(1.0, white, white, come * seen * (1.0 - seg(t, 0.66, 0.78))));
    s.hit(t, 0.64, 0.12, 0.12);
    if t >= 0.64 {
        s.flash.alpha(fade(0.45, 2.2, t - 0.64));
        s.victim.fall(soft(t, 0.68, 0.92), 0.0, 0.3, 82.0);
    }
    s.fly(t, (0.64, 0.02), (0.92, 0.0), |i, k| {
        let ((x, y), r) = (s.away(i, 0.8), 0.3 + out(k, 0.0, 1.0) * 1.3);
        ([x * r, 0.25 + y * r], 0.7 - 0.4 * k, (1.0 - k) * 0.85 * exit)
    });
}
fn steal(s: &Stage, t: f32, exit: f32) {
    let come = out(t, 0.0, 0.16);
    let dash = out(t, 0.08, 0.3);
    let x = lerp(LEFT, 0.35, dash);
    let seen = (come + dash).min(1.0) * exit;
    s.killer.at(x, FLOOR);
    s.killer.alpha(seen);
    s.b.at(x + 0.4, 0.52);
    s.b.alpha(seen);
    if t >= 0.36 { s.sound(1, || tor_sound("shifterShift")); }
    s.hit(t, 0.72, 0.08, 0.05);
    // the card rises out of him, flies over and is gone in the thief
    let (rise, carry, taken) = (soft(t, 0.36, 0.52), soft(t, 0.52, 0.72), seg(t, 0.72, 0.8));
    let (cx, cy) = (lerp(1.9, x + 0.3, carry), lerp(0.1, 1.35, rise) + arc(carry, 0.0, 1.0) * 0.7);
    s.a.at(cx, cy - 1.2 * taken);
    s.a.scale(0.5 * (1.0 - 0.7 * taken));
    s.a.turn(-14.0 * carry);
    s.a.alpha(if rise > 0.0 { (1.0 - taken) * exit } else { 0.0 });
    if taken > 0.0 { s.flash.alpha(fade(0.25, 1.6, t - 0.72)); }
    s.fly(t, (0.4, 0.05), (0.78, 0.0), |_, k| ([cx + s.jitter(0.18), cy - 0.2 - 0.3 * k], 0.5 - 0.25 * k, arc(k, 0.0, 1.0) * 0.8 * exit));
    s.victim.toward(Color::rgb(0.5, 0.5, 0.55), 0.8 * soft(t, 0.5, 0.78), exit);
    s.victim.fall(soft(t, 0.78, 0.96), 1.9, 0.3, 80.0);
}
fn caught(s: &Stage, t: f32, exit: f32) {
    s.killer.alpha(out(t, 0.0, 0.16) * exit);
    let reach = soft(t, 0.18, 0.34);
    let x = -0.4 + 0.35 * reach;
    s.hit(t, 0.46, 0.12, 0.1);
    s.fly(t, (0.5, 0.05), (0.9, 0.0), |_, k| ([1.15 + s.jitter(0.05), 0.15 + 0.7 * k], 0.4 + 0.6 * k, (1.0 - k) * 0.45 * exit));
    if t < 0.46 {
        s.killer.at(x, FLOOR);
        s.killer.turn(-10.0 * reach);
        s.b.at(x + 0.4, 0.52);
        let there = soft(t, 0.3, 0.42);
        s.a.at(1.15, 0.15 + 0.05 * (t * 11.0).sin());
        s.a.scale(0.5 * there);
        return s.a.alpha(there * exit);
    }
    s.sound(1, || tor_sound("fail"));
    let other = if flicker(16.0) { 0.3 } else { 1.0 };
    s.a.tint(Color::new(1.0, other, other, (1.0 - seg(t, 0.58, 0.68)) * exit));
    s.a.at(1.15 + s.jitter(0.04 * (1.0 - seg(t, 0.46, 0.6))), 0.15);
    let (stagger, fall, lost) = (soft(t, 0.52, 0.68), soft(t, 0.68, 0.94), into(t, 0.56, 0.86));
    s.killer.at(x - 0.6 * stagger - 0.5 * fall, FLOOR - 0.5 * fall);
    s.killer.turn(10.0 * stagger + 75.0 * fall);
    s.b.at(x + 0.4 - 0.25 * lost, 0.52 - 2.4 * lost);
    s.b.turn(200.0 * lost);
}
fn jackal(s: &Stage, t: f32, exit: f32) {
    let come = out(t, 0.0, 0.14);
    let pounce = out(t, 0.12, 0.3);
    let up = arc(pounce, 0.0, 1.0);
    s.killer.at(lerp(LEFT, -0.3, pounce), FLOOR + 0.5 * up);
    s.killer.turn(-14.0 * up);
    s.killer.alpha((come + pounce).min(1.0) * exit);
    if t >= 0.3 { s.sound(1, || WHOOSH.play(0.9)); }
    let mut shove = 0.0;
    let mut hot = false;
    for (claw, at, size, push) in [(&s.a, 0.3, 0.85, 0.18), (&s.b, 0.44, 0.7, 0.22)] {
        s.hit(t, at, 0.1, 0.1);
        let (rip, eased) = (arc(t, at, at + 0.12), out(t, at, at + 0.12));
        claw.alpha(rip * 0.95);
        claw.scale(size + 0.25 * eased);
        shove += push * eased;
        if (at..at + 0.12).contains(&t) { hot = true; s.flash.alpha(0.2 * rip); }
    }
    if t < 0.6 {
        s.victim.at(1.4 + shove, FLOOR);
        s.victim.tint(if hot && flicker(24.0) { Color::WHITE } else { s.victim.color }, exit);
    } else {
        s.victim.tint(s.victim.color, exit);
        s.victim.fall(soft(t, 0.6, 0.85), 1.8, -0.25, -80.0);
    }
    s.fly(t, (0.32, 0.04), (0.7, 0.0), |i, k| {
        let ((x, y), r) = (s.away(i, -0.6), 0.2 + out(k, 0.0, 1.0) * 1.1);
        ([1.45 + x * r, 0.1 + y * r], 0.6 - 0.3 * k, (1.0 - k) * 0.8 * exit)
    });
}
fn bounty(s: &Stage, t: f32, exit: f32) {
    let come = out(t, 0.0, 0.16);
    s.victim.alpha(come * exit);
    s.killer.at(lerp(LEFT, -0.6, out(t, 0.14, 0.36)), FLOOR);
    s.killer.alpha(come * exit);
    let y = lerp(4.0, 0.55, drop(t, 0.02, 0.3));
    s.a.at(-2.35, y);
    s.a.alpha(exit);
    s.third.at(-2.35, y - 0.85);
    s.third.alpha(0.95 * exit);
    s.hit(t, 0.52, 0.12, 0.1);
    if t < 0.52 { s.victim.at(lerp(4.2, 1.7, come), FLOOR); }
    else {
        s.flash.alpha(fade(0.4, 2.0, t - 0.52));
        s.victim.fall(soft(t, 0.56, 0.8), 1.7, 0.3, -80.0);
        let hangs = -7.0 * soft(t, 0.56, 0.7);
        s.a.turn(hangs);
        s.third.turn(hangs);
    }
    if t >= 0.72 { s.sound(1, || COINS.play(0.7)); }
    s.fly(t, (0.72, 0.03), (1.0, 0.0), |i, k| {
        s.bits[i].turn(240.0 * k * if i % 2 == 0 { 1.0 } else { -1.0 });
        ([-0.6 + (i as f32 - s.bits.len() as f32 / 2.0) * 0.32 + s.jitter(0.02), 1.6 - 2.6 * k * k], 0.5, ((1.0 - k) * 3.0).min(1.0) * exit)
    });
}
