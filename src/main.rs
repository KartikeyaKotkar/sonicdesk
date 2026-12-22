#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod audio;
mod diagnostics;
mod engine;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux::main;
