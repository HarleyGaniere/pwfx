//! The `Backend` QObject used by the QML user interface.
//!
//! Data crosses into QML as JSON strings: QML parses them with `JSON.parse`
//! and sends edits back through the invokables below.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(QString, chains_json, READ, NOTIFY)]
        #[qproperty(QString, devices_json, READ, NOTIFY)]
        #[qproperty(bool, auto_apply, READ, WRITE = set_auto_apply_saved, NOTIFY)]
        type Backend = super::BackendRust;
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        fn set_auto_apply_saved(self: Pin<&mut Backend>, value: bool);

        #[qsignal]
        fn show_message(self: Pin<&mut Backend>, title: QString, text: QString, details: QString);
        #[qsignal]
        fn status(self: Pin<&mut Backend>, text: QString);

        #[qinvokable]
        fn refresh_all(self: Pin<&mut Backend>);
        #[qinvokable]
        fn refresh_devices(self: Pin<&mut Backend>);
        #[qinvokable]
        fn poll_states(self: Pin<&mut Backend>);

        #[qinvokable]
        fn add_chain(self: Pin<&mut Backend>, direction: &QString, name: &QString) -> i32;
        #[qinvokable]
        fn remove_chain(self: Pin<&mut Backend>, index: i32);
        #[qinvokable]
        fn duplicate_chain(self: Pin<&mut Backend>, index: i32) -> i32;
        #[qinvokable]
        fn set_chain_field(self: Pin<&mut Backend>, index: i32, key: &QString, value: &QString);

        #[qinvokable]
        fn add_effect(self: Pin<&mut Backend>, chain: i32, kind: &QString) -> i32;
        #[qinvokable]
        fn remove_effect(self: Pin<&mut Backend>, chain: i32, effect: i32);
        #[qinvokable]
        fn move_effect(self: Pin<&mut Backend>, chain: i32, from: i32, to: i32);
        #[qinvokable]
        fn set_effect_enabled(self: Pin<&mut Backend>, chain: i32, effect: i32, enabled: bool);
        #[qinvokable]
        fn set_effect_title(self: Pin<&mut Backend>, chain: i32, effect: i32, title: &QString);
        #[qinvokable]
        fn set_effect_keep_on_bypass(self: Pin<&mut Backend>, chain: i32, effect: i32, keep: bool);
        #[qinvokable]
        fn effect_json(self: &Backend, chain: i32, effect: i32) -> QString;
        #[qinvokable]
        fn update_effect(self: Pin<&mut Backend>, chain: i32, effect: i32, json: &QString);

        #[qinvokable]
        fn apply(self: Pin<&mut Backend>, chain: i32) -> bool;
        #[qinvokable]
        fn set_active(self: Pin<&mut Backend>, chain: i32, active: bool);
        #[qinvokable]
        fn set_bypass(self: Pin<&mut Backend>, chain: i32, bypass: bool);
        #[qinvokable]
        fn set_meter(self: Pin<&mut Backend>, chain: i32, on: bool);
        #[qinvokable]
        fn meter_levels(self: Pin<&mut Backend>) -> QString;
        #[qinvokable]
        fn reset_meter(self: Pin<&mut Backend>);
        #[qinvokable]
        fn make_default(self: Pin<&mut Backend>, chain: i32);
        #[qinvokable]
        fn config_text(self: &Backend, chain: i32) -> QString;
        #[qinvokable]
        fn save_drop_in(self: Pin<&mut Backend>, chain: i32, url: &QString);
        #[qinvokable]
        fn service_log(self: &Backend, chain: i32) -> QString;
        #[qinvokable]
        fn config_path(self: &Backend, chain: i32) -> QString;

        #[qinvokable]
        fn scan_plugins(self: &Backend, lv2: bool) -> QString;
        #[qinvokable]
        fn pipewire_lv2_missing(self: &Backend) -> bool;
        #[qinvokable]
        fn lv2_details(self: &Backend, uri: &QString) -> QString;
        #[qinvokable]
        fn plugin_defaults(self: &Backend, kind: &QString, plugin: &QString, label: &QString) -> QString;
        #[qinvokable]
        fn plugin_help(self: &Backend, lv2: bool) -> QString;

        #[qinvokable]
        fn import_eq(self: &Backend, url: &QString) -> QString;
        #[qinvokable]
        fn export_eq(self: Pin<&mut Backend>, url: &QString, json: &QString);
        #[qinvokable]
        fn eq_response(self: &Backend, json: &QString, selected: i32, samples: i32) -> QString;

        #[qinvokable]
        fn audio_file_channels(self: &Backend, path: &QString) -> i32;
        #[qinvokable]
        fn url_to_path(self: &Backend, url: &QString) -> QString;
        #[qinvokable]
        fn file_exists(self: &Backend, path: &QString) -> bool;
        #[qinvokable]
        fn open_config_dir(self: &Backend);
        #[qinvokable]
        fn config_dir(self: &Backend) -> QString;

        #[qinvokable]
        fn ir_dir_url(self: &Backend) -> QString;
        #[qinvokable]
        fn ir_files(self: &Backend) -> QString;
        #[qinvokable]
        fn copy_ir(self: &Backend, path: &QString) -> QString;
        #[qinvokable]
        fn open_ir_dir(self: &Backend);

        #[qinvokable]
        fn effect_presets(self: &Backend, chain: i32, effect: i32) -> QString;
        #[qinvokable]
        fn save_effect_preset(self: Pin<&mut Backend>, chain: i32, effect: i32, name: &QString) -> bool;
        #[qinvokable]
        fn load_effect_preset(self: Pin<&mut Backend>, chain: i32, effect: i32, file: &QString) -> bool;
        #[qinvokable]
        fn chain_presets(self: &Backend) -> QString;
        #[qinvokable]
        fn save_chain_preset(self: Pin<&mut Backend>, chain: i32, name: &QString) -> bool;
        #[qinvokable]
        fn load_chain_preset(self: Pin<&mut Backend>, chain: i32, file: &QString) -> bool;
        #[qinvokable]
        fn delete_preset(self: Pin<&mut Backend>, file: &QString) -> bool;

        /// Plays calibration noise at `level` dBFS RMS to the chain's device,
        /// or stops it when `level` is 0. Returns an error, or "".
        #[qinvokable]
        fn calibration_noise(self: Pin<&mut Backend>, chain: i32, level: f64) -> QString;
        #[qinvokable]
        fn calibration_playing(self: Pin<&mut Backend>) -> bool;
        /// The level reading that noise at `level` dBFS RMS gives.
        #[qinvokable]
        fn calibration_reading(self: &Backend, level: f64) -> f64;
        /// The cap's Autogain target and Limiter threshold, as JSON.
        #[qinvokable]
        fn cap_levels(self: &Backend, json: &QString) -> QString;
        #[qinvokable]
        fn import_chain_presets(self: Pin<&mut Backend>, url: &QString) -> bool;
        #[qinvokable]
        fn export_chain_preset(self: Pin<&mut Backend>, file: &QString, url: &QString);
    }
}

