//! The desktop app's `host/services.rs` for the Android app: the same names, answered by the phone.

use super::art::AppArtHost;
use super::message_box::MessageBox;
use super::process::{self, Env};
use super::ready::WhenReady;
use super::{ask, Phone};
use futures::future::BoxFuture;
use futures::FutureExt;
use ppo_core::{AppInfo, Scope};
use ppo_main::drawing_info::DisplayLike;
use ppo_main::error::{MainError, MainResult};
use ppo_main::setup::{AppForMain, SaveDialogOptions, SaveDialogResult};
use ppo_main::update_engine::install::InstallOps;
use ppo_main::update_engine::rules::CodedError;
use ppo_main::update_engine::EngineApp;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

const LOG: Scope = Scope::new("android");

pub type OpenPath = Arc<dyn Fn(String) -> BoxFuture<'static, String> + Send + Sync>;

/// The phone, as a bug report names it.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Device {
    /// "Android 16 (Galaxy S24 Ultra)"
    pub system: String,
    pub web_view: String,
    pub cpu: Option<String>,
    pub cores: usize,
    pub memory_bytes: f64,
}

pub struct HostServices {
    pub app_info: AppInfo,
    pub phone: Arc<dyn Phone>,
    pub device: Device,
    pub test_mode_active: bool,
    pub node_env_production: bool,
    pub launcher_dir: PathBuf,
    pub ready: WhenReady,
    pub art: OnceLock<Arc<AppArtHost>>,
}

impl HostServices {
    pub fn env(&self) -> Env {
        process::process_env()
    }
    pub fn platform(&self) -> String {
        process::platform().to_string()
    }
    pub fn user_data(&self) -> String {
        self.app_info.paths.user_data.to_string_lossy().into_owned()
    }
    pub fn is_packaged(&self) -> bool {
        self.app_info.packaged
    }
    pub fn locale(&self) -> String {
        self.app_info.locale.clone()
    }
    pub fn cwd(&self) -> String {
        self.app_info.paths.cwd.to_string_lossy().into_owned()
    }
    pub fn is_development(&self) -> bool {
        false
    }
    pub fn emissary_testing(&self) -> bool {
        false
    }
    pub fn under_arm64_translation(&self) -> bool {
        false
    }
    /// (Only named in the log: the migrations are in the code.)
    pub fn migrations_folder(&self) -> PathBuf {
        "migrations".into()
    }

    /// `ask`, whose answer nobody waits for or reads.
    fn tell(&self, what: &'static str, with: Value) {
        let phone = self.phone.clone();
        let tell = move || {
            if let Err(e) = phone.ask(what, with) {
                LOG.warn(format!("{what}: {e}"));
            }
        };
        std::thread::spawn(tell);
    }

    /// "" when it opened, else why not.
    pub fn open_path(&self) -> OpenPath {
        let phone = self.phone.clone();
        Arc::new(move |path| {
            let phone = phone.clone();
            async move { ask(&phone, "openPath", json!({ "path": path })).await.err().unwrap_or_default() }.boxed()
        })
    }
    pub fn open_external(&self) -> ppo_brawlback::auth::OpenUrl {
        let phone = self.phone.clone();
        Arc::new(move |url| {
            let phone = phone.clone();
            async move { ask(&phone, "openExternal", json!({ "url": url })).await.map(|_| ()) }.boxed()
        })
    }
    /// (A phone's app folder has no trash: the page asked the player already.)
    pub fn trash_item(&self) -> ppo_replays::database_replay_provider::database_replay_provider::TrashItem {
        Arc::new(|path| async move { std::fs::remove_file(path).map_err(|e| e.to_string()) }.boxed())
    }
    /// The app's folder is readable by the app alone, and a login is kept there as it is, today too.
    pub fn safe_storage(&self) -> Option<Arc<dyn ppo_accounts::session_store::Cipher>> {
        None
    }
    pub fn hand_over_windows(&self) -> Option<Arc<dyn ppo_brawlback::transition_window::HandOverWindows>> {
        None
    }
    pub fn art_host(&self) -> Arc<AppArtHost> {
        let agent = || format!("BrawlOnline/{} (Android)", self.app_info.version);
        self.art.get_or_init(|| Arc::new(AppArtHost::new(&agent(), &self.app_info.locale))).clone()
    }
    /// The button pressed; the box's `cancel_id` when it can't be shown, so nothing happens that nobody chose.
    pub fn show_message_box(&self, o: MessageBox, _on_window: bool) -> BoxFuture<'static, u32> {
        let phone = self.phone.clone();
        async move {
            let with = json!({ "kind": o.kind, "buttons": o.buttons, "defaultId": o.default_id, "cancelId": o.cancel_id,
                "title": o.title, "message": o.message, "detail": o.detail });
            let answer = ask(&phone, "messageBox", with).await.ok().and_then(|v| v.as_u64()).and_then(|n| u32::try_from(n).ok());
            answer.filter(|n| (*n as usize) < o.buttons.len()).unwrap_or(o.cancel_id)
        }
        .boxed()
    }
    pub fn app_for_main(self: &Arc<Self>) -> Arc<dyn AppForMain> {
        Arc::new(MainApp(self.clone()))
    }
    pub fn engine_app(self: &Arc<Self>) -> Arc<dyn EngineApp> {
        Arc::new(AppUpdates(self.clone()))
    }
    pub fn install_ops(&self) -> Arc<dyn InstallOps> {
        Arc::new(NoInstaller)
    }
}

