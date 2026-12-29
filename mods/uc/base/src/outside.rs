//! For our other mods: the answers of `common::collection`, `ROLE.did(..)` when somebody used his role, and two keys of the AppDomain for a Smokescreen
//! that is a DLL of its own: `UnknownsCollection.Ask` (Func<string, bool>, "Type.Method" as in C#) and `UnknownsCollection.TorchRadius` (Func<float>).
//! The packages of the roles hand in what only they know, with `common::for_others!`.
use crate::prelude::*;
use common::collection::{self, Deed, Entry, Team, What};

impl Role {
    /// He has just used his role. On every client.
    pub fn did(&self, what: What, by: impl Into<Option<PlayerControl>>, on: u8, at: Vector2) { collection::tell(Deed { role: self.def.key, what, by: by.into().unwrap_or(PlayerControl::NULL), on, at }) }
}
fn entry(r: &Role) -> Entry {
    Entry { key: r.def.key, name: r.name(), team: match r.def.side { Side::Impostor => Team::Impostor, Side::Crew => Team::Crew, Side::Neutral => Team::Neutral, Side::Modifier => Team::Modifier } }
}
fn roles_of(player: u8) -> Vec<Entry> {
    let mut l: Vec<_> = role::all().into_iter().filter(|r| r.held_by(player)).collect();
    l.sort_by_key(|r| r.def.side == Side::Modifier);
    let mut l: Vec<_> = l.into_iter().map(entry).collect();
    // those of a mod that builds on this one
    for g in collection::guests() {
        if !g.holder().is_some_and(|p| p.PlayerId() == player) { continue; }
        l.insert(if g.team() == Team::Modifier { l.len() } else { 0 }, guest(g));
    }
    l
}
fn guest(g: &dyn collection::Guest) -> Entry { Entry { key: g.key(), name: g.info().name().to_string(), team: g.team() } }
/// "CursedPirate" is "cursed_pirate"
fn same_name(kind: &str, key: &str) -> bool { key.bytes().filter(|b| *b != b'_').eq(kind.bytes().map(|b| b.to_ascii_lowercase())) }
/// Everything else asked of a type is "am I this one?". A role we do not know: yes, then Smokescreen rather hides too much.
fn ask(kind: &str, what: &str) -> bool {
    if what == "WolfDarkActive" { return ports::wolf_dark(); }
    // switched off in the config
    if !role::any(|_| true) { return false; }
    role::find(|r| same_name(kind, r.def.key)).is_none_or(|r| now::me().is_some_and(|m| r.held_by(m.PlayerId())))
}
common::for_others! {
    here = || true;
    holder = |key| match role::by_key(key) { Some(r) => r.holder(), None => collection::guests().into_iter().find(|g| g.key() == key).and_then(|g| g.holder()) };
    roles_of = roles_of;
    claimed = picks::claimed;
    by_module = |m| role::by_module(m).map(entry).or_else(|| collection::guests().into_iter().find(|g| g.module() == m).map(guest));
    beast = || if ports::wolf_form() { role::by_key("werewolf").and_then(Role::living) } else { None };
    guessed = guess::picked;
    everyone = everyone_has_mod;
    draft_runs = facade::draft_runs;
    call = facade::call;
    about = |question, p| if question == 3 { p.alive() && facade::has_modifier(p) } else { facade::about(question, p) };
    picture = facade::picture;
    subtract = tasks::subtract;
    ask = ask;
}
on_load! {
    // everybody who has a role, "1,4": also of the Judge, who can be several
    il2::ask::answer("UnknownsCollection.Holders", |key| role::by_key(key).map_or(String::new(), |r| now::players().into_iter().map(|p| p.PlayerId()).filter(|i| r.held_by(*i)).map(|i| i.to_string()).collect::<Vec<_>>().join(",")));
    host::set_data("UnknownsCollection.Ask", &net_fn!("System.Func{string,bool}", |question: Str| -> bool { let q = question.to_string(); let (kind, what) = q.split_once('.').unwrap_or((&q, "")); ask(kind, what) }));
    host::set_data("UnknownsCollection.TorchRadius", &net_fn!("System.Func{float}", | | -> f32 { ShipStatus::Instance().live().map_or(0.0, collection::torch) }));
}

il2::on_test! {
    // others <player>: what the other mods hear about him
    "others" => |a| {
        let id = a.first().and_then(|i| i.parse().ok()).unwrap_or(0);
        let l = collection::roles_of(id).iter().map(|e| format!("{} {} {:?}", e.key, e.name, e.team)).collect::<Vec<_>>().join(", ");
        format!("[{l}] beast {:?} avenge {} torch {:.2}", collection::beast().map(|p| p.PlayerId()), collection::may_avenge(id), ShipStatus::Instance().live().map_or(0.0, collection::torch))
    };
    // askout <Type.Method> ..: the questions of Smokescreen, here and through the AppDomain
    "askout" => |a| a.iter().map(|q| {
        let f = host::data("UnknownsCollection.Ask");
        let outside = f.is("System.Func{string,bool}").then(|| thunk!("call|System.Func{string,bool}|Invoke" => bool, &f => &Managed, Str::new(q) => Str));
        let (kind, what) = q.split_once('.').unwrap_or((q, ""));
        format!("{q} {} {outside:?}", collection::ask(kind, what))
    }).collect::<Vec<_>>().join("; ");
    // maykill <who> <whom>
    "maykill" => |a| { let p = |i: usize| a.get(i).and_then(|i| i.parse().ok()).and_then(now::player); let (Some(a), Some(b)) = (p(0), p(1)) else { return "no player".into() }; format!("{:?}", collection::may_kill(a, b)) };
}

#[cfg(test)]
mod tests {
    use super::same_name;
    #[test]
    fn types_and_keys() {
        assert!(same_name("CursedPirate", "cursed_pirate") && same_name("Werewolf", "werewolf") && same_name("SixthSense", "sixth_sense"));
        assert!(!same_name("CursedPirate", "pirate") && !same_name("Were", "werewolf"));
    }
}