use crate::model::{config_dir, ir_dir, make_slug, Chain, Effect, EqBand, Store};
use crate::pipewire::{self, Device, State};
use crate::{confgen, eq, host, meter, plugins, presets};
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use serde::Serialize;
use serde_json::json;
use std::collections::HashMap;
use std::path::Path;

pub struct BackendRust {
    chains_json: QString,
    devices_json: QString,
    auto_apply: bool,
    store: Store,
    devices: Vec<Device>,
    states: HashMap<String, State>,
    /// What each chain's process is running, for live updates and compacting.
    applied: HashMap<String, pipewire::Running>,
    /// Consecutive polls each chain was quiet.
    quiet_polls: HashMap<String, u32>,
    /// The level meter, while it is shown.
    meter: Option<meter::ChainMeter>,
    /// Calibration noise playing for a volume cap.
    noise: Option<crate::calibrate::Noise>,
}

impl Default for BackendRust {
    fn default() -> Self {
        let store = Store::load();
        // Chains whose config on disk matches are what is running now.
        let applied = store
            .chains
            .iter()
            .filter_map(|c| {
                let form = pipewire::running_form(c)?;
                Some((c.id.clone(), pipewire::Running { chain: c.clone(), form }))
            })
            .collect();
        Self {
            chains_json: QString::from("[]"),
            devices_json: QString::from("[]"),
            auto_apply: store.auto_apply,
            store,
            devices: Vec::new(),
            states: HashMap::new(),
            applied,
            quiet_polls: HashMap::new(),
            meter: None,
            noise: None,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EffectView {
    kind: String,
    name: String,
    summary: String,
    type_name: &'static str,
    title: String,
    enabled: bool,
    keep_on_bypass: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChainView<'a> {
    id: &'a str,
    name: &'a str,
    direction: &'a str,
    target: &'a str,
    channels: &'a str,
    enabled: bool,
    bypass: bool,
    node_name: String,
    state: &'static str,
    dirty: bool,
    target_name: String,
    effects: Vec<EffectView>,
}

const LV2_MISSING: &str = "PipeWire's LV2 support isn't installed, so chains with LV2 plugins can't start. \
On Fedora it's a separate package: find it with “dnf search pipewire lv2”. LADSPA plugins work without it.";

fn idx(i: i32) -> Option<usize> {
    usize::try_from(i).ok()
}

fn qs(s: impl AsRef<str>) -> QString {
    QString::from(s.as_ref())
}

/// Turns a `file://` URL from a QML file dialog into a local path.
pub fn url_to_path(url: &str) -> String {
    let rest = match url.strip_prefix("file://") {
        Some(r) => r,
        None => return url.to_string(),
    };
    // file://host/path: keep only the path
    let rest = if rest.starts_with('/') { rest } else { rest.find('/').map(|i| &rest[i..]).unwrap_or(rest) };
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Some(b) = std::str::from_utf8(&bytes[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl BackendRust {
    fn chain(&self, i: i32) -> Option<&Chain> {
        idx(i).and_then(|i| self.store.chains.get(i))
    }

    fn chain_mut(&mut self, i: i32) -> Option<&mut Chain> {
        idx(i).and_then(|i| self.store.chains.get_mut(i))
    }

    fn effect_mut(&mut self, c: i32, e: i32) -> Option<&mut Effect> {
        let e = idx(e)?;
        self.chain_mut(c)?.effects.get_mut(e)
    }

    fn view_json(&self) -> String {
        let views: Vec<ChainView> = self
            .store
            .chains
            .iter()
            .map(|c| {
                let target_name = if c.target.is_empty() {
                    String::new()
                } else {
                    self.devices
                        .iter()
                        .find(|d| d.name == c.target)
                        .map(|d| d.description.clone())
                        .unwrap_or_else(|| c.target.clone())
                };
                ChainView {
                    id: &c.id,
                    name: &c.name,
                    direction: &c.direction,
                    target: &c.target,
                    channels: &c.channels,
                    enabled: c.enabled,
                    bypass: c.bypass,
                    node_name: c.node_name(),
                    state: self.states.get(&c.id).copied().unwrap_or(State::Unknown).as_str(),
                    dirty: pipewire::is_dirty(c),
                    target_name,
                    effects: c
                        .effects
                        .iter()
                        .map(|e| EffectView {
                            kind: e.kind.clone(),
                            name: e.display_name(),
                            summary: e.summary(),
                            type_name: Effect::type_name(&e.kind),
                            title: e.title.clone(),
                            enabled: e.enabled,
                            keep_on_bypass: e.keep_on_bypass,
                        })
                        .collect(),
                }
            })
            .collect();
        serde_json::to_string(&views).unwrap_or_else(|_| "[]".into())
    }
}

impl qobject::Backend {
    /// Saves the store and republishes the chain list to QML.
    fn changed(mut self: Pin<&mut Self>) {
        if let Err(e) = self.rust().store.save() {
            self.as_mut().status(qs(format!("Could not save {}: {e}", Store::path().display())));
        }
        self.publish();
    }

    fn publish(mut self: Pin<&mut Self>) {
        let json = qs(self.rust().view_json());
        if json != self.rust().chains_json {
            self.as_mut().rust_mut().get_mut().chains_json = json;
            self.as_mut().chains_json_changed();
        }
    }

    fn message(self: Pin<&mut Self>, title: &str, text: &str, details: &str) {
        self.show_message(qs(title), qs(text), qs(details));
    }

    fn set_auto_apply_saved(mut self: Pin<&mut Self>, value: bool) {
        if self.rust().auto_apply == value {
            return;
        }
        {
            let r = self.as_mut().rust_mut().get_mut();
            r.auto_apply = value;
            r.store.auto_apply = value;
            let _ = r.store.save();
        }
        self.as_mut().auto_apply_changed();
    }

    fn refresh_all(mut self: Pin<&mut Self>) {
        self.as_mut().refresh_devices();
        self.as_mut().poll_states();
        if !host::has("pipewire") {
            self.as_mut().status(qs("The pipewire executable was not found."));
        } else if !pipewire::systemd_available() {
            self.as_mut().status(qs("systemctl was not found; chains cannot be started automatically."));
        }
    }

    fn refresh_devices(mut self: Pin<&mut Self>) {
        match pipewire::devices() {
            Ok(d) => self.as_mut().rust_mut().get_mut().devices = d,
            Err(e) => self.as_mut().status(qs(format!("Could not list devices: {e}"))),
        }
        let json = qs(serde_json::to_string(&self.rust().devices).unwrap_or_else(|_| "[]".into()));
        self.as_mut().rust_mut().get_mut().devices_json = json;
        self.as_mut().devices_json_changed();
        self.publish();
    }

    fn poll_states(mut self: Pin<&mut Self>) {
        let ids: Vec<String> = self.rust().store.chains.iter().map(|c| c.id.clone()).collect();
        self.as_mut().rust_mut().get_mut().states = pipewire::states(&ids);
        self.as_mut().compact_quiet();
        self.publish();
    }

    /// Bypassed effects first stay in a running chain at neutral values, so
    /// turning them off and on is instant. Once the chain has been quiet
    /// (see `pipewire::is_quiet`) for two polls, about 5 seconds, it is
    /// restarted without them so they cost no CPU. Nothing can be heard or
    /// moved by that.
    fn compact_quiet(mut self: Pin<&mut Self>) {
        const POLLS: u32 = 2;
        let candidates: Vec<pipewire::Running> = self
            .rust()
            .applied
            .values()
            .filter(|r| {
                r.form == pipewire::Form::Full
                    && r.chain.enabled
                    && self.rust().states.get(&r.chain.id) == Some(&State::Active)
                    && confgen::can_compact(&r.chain)
            })
            .cloned()
            .collect();
        for r in candidates {
            let id = r.chain.id.clone();
            let quiet = pipewire::is_quiet(&r.chain) == Some(true);
            let polls = {
                let rm = self.as_mut().rust_mut().get_mut();
                let n = rm.quiet_polls.entry(id.clone()).or_insert(0);
                *n = if quiet { *n + 1 } else { 0 };
                *n
            };
            if polls < POLLS {
                continue;
            }
            let result = pipewire::compact(&r.chain);
            let rm = self.as_mut().rust_mut().get_mut();
            rm.quiet_polls.remove(&id);
            // Either way don't try again until the chain is next applied.
            rm.applied.insert(id, pipewire::Running { chain: r.chain.clone(), form: pipewire::Form::Compact });
            let msg = match result {
                Ok(()) => format!("“{}”: removed the effects that are off while it was quiet.", r.chain.name),
                Err(e) => format!("“{}”: could not remove the effects that are off: {e}", r.chain.name),
            };
            self.as_mut().status(qs(msg));
        }
    }

    fn add_chain(mut self: Pin<&mut Self>, direction: &QString, name: &QString) -> i32 {
        let name = name.to_string().trim().to_string();
        let index = {
            let r = self.as_mut().rust_mut().get_mut();
            let taken: Vec<String> = r.store.chains.iter().map(|c| c.id.clone()).collect();
            let mut c = Chain {
                id: make_slug(&name, &taken),
                name: if name.is_empty() { "Effects".into() } else { name },
                direction: if direction.to_string() == "input" { "input".into() } else { "output".into() },
                ..Default::default()
            };
            c.effects.push(Effect::new("eq"));
            r.store.chains.push(c);
            r.store.chains.len() as i32 - 1
        };
        self.changed();
        index
    }

    fn remove_chain(mut self: Pin<&mut Self>, index: i32) {
        let Some(chain) = self.rust().chain(index).cloned() else { return };
        let r = self.as_mut().rust_mut().get_mut();
        r.applied.remove(&chain.id);
        r.quiet_polls.remove(&chain.id);
        if let Err(e) = pipewire::remove(&chain) {
            self.as_mut().status(qs(e));
        }
        self.as_mut().rust_mut().get_mut().store.chains.remove(index as usize);
        self.changed();
    }

    fn duplicate_chain(mut self: Pin<&mut Self>, index: i32) -> i32 {
        let Some(src) = self.rust().chain(index).cloned() else { return -1 };
        let new_index = {
            let r = self.as_mut().rust_mut().get_mut();
            let taken: Vec<String> = r.store.chains.iter().map(|c| c.id.clone()).collect();
            let mut c = src;
            c.name = format!("{} (copy)", c.name);
            c.id = make_slug(&c.name, &taken);
            c.enabled = false;
            c.bypass = false;
            r.store.chains.push(c);
            r.store.chains.len() as i32 - 1
        };
        self.changed();
        new_index
    }

    fn set_chain_field(mut self: Pin<&mut Self>, index: i32, key: &QString, value: &QString) {
        let (key, value) = (key.to_string(), value.to_string());
        {
            let Some(c) = self.as_mut().rust_mut().get_mut().chain_mut(index) else { return };
            match key.as_str() {
                "name" if !value.trim().is_empty() => c.name = value.trim().to_string(),
                "direction" => {
                    let dir = if value == "input" { "input" } else { "output" };
                    if c.direction != dir {
                        c.direction = dir.into();
                        c.target.clear();
                    }
                }
                "target" => c.target = value,
                "channels" => c.channels = value,
                _ => return,
            }
        }
        self.changed();
    }

    fn add_effect(mut self: Pin<&mut Self>, chain: i32, kind: &QString) -> i32 {
        let kind = kind.to_string();
        if !crate::model::EFFECT_KINDS.contains(&kind.as_str()) {
            return -1;
        }
        let index = {
            let Some(c) = self.as_mut().rust_mut().get_mut().chain_mut(chain) else { return -1 };
            let mut e = Effect::new(&kind);
            if matches!(kind.as_str(), "cap" | "drive" | "boost") {
                e.plugin = plugins::lsp_ladspa().unwrap_or_default();
            }
            if kind == "drive" {
                e.valve_plugin = plugins::find_ladspa("valve_1209.so").unwrap_or_default();
            }
            c.effects.push(e);
            c.effects.len() as i32 - 1
        };
        self.changed();
        index
    }

    fn remove_effect(mut self: Pin<&mut Self>, chain: i32, effect: i32) {
        {
            let Some(c) = self.as_mut().rust_mut().get_mut().chain_mut(chain) else { return };
            match idx(effect) {
                Some(e) if e < c.effects.len() => {
                    c.effects.remove(e);
                }
                _ => return,
            }
        }
        self.changed();
    }

    fn move_effect(mut self: Pin<&mut Self>, chain: i32, from: i32, to: i32) {
        {
            let Some(c) = self.as_mut().rust_mut().get_mut().chain_mut(chain) else { return };
            let (Some(f), Some(t)) = (idx(from), idx(to)) else { return };
            if f >= c.effects.len() || t >= c.effects.len() || f == t {
                return;
            }
            let e = c.effects.remove(f);
            c.effects.insert(t, e);
        }
        self.changed();
    }

    fn set_effect_enabled(mut self: Pin<&mut Self>, chain: i32, effect: i32, enabled: bool) {
        {
            let Some(e) = self.as_mut().rust_mut().get_mut().effect_mut(chain, effect) else { return };
            e.enabled = enabled;
        }
        self.changed();
    }

    fn set_effect_title(mut self: Pin<&mut Self>, chain: i32, effect: i32, title: &QString) {
        {
            let Some(e) = self.as_mut().rust_mut().get_mut().effect_mut(chain, effect) else { return };
            e.title = title.to_string().trim().to_string();
        }
        self.changed();
    }

    fn set_effect_keep_on_bypass(mut self: Pin<&mut Self>, chain: i32, effect: i32, keep: bool) {
        {
            let Some(e) = self.as_mut().rust_mut().get_mut().effect_mut(chain, effect) else { return };
            if e.keep_on_bypass == keep {
                return;
            }
            e.keep_on_bypass = keep;
        }
        self.changed();
    }

    fn effect_json(&self, chain: i32, effect: i32) -> QString {
        let e = self.rust().chain(chain).and_then(|c| idx(effect).and_then(|i| c.effects.get(i)));
        qs(e.map(|e| serde_json::to_string(e).unwrap_or_default()).unwrap_or_else(|| "null".into()))
    }

    /// Replaces an effect's settings. The title and enabled flag are kept: they are
    /// edited separately from the chain page.
    fn update_effect(mut self: Pin<&mut Self>, chain: i32, effect: i32, json: &QString) {
        let Ok(mut new) = serde_json::from_str::<Effect>(&json.to_string()) else {
            self.status(qs("Invalid effect data"));
            return;
        };
        {
            let Some(e) = self.as_mut().rust_mut().get_mut().effect_mut(chain, effect) else { return };
            new.kind = e.kind.clone();
            new.title = e.title.clone();
            new.enabled = e.enabled;
            new.keep_on_bypass = e.keep_on_bypass;
            *e = new;
        }
        self.changed();
    }

    fn apply(mut self: Pin<&mut Self>, chain: i32) -> bool {
        // A volume cap added before LSP Plugins was installed finds it now.
        if let Some(c) = self.as_mut().rust_mut().get_mut().chain_mut(chain) {
            for e in c.effects.iter_mut().filter(|e| matches!(e.kind.as_str(), "cap" | "drive" | "boost")) {
                if e.plugin.is_empty() {
                    e.plugin = plugins::lsp_ladspa().unwrap_or_default();
                }
                if e.kind == "drive" && e.valve_plugin.is_empty() {
                    e.valve_plugin = plugins::find_ladspa("valve_1209.so").unwrap_or_default();
                }
            }
        }
        let Some(c) = self.rust().chain(chain).cloned() else { return false };
        let _ = self.rust().store.save();
        let active = self.rust().states.get(&c.id) == Some(&State::Active);
        let running = self.rust().applied.get(&c.id).cloned();
        let ok = match pipewire::update(running.as_ref(), &c, active) {
            Ok((how, form)) => {
                let msg = match how {
                    pipewire::Applied::Live => format!("“{}” updated.", c.name),
                    pipewire::Applied::Restarted => format!("“{}” restarted.", c.name),
                    pipewire::Applied::Stopped => format!("“{}” stopped.", c.name),
                };
                let r = self.as_mut().rust_mut().get_mut();
                r.applied.insert(c.id.clone(), pipewire::Running { chain: c.clone(), form });
                r.quiet_polls.remove(&c.id);
                self.as_mut().status(qs(msg));
                true
            }
            Err(e) => {
                let log = pipewire::journal(&c.id, 30);
                self.as_mut().message("Could not apply", &format!("“{}” could not be applied.\n\n{e}", c.name), &log);
                false
            }
        };
        self.poll_states();
        ok
    }

    fn set_active(mut self: Pin<&mut Self>, chain: i32, active: bool) {
        {
            let Some(c) = self.as_mut().rust_mut().get_mut().chain_mut(chain) else { return };
            if c.enabled == active {
                return;
            }
            c.enabled = active;
        }
        self.as_mut().changed();
        self.apply(chain);
    }

    /// Bypasses all effects of a chain for comparing, or ends that. Applied
    /// right away when the chain runs: it only changes values, so the audio
    /// doesn't stop.
    fn set_bypass(mut self: Pin<&mut Self>, chain: i32, bypass: bool) {
        let enabled = {
            let Some(c) = self.as_mut().rust_mut().get_mut().chain_mut(chain) else { return };
            if c.bypass == bypass {
                return;
            }
            c.bypass = bypass;
            c.enabled
        };
        self.as_mut().changed();
        if enabled {
            self.apply(chain);
        }
    }

    /// Starts metering a chain (stopping any other), or stops metering.
    fn set_meter(mut self: Pin<&mut Self>, chain: i32, on: bool) {
        let id = self.rust().chain(chain).map(|c| c.id.clone());
        let r = self.as_mut().rust_mut().get_mut();
        match id {
            Some(id) if on => {
                if r.meter.as_ref().is_none_or(|m| m.chain_id != id) {
                    r.meter = Some(meter::ChainMeter::new(&id));
                }
            }
            _ => r.meter = None,
        }
    }

    fn reset_meter(mut self: Pin<&mut Self>) {
        if let Some(m) = self.as_mut().rust_mut().get_mut().meter.as_mut() {
            m.input.reset();
            m.output.reset();
        }
    }

    /// The meter's levels as JSON, polled a few times a second while it is shown.
    fn meter_levels(mut self: Pin<&mut Self>) -> QString {
        let r = self.as_mut().rust_mut().get_mut();
        let Some(m) = r.meter.as_mut() else { return qs(r#"{"on":false}"#) };
        let Some(chain) = r.store.chains.iter().find(|c| c.id == m.chain_id).cloned() else {
            r.meter = None;
            return qs(r#"{"on":false}"#);
        };
        let running = chain.enabled && r.states.get(&chain.id).copied() == Some(State::Active);
        let mut note = String::new();
        if !running {
            m.input.recorder = None;
            m.output.recorder = None;
            note = "Start the chain to see its levels.".into();
        } else {
            let dead = |s: &mut meter::Side| s.recorder.as_mut().is_none_or(|rec| rec.ended());
            if (dead(&mut m.input) || dead(&mut m.output)) && std::time::Instant::now() >= m.next_try {
                m.next_try = std::time::Instant::now() + std::time::Duration::from_secs(2);
                if !host::has("pw-record") {
                    note = "pw-record was not found. It comes with PipeWire's tools (the pipewire-utils package on Fedora).".into();
                } else {
                    match pipewire::meter_taps(&chain) {
                        Err(e) => note = e,
                        Ok((tin, tout)) => {
                            let ch = chain.positions().len();
                            if dead(&mut m.input) {
                                m.input.recorder = if tin.node.is_empty() {
                                    None
                                } else {
                                    match meter::Recorder::start(&tin, ch, "in") {
                                        Ok(rec) => Some(rec),
                                        Err(e) => {
                                            note = e;
                                            None
                                        }
                                    }
                                };
                            }
                            if dead(&mut m.output) {
                                m.output.recorder = match tout.map(|t| meter::Recorder::start(&t, ch, "out")) {
                                    Some(Ok(rec)) => Some(rec),
                                    Some(Err(e)) => {
                                        note = e;
                                        None
                                    }
                                    None => None,
                                };
                            }
                        }
                    }
                }
            }
            if note.is_empty() && m.output.recorder.is_none() {
                note = "The chain's output isn't connected to a device yet.".into();
            }
        }
        let side = |s: &mut meter::Side| {
            let recent = s.poll();
            serde_json::json!({
                "active": s.recorder.is_some(),
                "label": s.recorder.as_ref().map(|r| r.tap.label.clone()).unwrap_or_default(),
                "recent": recent,
                "max": s.max,
                "overs": s.overs,
            })
        };
        let v = serde_json::json!({
            "on": true,
            "note": note,
            "in": side(&mut m.input),
            "out": side(&mut m.output),
        });
        qs(v.to_string())
    }

    fn make_default(mut self: Pin<&mut Self>, chain: i32) {
        let Some(c) = self.rust().chain(chain).cloned() else { return };
        match pipewire::set_default(&c.node_name()) {
            Ok(()) => self.as_mut().status(qs(format!("“{}” is now the default device.", c.name))),
            Err(e) => self.as_mut().message("Make Default", &e, ""),
        }
    }

    fn config_text(&self, chain: i32) -> QString {
        qs(self.rust().chain(chain).map(confgen::standalone).unwrap_or_default())
    }

    fn config_path(&self, chain: i32) -> QString {
        qs(self
            .rust()
            .chain(chain)
            .map(|c| pipewire::chain_conf_path(&c.id).display().to_string())
            .unwrap_or_default())
    }

    fn save_drop_in(self: Pin<&mut Self>, chain: i32, url: &QString) {
        let Some(c) = self.rust().chain(chain).cloned() else { return };
        let path = url_to_path(&url.to_string());
        match crate::model::write_atomic(Path::new(&path), confgen::drop_in(&c).as_bytes()) {
            Ok(()) => self.status(qs(format!("Saved {path}"))),
            Err(e) => self.message("Save failed", &format!("Could not write {path}: {e}"), ""),
        }
    }

    fn service_log(&self, chain: i32) -> QString {
        qs(self.rust().chain(chain).map(|c| pipewire::journal(&c.id, 200)).unwrap_or_default())
    }

    fn pipewire_lv2_missing(&self) -> bool {
        plugins::pipewire_lv2() == Some(false)
    }

    fn scan_plugins(&self, lv2: bool) -> QString {
        let (list, failed) = if lv2 { (plugins::scan_lv2(), Vec::new()) } else { plugins::scan_ladspa() };
        let note = if lv2 && self.pipewire_lv2_missing() {
            LV2_MISSING.to_string()
        } else if failed.is_empty() {
            String::new()
        } else {
            let names: Vec<&str> =
                failed.iter().map(|f| f.file.rsplit('/').next().unwrap_or(&f.file)).collect();
            let mut note = format!(
                "Could not read {} plugin {}: {}.",
                failed.len(),
                if failed.len() == 1 { "file" } else { "files" },
                names.join(", ")
            );
            if host::in_flatpak() && !host::has("analyseplugin") {
                note.push_str(
                    " Install the LADSPA SDK tools on your system (package ladspa or ladspa-sdk, which provides \
                     analyseplugin) so pwfx can read plugins that don't load inside the Flatpak.",
                );
            } else {
                note.push_str(&format!(" {}", failed[0].error));
            }
            note
        };
        qs(json!({ "plugins": list, "note": note }).to_string())
    }

    fn lv2_details(&self, uri: &QString) -> QString {
        let v = match plugins::lv2_details(&uri.to_string()) {
            Ok(info) => json!({ "ok": true, "info": info }),
            Err(e) => json!({ "ok": false, "error": e }),
        };
        qs(v.to_string())
    }

    fn plugin_defaults(&self, kind: &QString, plugin: &QString, label: &QString) -> QString {
        let (plugin, label) = (plugin.to_string(), label.to_string());
        let controls = if kind.to_string() == "lv2" {
            plugins::lv2_details(&plugin).map(|i| i.controls).unwrap_or_default()
        } else {
            plugins::ladspa_file(Path::new(&plugin))
                .unwrap_or_default()
                .into_iter()
                .find(|i| i.label == label)
                .map(|i| i.controls)
                .unwrap_or_default()
        };
        qs(serde_json::to_string(&controls).unwrap_or_else(|_| "[]".into()))
    }

    fn plugin_help(&self, lv2: bool) -> QString {
        let s = if lv2 && !plugins::lv2_available() {
            "The lv2ls and lv2info tools were not found. Install the lilv utilities (package lilv-utils or lilv) \
             to browse LV2 plugins, or enter the plugin URI and ports by hand."
                .to_string()
        } else if lv2 {
            "No LV2 plugins were found.".to_string()
        } else {
            let dirs: Vec<String> = plugins::ladspa_dirs().iter().map(|d| d.display().to_string()).collect();
            format!(
                "No LADSPA plugins were found in:\n{}\n\nSet LADSPA_PATH to add more folders.",
                if dirs.is_empty() { "(no plugin folders exist)".into() } else { dirs.join("\n") }
            )
        };
        qs(s)
    }

    fn import_eq(&self, url: &QString) -> QString {
        let path = url_to_path(&url.to_string());
        let v = match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| eq::parse_apo(&t)) {
            Ok((bands, preamp, skipped)) => json!({
                "ok": true,
                "bands": bands,
                "preamp": preamp,
                "message": if skipped > 0 { format!("Skipped filter lines with an unsupported type: {skipped}") } else { String::new() },
            }),
            Err(e) => json!({ "ok": false, "message": e }),
        };
        qs(v.to_string())
    }

    fn export_eq(mut self: Pin<&mut Self>, url: &QString, json: &QString) {
        let path = url_to_path(&url.to_string());
        let Ok(e) = serde_json::from_str::<Effect>(&json.to_string()) else { return };
        match crate::model::write_atomic(Path::new(&path), eq::to_apo(&e.bands, e.preamp).as_bytes()) {
            Ok(()) => self.status(qs(format!("Saved {path}"))),
            Err(err) => self.as_mut().message("Export failed", &format!("Could not write {path}: {err}"), ""),
        }
    }

    fn eq_response(&self, json: &QString, selected: i32, samples: i32) -> QString {
        #[derive(serde::Deserialize, Default)]
        #[serde(default)]
        struct Input {
            preamp: f64,
            bands: Vec<EqBand>,
        }
        let input: Input = serde_json::from_str(&json.to_string()).unwrap_or_default();
        let r = eq::response(&input.bands, input.preamp, selected, samples.max(16) as usize);
        let handles: Vec<serde_json::Value> = r
            .handles
            .iter()
            .map(|(f, db)| if db.is_finite() { json!({ "freq": f, "db": db }) } else { serde_json::Value::Null })
            .collect();
        qs(json!({ "total": r.total, "selected": r.selected, "handles": handles }).to_string())
    }

    fn audio_file_channels(&self, path: &QString) -> i32 {
        plugins::audio_file_channels(&host::to_sandbox(Path::new(&path.to_string()))) as i32
    }

    fn url_to_path(&self, url: &QString) -> QString {
        qs(url_to_path(&url.to_string()))
    }

    fn file_exists(&self, path: &QString) -> bool {
        host::to_sandbox(Path::new(&path.to_string())).exists()
    }

    fn open_config_dir(&self) {
        let dir = config_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = host::command("xdg-open").arg(&dir).spawn();
    }

    fn config_dir(&self) -> QString {
        qs(config_dir().display().to_string())
    }

    /// The impulse response folder as a file:// URL (created if missing).
    fn ir_dir_url(&self) -> QString {
        let dir = ir_dir();
        let _ = std::fs::create_dir_all(&dir);
        qs(format!("file://{}", dir.display()))
    }

    /// The impulse response folder's audio files: [{ name, path }].
    fn ir_files(&self) -> QString {
        let files: Vec<serde_json::Value> = crate::model::audio_files(&ir_dir())
            .into_iter()
            .map(|p| json!({ "name": p.file_name().map(|n| n.to_string_lossy().into_owned()), "path": p.display().to_string() }))
            .collect();
        qs(serde_json::Value::Array(files).to_string())
    }

    /// Copies a file into the impulse response folder: { ok, path } or { ok: false, error }.
    fn copy_ir(&self, path: &QString) -> QString {
        let src = host::to_sandbox(Path::new(&path.to_string()));
        let v = match crate::model::copy_into(&ir_dir(), &src) {
            Ok(p) => json!({ "ok": true, "path": host::to_host(&p).display().to_string() }),
            Err(e) => json!({ "ok": false, "error": format!("Could not copy {}: {e}", path.to_string()) }),
        };
        qs(v.to_string())
    }

    fn effect_presets(&self, chain: i32, effect: i32) -> QString {
        let e = self.rust().chain(chain).and_then(|c| idx(effect).and_then(|i| c.effects.get(i)));
        let list = e.map(|e| presets::list_effect(&presets::base_dir(), e)).unwrap_or_default();
        qs(serde_json::to_string(&list).unwrap_or_else(|_| "[]".into()))
    }

    fn save_effect_preset(self: Pin<&mut Self>, chain: i32, effect: i32, name: &QString) -> bool {
        let e = self.rust().chain(chain).and_then(|c| idx(effect).and_then(|i| c.effects.get(i))).cloned();
        let Some(e) = e else { return false };
        match presets::save_effect(&presets::base_dir(), &e, &name.to_string()) {
            Ok(_) => {
                self.status(qs(format!("Saved preset “{}”", name.to_string().trim())));
                true
            }
            Err(err) => {
                self.message("Save preset", &err, "");
                false
            }
        }
    }

    fn load_effect_preset(mut self: Pin<&mut Self>, chain: i32, effect: i32, file: &QString) -> bool {
        let e = self.rust().chain(chain).and_then(|c| idx(effect).and_then(|i| c.effects.get(i))).cloned();
        let Some(current) = e else { return false };
        match presets::load_effect(&presets::base_dir(), &file.to_string(), &current) {
            Ok(new) => {
                if let Some(e) = self.as_mut().rust_mut().get_mut().effect_mut(chain, effect) {
                    *e = new;
                }
                self.changed();
                true
            }
            Err(err) => {
                self.message("Load preset", &err, "");
                false
            }
        }
    }

    fn chain_presets(&self) -> QString {
        qs(serde_json::to_string(&presets::list_chain(&presets::base_dir())).unwrap_or_else(|_| "[]".into()))
    }

    fn save_chain_preset(self: Pin<&mut Self>, chain: i32, name: &QString) -> bool {
        let Some(effects) = self.rust().chain(chain).map(|c| c.effects.clone()) else { return false };
        match presets::save_chain(&presets::base_dir(), &effects, &name.to_string()) {
            Ok(_) => {
                self.status(qs(format!("Saved preset “{}”", name.to_string().trim())));
                true
            }
            Err(err) => {
                self.message("Save preset", &err, "");
                false
            }
        }
    }

    /// Replaces the effects of a chain; its name, device and on/off state stay.
    fn load_chain_preset(mut self: Pin<&mut Self>, chain: i32, file: &QString) -> bool {
        match presets::load_chain(&presets::base_dir(), &file.to_string()) {
            Ok(effects) => {
                if let Some(c) = self.as_mut().rust_mut().get_mut().chain_mut(chain) {
                    c.effects = effects;
                }
                self.changed();
                true
            }
            Err(err) => {
                self.message("Load preset", &err, "");
                false
            }
        }
    }

    fn delete_preset(self: Pin<&mut Self>, file: &QString) -> bool {
        match presets::delete(&presets::base_dir(), &file.to_string()) {
            Ok(()) => true,
            Err(err) => {
                self.message("Delete preset", &err, "");
                false
            }
        }
    }

    fn import_chain_presets(self: Pin<&mut Self>, url: &QString) -> bool {
        let path = url_to_path(&url.to_string());
        match presets::import_chains(&presets::base_dir(), Path::new(&path)) {
            Ok(names) => {
                let list = names.iter().map(|n| format!("“{n}”")).collect::<Vec<_>>().join(", ");
                self.status(qs(format!("Imported {list}")));
                true
            }
            Err(err) => {
                self.message("Import chains", &err, "");
                false
            }
        }
    }

    fn export_chain_preset(self: Pin<&mut Self>, file: &QString, url: &QString) {
        let path = url_to_path(&url.to_string());
        match presets::export_chain(&presets::base_dir(), &file.to_string(), Path::new(&path)) {
            Ok(()) => self.status(qs(format!("Exported to {path}"))),
            Err(err) => self.message("Export chain", &err, ""),
        }
    }

    fn calibration_noise(mut self: Pin<&mut Self>, chain: i32, level: f64) -> QString {
        self.as_mut().rust_mut().get_mut().noise = None;
        if level == 0.0 {
            return QString::default();
        }
        let Some(c) = self.rust().chain(chain).cloned() else { return QString::default() };
        match crate::calibrate::Noise::start(&c, level) {
            Ok(n) => {
                let device = n.device.clone();
                self.as_mut().rust_mut().get_mut().noise = Some(n);
                self.status(qs(format!("Playing calibration noise to {device}")));
                QString::default()
            }
            Err(e) => qs(e),
        }
    }

    fn calibration_playing(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().rust_mut().get_mut().noise.as_mut().is_some_and(|n| n.playing())
    }

    fn calibration_reading(&self, level: f64) -> f64 {
        crate::calibrate::reading(level)
    }

    fn cap_levels(&self, json: &QString) -> QString {
        let Ok(e) = serde_json::from_str::<Effect>(&json.to_string()) else { return qs("null") };
        let (target, threshold) = confgen::cap_levels(&e);
        qs(json!({ "target": target, "threshold": threshold }).to_string())
    }

    fn open_ir_dir(&self) {
        let dir = ir_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = host::command("xdg-open").arg(&dir).spawn();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn urls() {
        assert_eq!(super::url_to_path("file:///home/me/My%20IR.wav"), "/home/me/My IR.wav");
        assert_eq!(super::url_to_path("/plain/path"), "/plain/path");
        assert_eq!(super::url_to_path("file:///a%2"), "/a%2");
    }
}
