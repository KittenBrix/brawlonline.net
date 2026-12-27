//! The Rust structs and constants are the C header's: the C compiler compares them.
#![cfg(unix)]

mod support;

use ppo_engine_abi::raw::{self, Api, Info, StartArgs};
use std::fmt::Write;
use std::mem::offset_of;

#[test]
fn the_rust_side_matches_the_header() {
    let mut c = String::from("#include <stddef.h>\n#include <string.h>\n#include \"ppo_engine.h\"\n");
    let mut same = |what: String, value: u64| writeln!(c, "_Static_assert({what} == {value}, \"{}\");", what.replace('"', "'")).unwrap();
    macro_rules! layout {
        ($c:literal, $rust:ty, $($field:ident),*) => {
            same(format!("sizeof({})", $c), size_of::<$rust>() as u64);
            $(same(format!("offsetof({}, {})", $c, stringify!($field)), offset_of!($rust, $field) as u64);)*
        };
    }
    layout!("ppo_engine_info", Info, size, id, version, core);
    layout!("ppo_engine_start_args", StartArgs, size, surface, data_dir, runtime_dir, flags, on_exit, user);
    layout!("ppo_engine_api", Api, abi, size, info, start, stop, running, set_log, probe_disc, set_surface);
    same("PPO_ENGINE_ABI".into(), raw::ABI.into());
    same("PPO_ENGINE_TOUCH".into(), raw::TOUCH.into());
    same("PPO_ENGINE_STARTED".into(), raw::STARTED as u64);
    same("PPO_ENGINE_BUSY".into(), raw::BUSY as u64);
    same("PPO_ENGINE_UNAVAILABLE".into(), raw::UNAVAILABLE as u64);
    same("PPO_ENGINE_FAILED".into(), raw::FAILED as u64);
    same("sizeof(PPO_ENGINE_GET) - 1".into(), raw::GET.len() as u64);

    let file = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("header.c");
    std::fs::write(&file, c).unwrap();
    support::cc(&["-fsyntax-only"], &[file]);
}
