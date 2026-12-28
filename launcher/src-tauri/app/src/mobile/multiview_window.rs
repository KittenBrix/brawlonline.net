//! iOS and Android: Multiview's window of four games is not on a phone (one game at a time). The same API as
//! ../multiview_window.rs, doing nothing.

use ppo_spectate::multiview::{Multiview, MultiviewWindow};
use ppo_core::Scope;
use serde_json::Value;

const LOG: Scope = Scope::new("multiview");

pub fn set_multiview(_multiview: Multiview) {}

pub fn close() {}

pub struct AppMultiviewWindow;

impl MultiviewWindow for AppMultiviewWindow {
    fn open(&self) {
        LOG.info(format!("Multiview is not available on {}", crate::mobile::OS_NAME));
    }
    fn cell_at_pointer(&self) -> Option<usize> {
        None
    }
    fn primary_button_down(&self) -> Option<bool> {
        None
    }
    fn set_above_games(&self, _above: bool) {}
    fn show(&self, _view: Value) {}
    fn raise_games(&self, _pids: &[u32]) -> bool {
        false
    }
    fn game_window_shown(&self, _pid: u32) -> Option<bool> {
        None
    }
    fn game_volume(&self, _pid: u32) -> Option<f32> {
        None
    }
    fn set_game_volume(&self, _pid: u32, _volume: f32) -> bool {
        false
    }
}
