#![feature(error_generic_member_access)]

pub use engine_macros::create_board;

pub mod board;
pub mod events;
pub mod game_state;
pub mod piece;
pub mod randomizer;
pub mod rotation;
pub mod scoring;

#[cfg(target_arch = "wasm32")]
pub mod wasm;
