mod bar;
mod block;
mod cmd;
mod data;
mod devtools;
mod downloads;
mod engine;
mod exts;
mod limit;
mod lucide;
mod news;
mod overlay;
mod paint;
mod panel;
mod rewind;
mod shell;
mod shot;
mod store;
mod strip;
mod tip;
mod update;
mod vault;

use std::ffi::c_void;

#[unsafe(no_mangle)]
pub extern "system" fn RunWinMain(_instance: *mut c_void, _line: *const u16, _show: i32, sandbox: *mut c_void, _version: *mut c_void) -> i32 {
    engine::run(sandbox)
}

#[unsafe(no_mangle)]
pub extern "C" fn RunConsoleMain(_argc: i32, _argv: *mut *mut i8, sandbox: *mut c_void, _version: *mut c_void) -> i32 {
    engine::run(sandbox)
}