struct MainApp(Arc<HostServices>);

impl AppForMain for MainApp {
    fn platform(&self) -> String {
        self.0.platform()
    }
    fn arch(&self) -> String {
        process::arch().into()
    }
    fn version(&self) -> String {
        self.0.app_info.version.clone()
    }
    fn is_packaged(&self) -> bool {
        self.0.is_packaged()
    }
    fn user_data(&self) -> String {
        self.0.user_data()
    }
    fn logs_path(&self) -> String {
        self.0.app_info.paths.logs.to_string_lossy().into_owned()
    }
    fn downloads_path(&self) -> String {
        self.0.app_info.paths.downloads.to_string_lossy().into_owned()
    }
    fn temp_dir(&self) -> String {
        ppo_common::node_os::tmpdir()
    }
    fn home_dir(&self) -> String {
        self.0.app_info.paths.home.to_string_lossy().into_owned()
    }
    fn operating_system(&self) -> String {
        self.0.device.system.clone()
    }
    fn date_string(&self) -> String {
        String::new()
    }
    fn webview_version(&self) -> String {
        self.0.device.web_view.clone()
    }
    fn cpus(&self) -> (Option<String>, usize) {
        (self.0.device.cpu.clone(), self.0.device.cores)
    }
    fn total_memory(&self) -> f64 {
        self.0.device.memory_bytes
    }
    fn gpu_device(&self) -> BoxFuture<'static, Value> {
        async { Value::Null }.boxed()
    }
    fn gpu_feature_status(&self) -> Option<Value> {
        None
    }
    fn env(&self, name: &str) -> Option<String> {
        (self.0.env())(name)
    }
    fn switch_value(&self, _: &str) -> String {
        String::new()
    }
    fn displays(&self) -> Option<(Vec<DisplayLike>, Option<DisplayLike>)> {
        None
    }
    fn power_state(&self) -> Option<String> {
        None
    }
    /// (The app saves a file through Android's own picker: its `downloadLogs`.)
    fn show_save_dialog(&self, _: SaveDialogOptions) -> BoxFuture<'static, MainResult<SaveDialogResult>> {
        async { Err(MainError::new("The app saves files itself.")) }.boxed()
    }
    fn show_item_in_folder(&self, path: &str) {
        self.0.tell("showItemInFolder", json!({ "path": path }));
    }
}

/// The app updates itself (AppUpdate.java): the desktop's updater never installs anything here.
struct AppUpdates(Arc<HostServices>);

impl EngineApp for AppUpdates {
    fn before_quit_for_update(&self) {}
    fn quit(&self) {}
    fn show_notification(&self, title: &str, body: &str) {
        self.0.tell("notify", json!({ "title": title, "body": body }));
    }
}

struct NoInstaller;

fn not_here() -> CodedError {
    CodedError::new("The app updates itself.", "ENOSYS")
}

impl InstallOps for NoInstaller {
    fn spawn_detached(&self, _: &str, _: &[String], _: Option<Vec<(String, String)>>) -> Result<(), CodedError> {
        Err(not_here())
    }
    fn unlink_sync(&self, _: &str) -> Result<(), CodedError> {
        Err(not_here())
    }
    fn rename_sync(&self, _: &str, _: &str) -> Result<(), CodedError> {
        Err(not_here())
    }
    fn exec_file_sync(&self, _: &str, _: &[String], _: Option<Vec<(String, String)>>) -> Result<(), CodedError> {
        Err(not_here())
    }
    fn open_path(&self, _: &str) {}
    fn env(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}
