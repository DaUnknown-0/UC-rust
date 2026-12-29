//! What can be read in the role guide: our roles, those of The Other Roles, and texts that the font can show.
use tor::{CustomOption, CustomOptionHolder as O, RoleInfo};
use uc_base::prelude::*;
use uc_base::role::Side;

/// In the order of the list.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Team { Impostor, Neutral, Ghost, Crew, Modifier, InText }
impl Team {
    pub fn left(self) -> bool { self < Team::Crew }
    fn word(self) -> &'static str { match self { Team::Impostor => "impostor", Team::Neutral => "neutral", Team::Ghost => "ghost", Team::Crew => "crew", Team::Modifier => "modifier", Team::InText => "text" } }
    pub fn header(self) -> String { format!("uc.helpui.header_{}", self.word()) }
    pub fn line(self) -> String { format!("uc.helpui.team_{}", self.word()) }
    pub fn color(self) -> Color {
        match self {
            Team::Impostor => Color::from(Palette::ImpostorRed()), Team::Crew => Color::rgb(0.55, 0.85, 1.0), Team::Neutral => Color::rgb(0.78, 0.78, 0.82), Team::Ghost => Color::rgb(0.72, 0.55, 1.0),
            Team::InText => ui::MUTED, Team::Modifier => Color::rgb(1.0, 0.78, 0.35),
        }
    }
}
/// `ours`: everybody needs the mod for it.
#[derive(Clone)]
pub struct Entry { pub name: String, pub team: Team, pub color: Color, pub key: String, pub ours: bool, on: bool }

struct Tor { key: &'static str, name: &'static str, team: Team, color: fn() -> RoleInfo, rate: fn() -> CustomOption }
macro_rules! tor { ($($t:ident: $($i:ident $n:literal $r:expr),*;)*) => { &[$($(Tor { key: stringify!($i), name: $n, team: Team::$t, color: RoleInfo::$i, rate: || $r }),*),*] } }
static TOR: &[Tor] = tor! {
    Impostor: godfather "Godfather" O::mafiaSpawnRate(), mafioso "Mafioso" O::mafiaSpawnRate(), janitor "Janitor" O::mafiaSpawnRate(), morphling "Morphling" O::morphlingSpawnRate(),
        camouflager "Camouflager" O::camouflagerSpawnRate(), vampire "Vampire" O::vampireSpawnRate(), eraser "Eraser" O::eraserSpawnRate(), trickster "Trickster" O::tricksterSpawnRate(),
        cleaner "Cleaner" O::cleanerSpawnRate(), warlock "Warlock" O::warlockSpawnRate(), bountyHunter "Bounty Hunter" O::bountyHunterSpawnRate(), witch "Witch" O::witchSpawnRate(), ninja "Ninja" O::ninjaSpawnRate(),
        bomber "Bomber" O::bomberSpawnRate(), yoyo "Yo-Yo" O::yoyoSpawnRate(), badGuesser "Evil Guesser" O::guesserSpawnRate();
    Neutral: jester "Jester" O::jesterSpawnRate(), arsonist "Arsonist" O::arsonistSpawnRate(), jackal "Jackal" O::jackalSpawnRate(), sidekick "Sidekick" only_if(O::jackalCanCreateSidekick(), O::jackalSpawnRate()),
        vulture "Vulture" O::vultureSpawnRate(), lawyer "Lawyer" O::lawyerSpawnRate(), prosecutor "Prosecutor" only_if(O::lawyerIsProsecutorChance(), O::lawyerSpawnRate()), pursuer "Pursuer" O::lawyerSpawnRate(), thief "Thief" O::thiefSpawnRate();
    Crew: goodGuesser "Nice Guesser" O::guesserSpawnRate(), mayor "Mayor" O::mayorSpawnRate(), portalmaker "Portalmaker" O::portalmakerSpawnRate(), engineer "Engineer" O::engineerSpawnRate(), sheriff "Sheriff" O::sheriffSpawnRate(),
        deputy "Deputy" O::deputySpawnRate(), lighter "Lighter" O::lighterSpawnRate(), detective "Detective" O::detectiveSpawnRate(), timeMaster "Time Master" O::timeMasterSpawnRate(), medic "Medic" O::medicSpawnRate(),
        swapper "Swapper" O::swapperSpawnRate(), seer "Seer" O::seerSpawnRate(), hacker "Hacker" O::hackerSpawnRate(), tracker "Tracker" O::trackerSpawnRate(), snitch "Snitch" O::snitchSpawnRate(), spy "Spy" O::spySpawnRate(),
        securityGuard "Security Guard" O::securityGuardSpawnRate(), medium "Medium" O::mediumSpawnRate(), trapper "Trapper" O::trapperSpawnRate();
    Modifier: bait "Bait" O::modifierBait(), lover "Lover" O::modifierLover(), bloody "Bloody" O::modifierBloody(), antiTeleport "Anti tp" O::modifierAntiTeleport(), tiebreaker "Tiebreaker" O::modifierTieBreaker(),
        sunglasses "Sunglasses" O::modifierSunglasses(), mini "Mini" O::modifierMini(), vip "VIP" O::modifierVip(), invert "Invert" O::modifierInvert(), chameleon "Chameleon" O::modifierChameleon(),
        armored "Armored" O::modifierArmored(), shifter "Shifter" O::modifierShifter();
};
fn chosen(o: &CustomOption) -> bool { !o.is_null() && o.getSelection() > 0 }
fn only_if(first: CustomOption, then: CustomOption) -> CustomOption { if chosen(&first) { then } else { first } }

