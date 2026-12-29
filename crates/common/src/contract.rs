//! contract.txt: every place one of our DLLs finds something of another one at (`wire.rs`). What has been released is never changed and
//! never goes away, so nothing disappears from that list. New places: run this test with NEW_PLACES=1, it writes them at the end.
use crate::*;

fn places() -> Vec<String> {
    let bridges = [atlas::slot::contract(), collection::slot::contract(), input_lock::slot::contract(), link::slot::contract(), maps::slot::contract(), shields::slot::contract()];
    let traits = [atlas::guests::contract(), collection::visitors::contract()];
    let listeners = [collection::needs::contract(), collection::losses::contract(), collection::deeds::contract(), opt::owned::contract(), panels::blocks::contract(), round_log::ends::contract()];
    bridges.into_iter().flatten().chain(traits).chain([season::boxes::contract(), season::wardrobes::contract()]).chain(listeners).collect()
}
#[test]
fn nothing_released_has_changed() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/contract.txt");
    let (now, text) = (places(), std::fs::read_to_string(file).unwrap_or_default());
    let old: Vec<&str> = text.lines().collect();
    let gone: Vec<_> = old.iter().filter(|o| !now.iter().any(|n| n == *o)).collect();
    assert!(gone.is_empty(), "released, and now different or gone. Give the new form a new name and keep the old one: {gone:?}");
    let new: Vec<_> = now.iter().filter(|n| !old.contains(&n.as_str())).cloned().collect();
    if !new.is_empty() && std::env::var("NEW_PLACES").is_ok() { std::fs::write(file, text + &new.join("\n") + "\n").unwrap(); return; }
    assert!(new.is_empty(), "not in contract.txt yet: {new:?}");
}
/// Every one of them is in `places`.
#[test]
fn none_forgotten() {
    let mut found = 0;
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
        let f = f.unwrap().path();
        if f.ends_with("wire.rs") || f.ends_with("contract.rs") { continue; }
        let text = std::fs::read_to_string(f).unwrap();
        for part in text.split("crate::").skip(1) {
            if part.starts_with("bridge! {") || part.starts_with("shared_trait! {") { found += 1; }
            if part.starts_with("listeners! {") { found += part[..part.find("; }").into_iter().chain(part.find("\n}")).min().unwrap()].matches("fn ").count(); }
        }
    }
    assert_eq!(found, 6 + 4 + 6);
}
