//! Questions between mods of ours that are DLLs of their own: a text in, a text out, under a name in the AppDomain.
//! ```ignore
//! il2::ask::answer("UnknownsAtlas.Crisis", |q| ...);                  // the one who knows
//! il2::ask::ask("UnknownsAtlas.Crisis", "now")                        // None: nobody answers there
//! ```
use crate::{host::{self, Managed}, net_fn, obj::{Ref, Str}, thunk};

const KIND: &str = "System.Func{string,string}";

pub fn answer(name: &str, f: fn(&str) -> String) { host::set_data(name, &net_fn!(KIND, |question: Str| -> Str { Str::new(&f(&question.to_string())) })) }
pub fn ask(name: &str, question: &str) -> Option<String> {
    let f = host::data(name);
    if !f.is(KIND) { return None; }
    let a = thunk!("call|System.Func{string,string}|Invoke" => Str, &f => &Managed, Str::new(question) => Str);
    Some(if a.is_null() { String::new() } else { a.to_string() })
}