/// Can be in this game?
fn possible(r: &role::Role) -> bool {
    match r.def.key {
        "hunter" => role::by_key("werewolf").is_some_and(|w| w.rate.sel() > 0) && common::opt::by_id(1502).is_none_or(|o| o.bool()),
        "cursed_pirate" => r.rate.sel() > 0 && ports::enough_impostors(),
        _ => r.rate.sel() > 0,
    }
}
fn read() -> Vec<Entry> {
    let mut l: Vec<Entry> = role::all().into_iter().map(|r| Entry {
        name: loc::tr_in("en", &format!("uc.role.{}.name", r.def.key)), color: r.def.color, key: format!("uc.help.{}", r.def.key.replace('_', "")), ours: true, on: possible(r),
        team: match r.def.side { _ if r.def.key == "poltergeist" => Team::Ghost, Side::Impostor => Team::Impostor, Side::Crew => Team::Crew, Side::Neutral => Team::Neutral, Side::Modifier => Team::Modifier },
    }).collect();
    l.extend(TOR.iter().map(|t| { let i = (t.color)(); Entry { name: t.name.into(), team: t.team, color: if i.is_null() { t.team.color() } else { i.color() }, key: format!("tor.help.{}", t.key), ours: false, on: chosen(&(t.rate)()) } }));
    l.sort_by(|a, b| (a.team, &a.name).cmp(&(b.team, &b.name)));
    l
}
/// Also what is off (tests).
pub static EVERYTHING: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
/// What can appear in this game, as it is set right now.
pub fn entries() -> Vec<Entry> { let everybody = uc_base::everyone_has_mod(); read().into_iter().filter(|e| EVERYTHING.get() || e.on && (everybody || !e.ours)).collect() }
/// The role of the local player.
pub fn own() -> Option<String> {
    if !now::in_round() { return None; }
    if let Some(r) = role::all().into_iter().find(|r| r.def.side != Side::Modifier && r.mine()) { return Some(format!("uc.help.{}", r.def.key.replace('_', ""))); }
    let i = role::main_of(now::me()?).filter(|i| !i.isModifier())?;
    let name = i.name().to_string();
    TOR.iter().find(|t| t.team != Team::Modifier && t.name.eq_ignore_ascii_case(&name)).map(|t| format!("tor.help.{}", t.key))
}

pub static LANGUAGES: [&str; 26] = [
    "English", "Español (LA)", "Português (BR)", "Português", "Korean", "Русский", "Nederlands", "Filipino", "Français", "Deutsch", "Italiano", "Japanese", "Español", "Chinese (S)", "Chinese (T)", "Gaeilge",
    "Türkçe", "Polski", "Czech", "Magyar", "Română", "Svenska", "Suomi", "Ukrainian", "Indonesia", "Tieng Viet",
];
pub fn codes() -> impl Iterator<Item = &'static str> { loc::GAME.iter().chain(&loc::EXTRA).copied() }
pub fn language(code: &str) -> &str { codes().position(|c| c == code).map_or(code, |i| LANGUAGES[i]) }

/// Letters the font of the game does not have, and what stands for them. The first one it has is taken, then the letter without its marks.
const FOLD: &[(&str, &str)] = &[
    ("іíìîïįīĩỉị", "i"), ("ІÍÌÎÏİĮĪĨỈỊ", "I"), ("їı", "ïi"), ("Ї", "ÏI"), ("є", "еe"), ("Є", "ЕE"), ("ґ", "гr"), ("Ґ", "ГR"), ("ğģ", "g"), ("ĞĢ", "G"), ("şśš", "s"), ("ŞŚŠ", "S"), ("ł", "l"), ("Ł", "L"), ("đď", "d"), ("ĐĎ", "D"),
    ("őỏơốồổỗộớờởỡợõóòôöọō", "öo"), ("ŐỎƠỐỒỔỖỘỚỜỞỠỢÕÓÒÔÖỌŌ", "ÖO"), ("űưủứừửữựụũůúùûüū", "üu"), ("ŰƯỦỨỪỬỮỰỤŨŮÚÙÛÜŪ", "ÜU"), ("ș", "şs"), ("Ș", "ŞS"), ("ț", "ţt"), ("Ț", "ŢT"), ("ţť", "t"), ("ŢŤ", "T"),
    ("’‘", "'"), ("“”", "\""), ("–\u{2014}", "-"), ("ăâáàảãạắằẳẵặấầẩẫậåäąā", "a"), ("ĂÂÁÀẢÃẠẮẰẲẴẶẤẦẨẪẬÅÄĄĀ", "A"), ("êéèẻẽẹếềểễệëěęē", "e"), ("ÊÉÈẺẼẸẾỀỂỄỆËĚĘĒ", "E"), ("ćčç", "c"), ("ĆČÇ", "C"),
    ("ńňñ", "n"), ("ŃŇÑ", "N"), ("řŕ", "r"), ("ŘŔ", "R"), ("źżž", "z"), ("ŹŻŽ", "Z"), ("ýỳỷỹỵÿ", "y"), ("ÝỲỶỸỴ", "Y"),
];
static FONT: MainCell<Held<TMP_FontAsset>> = MainCell::new(Held::new(TMP_FontAsset::NULL));
static KNOWN: MainCell<RefCell<BTreeMap<char, char>>> = MainCell::new(RefCell::new(BTreeMap::new()));
pub fn use_font(f: TMP_FontAsset) { if !FONT.get().same(f) { FONT.set(f); KNOWN.borrow_mut().clear(); } }
fn fold(c: char) -> char {
    let Some(f) = FONT.get().live() else { return c };
    if let Some(k) = KNOWN.borrow().get(&c) { return *k; }
    let has = |c: char| c.is_ascii() || u16::try_from(c as u32).is_ok_and(|c| f.HasCharacter_Char_Boolean_Boolean(c, true, true));
    let to = if has(c) { c } else { FOLD.iter().find(|(from, _)| from.contains(c)).and_then(|(_, to)| to.chars().find(|c| has(*c))).unwrap_or(c) };
    KNOWN.borrow_mut().insert(c, to);
    to
}
pub fn readable(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() { match if c.is_ascii() { c } else { fold(c) } { '…' => o.push_str("..."), c => o.push(c) } }
    o
}
