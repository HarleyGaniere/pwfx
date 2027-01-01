//! Talks to PipeWire (pw-dump, wpctl) and systemd (one user service per chain).

use crate::confgen;
use crate::host;
use crate::model::{config_dir, write_atomic, xdg_config_home, Chain};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub name: String,
    pub description: String,
    pub is_sink: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Inactive,
    Activating,
    Active,
    Failed,
    Unknown,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Inactive => "inactive",
            State::Activating => "activating",
            State::Active => "active",
            State::Failed => "failed",
            State::Unknown => "unknown",
        }
    }
}

struct Output {
    ok: bool,
    stdout: String,
    stderr: String,
}

fn run(program: &str, args: &[&str]) -> Output {
    match host::command(program).args(args).output() {
        Ok(o) => {
            let stderr = String::from_utf8_lossy(&o.stderr).trim().to_string();
            Output {
                ok: o.status.success(),
                stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
                stderr: if stderr.is_empty() && !o.status.success() {
                    format!("{program} {} failed ({})", args.join(" "), o.status)
                } else {
                    stderr
                },
            }
        }
        Err(e) => Output { ok: false, stdout: String::new(), stderr: format!("Could not run {program}: {e}") },
    }
}

fn systemctl(args: &[&str]) -> Result<String, String> {
    let mut full = vec!["--user"];
    full.extend_from_slice(args);
    let o = run("systemctl", &full);
    if o.ok {
        Ok(o.stdout)
    } else {
        Err(o.stderr)
    }
}

fn pw_dump() -> Result<Vec<Value>, String> {
    let o = run("pw-dump", &[]);
    if !o.ok {
        return Err(o.stderr);
    }
    serde_json::from_str::<Vec<Value>>(&o.stdout).map_err(|e| format!("Could not read pw-dump output: {e}"))
}

fn node_props(o: &Value) -> Option<&serde_json::Map<String, Value>> {
    if o.get("type")?.as_str()? != "PipeWire:Interface:Node" {
        return None;
    }
    o.get("info")?.get("props")?.as_object()
}

fn prop<'a>(p: &'a serde_json::Map<String, Value>, key: &str) -> &'a str {
    p.get(key).and_then(Value::as_str).unwrap_or("")
}

/// Audio sinks and sources, excluding the ones created by this program.
/// What to call a device in the interface. Loopback and filter nodes made
/// without a description get one like "loopback-1234-5", which changes every
/// boot, so those show their node name. Otherwise show the description, with
/// the node name when it differs, so similar devices can be told apart.
fn device_label(name: &str, description: &str, nick: &str) -> String {
    let generic = |d: &str| {
        d.is_empty()
            || ["loopback-", "filter-chain-"].iter().any(|p| {
                d.strip_prefix(p).is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit() || c == '-'))
            })
    };
    let desc = if !generic(description) { description } else if !generic(nick) { nick } else { "" };
    if desc.is_empty() || desc == name {
        name.to_string()
    } else {
        format!("{desc} ({name})")
    }
}

pub fn devices() -> Result<Vec<Device>, String> {
    let mut list = Vec::new();
    for o in pw_dump()? {
        let Some(p) = node_props(&o) else { continue };
        let class = prop(p, "media.class");
        let is_sink = class == "Audio/Sink";
        if !is_sink && class != "Audio/Source" && class != "Audio/Source/Virtual" {
            continue;
        }
        let name = prop(p, "node.name").to_string();
        if name.starts_with("pwfx.") {
            continue;
        }
        let description = device_label(&name, prop(p, "node.description"), prop(p, "node.nick"));
        list.push(Device { name, description, is_sink });
    }
    list.sort_by_key(|d| d.description.to_lowercase());
    Ok(list)
}

/// Makes the node with this node.name the default sink or source.
pub fn set_default(node_name: &str) -> Result<(), String> {
    for o in pw_dump()? {
        let Some(p) = node_props(&o) else { continue };
        if prop(p, "node.name") != node_name {
            continue;
        }
        let mut err = String::new();
        if host::has("wpctl") {
            let id = o.get("id").and_then(Value::as_i64).unwrap_or(-1).to_string();
            let r = run("wpctl", &["set-default", &id]);
            if r.ok {
                return Ok(());
            }
            err = r.stderr;
        }
        if host::has("pactl") {
            let cmd = if prop(p, "media.class") == "Audio/Sink" { "set-default-sink" } else { "set-default-source" };
            let r = run("pactl", &[cmd, node_name]);
            if r.ok {
                return Ok(());
            }
            err = r.stderr;
        }
        return Err(if err.is_empty() { "Neither wpctl nor pactl is installed.".into() } else { err });
    }
    Err(format!("{node_name} is not running. Activate the chain first."))
}

pub fn chain_conf_path(id: &str) -> PathBuf {
    config_dir().join("chains").join(format!("{id}.conf"))
}

fn unit_path() -> PathBuf {
    xdg_config_home().join("systemd/user/pwfx@.service")
}

fn unit_name(id: &str) -> String {
    format!("pwfx@{id}.service")
}

pub fn systemd_available() -> bool {
    host::has("systemctl")
}

fn unit_text() -> String {
    let pw = host::which("pipewire").unwrap_or_else(|| PathBuf::from("/usr/bin/pipewire"));
    // systemd treats % as a specifier, so escape it in paths.
    let esc = |p: &Path| p.to_string_lossy().replace('%', "%%");
    format!(
        "# Installed by pwfx\n\
         [Unit]\n\
         Description=PipeWire effect chain %i\n\
         After=pipewire.service pipewire-session-manager.service\n\
         BindsTo=pipewire.service\n\
         \n\
         [Service]\n\
         Type=simple\n\
         ExecStart=\"{}\" -c \"{}/%i.conf\"\n\
         Restart=on-failure\n\
         RestartSec=2\n\
         Slice=session.slice\n\
         \n\
         [Install]\n\
         WantedBy=pipewire.service\n",
        esc(&pw),
        esc(&config_dir().join("chains"))
    )
}

fn ensure_unit() -> Result<(), String> {
    let text = unit_text();
    if std::fs::read_to_string(unit_path()).ok().as_deref() == Some(text.as_str()) {
        return Ok(());
    }
    write_atomic(&unit_path(), text.as_bytes()).map_err(|e| format!("Could not write {}: {e}", unit_path().display()))?;
    if let Err(e) = systemctl(&["daemon-reload"]) {
        // Remove it so the next attempt writes it again and retries the reload.
        let _ = std::fs::remove_file(unit_path());
        return Err(e);
    }
    Ok(())
}

/// Writes the chain's config, then starts or stops its service.
pub use confgen::Form;

/// What a chain's process was last started or updated with.
#[derive(Clone, Debug)]
pub struct Running {
    pub chain: Chain,
    pub form: Form,
}

fn write_conf(chain: &Chain, form: Form) -> Result<(), String> {
    let path = chain_conf_path(&chain.id);
    write_atomic(&path, confgen::standalone_in(chain, form).as_bytes())
        .map_err(|e| format!("Could not write {}: {e}", path.display()))
}

/// How a chain's changes reached PipeWire.
#[derive(Debug, PartialEq)]
pub enum Applied {
    /// Control values were changed in the running chain, without a restart.
    Live,
    Restarted,
    Stopped,
}

/// Applies `chain` and returns how, and the form it now runs in. When
/// `running` is active and has the same layout, only the changed control
/// values are sent, so audio keeps playing. Anything else (new or removed
/// effects, a different filter type, a new impulse response, ...) restarts
/// the chain, in the full form so that turning things off stays live.
pub fn update(running: Option<&Running>, chain: &Chain, active: bool) -> Result<(Applied, Form), String> {
    if let (true, true, Some(r)) = (active, chain.enabled, running) {
        if let Some(values) = confgen::changed_controls(&r.chain, chain, r.form) {
            // Retry once: right after a restart the chain may not be ready yet.
            let sent = set_controls(chain, &values).is_ok() || {
                std::thread::sleep(std::time::Duration::from_millis(400));
                set_controls(chain, &values).is_ok()
            };
            if sent {
                write_conf(chain, r.form)?;
                return Ok((Applied::Live, r.form));
            }
        }
    }
    apply(chain, Form::Full)?;
    Ok((if chain.enabled { Applied::Restarted } else { Applied::Stopped }, Form::Full))
}

/// Restarts the chain without its bypassed effects and bands. Only done
/// while nothing is connected to it, so the restart can't be heard and no
/// app gets moved to another device.
pub fn compact(chain: &Chain) -> Result<(), String> {
    apply(chain, Form::Compact)
}

/// Whether the chain can be restarted unheard and without moving any app:
/// no audio is running through it, and no app is connected to it whose stream
/// PipeWire would move elsewhere while it restarts (an app playing into an
/// output chain, or recording from an input chain). Streams marked
/// node.dont-reconnect, such as those of a combine-stream sink, don't count:
/// they are recreated when the chain is back. None if PipeWire can't be asked.
pub fn is_quiet(chain: &Chain) -> Option<bool> {
    quiet_in(&pw_dump().ok()?, chain)
}

fn quiet_in(dump: &[Value], chain: &Chain) -> Option<bool> {
    let name = chain.node_name();
    let node = dump.iter().find(|o| node_props(o).is_some_and(|p| prop(p, "node.name") == name))?;
    let id = node.get("id")?.as_i64()?;
    if node.get("info").and_then(|i| i.get("state")).and_then(Value::as_str) == Some("running") {
        return Some(false);
    }
    let stays_put = |node_id: i64| {
        dump.iter().any(|o| {
            o.get("id").and_then(Value::as_i64) == Some(node_id)
                && node_props(o).and_then(|p| p.get("node.dont-reconnect")).is_some_and(|v| {
                    v.as_bool() == Some(true) || v.as_str() == Some("true")
                })
        })
    };
    // Apps play into an output chain's sink and record from an input chain's
    // source. Links the other way (level meters on a monitor) don't count.
    let (side, other) = if chain.is_output() {
        ("input-node-id", "output-node-id")
    } else {
        ("output-node-id", "input-node-id")
    };
    let movable = dump.iter().any(|o| {
        let Some(info) = o.get("info") else { return false };
        o.get("type").and_then(Value::as_str) == Some("PipeWire:Interface:Link")
            && info.get(side).and_then(Value::as_i64) == Some(id)
            && !info.get(other).and_then(Value::as_i64).is_some_and(stays_put)
    });
    Some(!movable)
}

/// Where a level meter records from: a node, and whether to record the
/// monitor of a sink rather than the node itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Tap {
    pub node: String,
    pub label: String,
    pub monitor: bool,
}

/// Where to meter a running chain: what goes in, and what reaches the device.
/// For an output chain: its own sink, and the sink its output plays to. For
/// an input chain: the source it records from, and its own source.
pub fn meter_taps(chain: &Chain) -> Result<(Tap, Option<Tap>), String> {
    Ok(taps_in(&pw_dump()?, chain))
}

fn taps_in(dump: &[Value], chain: &Chain) -> (Tap, Option<Tap>) {
    let name = chain.node_name();
    let node_id = |n: &str| {
        dump.iter().find(|o| node_props(o).is_some_and(|p| prop(p, "node.name") == n)).and_then(|o| o.get("id")?.as_i64())
    };
    let node_by_id = |id: i64| dump.iter().find(|o| o.get("id").and_then(Value::as_i64) == Some(id)).and_then(node_props);
    let label = |p: &serde_json::Map<String, Value>| device_label(prop(p, "node.name"), prop(p, "node.description"), prop(p, "node.nick"));
    // The node linked to the chain's stream, on the far side of the link.
    let linked = |stream: &str, near: &str, far: &str| -> Option<Tap> {
        let id = node_id(stream)?;
        dump.iter().find_map(|o| {
            let info = o.get("info")?;
            if o.get("type").and_then(Value::as_str) != Some("PipeWire:Interface:Link") || info.get(near)?.as_i64()? != id {
                return None;
            }
            let p = node_by_id(info.get(far)?.as_i64()?)?;
            Some(Tap {
                node: prop(p, "node.name").to_string(),
                label: label(p),
                monitor: prop(p, "media.class") == "Audio/Sink",
            })
        })
    };
    let own = Tap { node: name.clone(), label: chain.name.clone(), monitor: chain.is_output() };
    if chain.is_output() {
        (own, linked(&format!("{name}.output"), "output-node-id", "input-node-id"))
    } else {
        match linked(&format!("{name}.input"), "input-node-id", "output-node-id") {
            Some(src) => (src, Some(own)),
            // Nothing to record from: meter the chain's own source twice is
            // pointless, so the input side stays empty.
            None => (Tap { node: String::new(), label: String::new(), monitor: false }, Some(own)),
        }
    }
}

/// Changes control values of the running chain with `pw-cli set-param`.
fn set_controls(chain: &Chain, values: &[(String, f64)]) -> Result<(), String> {
    if values.is_empty() {
        return Ok(());
    }
    let param = confgen::props_param(values);
    let o = run("pw-cli", &["set-param", &chain.node_name(), "Props", &param]);
    // pw-cli exits 0 even when it fails, and reports errors on stdout.
    if !o.ok || o.stdout.contains("Error:") || o.stderr.contains("Error:") {
        let msg = format!("{}\n{}", o.stdout, o.stderr).trim().to_string();
        return Err(if msg.is_empty() { "pw-cli failed".into() } else { msg });
    }
    Ok(())
}

pub fn apply(chain: &Chain, form: Form) -> Result<(), String> {
    write_conf(chain, form)?;
    let path = chain_conf_path(&chain.id);
    if !systemd_available() {
        return Err(format!(
            "systemctl was not found. The configuration was written to {} but could not be started.",
            path.display()
        ));
    }
    ensure_unit()?;
    if !chain.enabled {
        return stop(chain);
    }
    let unit = unit_name(&chain.id);
    systemctl(&["enable", &unit])?;
    systemctl(&["restart", &unit])?;
    Ok(())
}

pub fn stop(chain: &Chain) -> Result<(), String> {
    if !systemd_available() {
        return Ok(());
    }
    systemctl(&["disable", "--now", &unit_name(&chain.id)]).map(|_| ())
}

pub fn remove(chain: &Chain) -> Result<(), String> {
    let r = stop(chain);
    let _ = std::fs::remove_file(chain_conf_path(&chain.id));
    r
}

/// True when the config on disk differs from what the chain would generate.
pub fn is_dirty(chain: &Chain) -> bool {
    running_form(chain).is_none()
}

/// The form of the config on disk, if it was generated from `chain`.
pub fn running_form(chain: &Chain) -> Option<Form> {
    let text = std::fs::read_to_string(chain_conf_path(&chain.id)).ok()?;
    [Form::Full, Form::Compact].into_iter().find(|f| text == confgen::standalone_in(chain, *f))
}

pub fn states(ids: &[String]) -> HashMap<String, State> {
    let mut out = HashMap::new();
    if ids.is_empty() || !systemd_available() {
        return out;
    }
    let mut args = vec!["--user".to_string(), "is-active".to_string()];
    args.extend(ids.iter().map(|i| unit_name(i)));
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    // is-active exits non-zero when any unit is inactive, so read stdout regardless.
    let o = run("systemctl", &refs);
    let lines: Vec<&str> = o.stdout.lines().collect();
    for (i, id) in ids.iter().enumerate() {
        let st = match lines.get(i).map(|s| s.trim()) {
            Some("active") => State::Active,
            Some("activating") | Some("reloading") => State::Activating,
            Some("failed") => State::Failed,
            Some("inactive") | Some("deactivating") => State::Inactive,
            _ => State::Unknown,
        };
        out.insert(id.clone(), st);
    }
    out
}

pub fn journal(id: &str, lines: usize) -> String {
    let n = lines.to_string();
    let unit = unit_name(id);
    let o = run("journalctl", &["--user", "-u", &unit, "-n", &n, "--no-pager", "-o", "short"]);
    if o.stdout.trim().is_empty() {
        o.stderr
    } else {
        o.stdout
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn meter_taps_follow_links() {
        let dump: Vec<Value> = serde_json::from_str(r#"[
          {"id": 40, "type": "PipeWire:Interface:Node", "info": {"props": {"node.name": "pwfx.hp", "media.class": "Audio/Sink"}}},
          {"id": 41, "type": "PipeWire:Interface:Node", "info": {"props": {"node.name": "pwfx.hp.output", "media.class": "Stream/Output/Audio"}}},
          {"id": 50, "type": "PipeWire:Interface:Node", "info": {"props": {"node.name": "scarlett_headphones", "node.description": "Headphone 1 Out", "media.class": "Audio/Sink"}}},
          {"id": 60, "type": "PipeWire:Interface:Link", "info": {"output-node-id": 41, "input-node-id": 50}}
        ]"#).unwrap();
        let c = Chain { id: "hp".into(), name: "Headphones".into(), ..Default::default() };
        let (i, o) = taps_in(&dump, &c);
        assert_eq!(i, Tap { node: "pwfx.hp".into(), label: "Headphones".into(), monitor: true });
        let o = o.unwrap();
        assert_eq!((o.node.as_str(), o.monitor), ("scarlett_headphones", true));
        assert!(o.label.starts_with("Headphone 1 Out"));
        // Not linked yet: no output tap.
        assert_eq!(taps_in(&dump[..3], &c).1, None);
    }

    use super::*;

    #[test]
    fn quiet_chains() {
        let dump: Vec<Value> = serde_json::from_str(
            r#"[
            {"id": 31, "type": "PipeWire:Interface:Node", "info": {"state": "idle", "props": {"node.name": "pwfx.hp"}}},
            {"id": 40, "type": "PipeWire:Interface:Node", "info": {"state": "suspended", "props": {"node.name": "pwfx.mic"}}},
            {"id": 50, "type": "PipeWire:Interface:Node", "info": {"state": "idle", "props": {"node.name": "firefox"}}},
            {"id": 60, "type": "PipeWire:Interface:Node", "info": {"state": "idle",
                "props": {"node.name": "scarlett_combined.output.1", "node.dont-reconnect": true}}},
            {"id": 90, "type": "PipeWire:Interface:Link", "info": {"output-node-id": 31, "input-node-id": 77}},
            {"id": 91, "type": "PipeWire:Interface:Link", "info": {"output-node-id": 50, "input-node-id": 40}},
            {"id": 94, "type": "PipeWire:Interface:Link", "info": {"output-node-id": 60, "input-node-id": 31}}
        ]"#,
        )
        .unwrap();
        let hp = Chain { id: "hp".into(), direction: "output".into(), ..Default::default() };
        let mic = Chain { id: "mic".into(), direction: "input".into(), ..Default::default() };
        // Fed only by a combine-stream (and watched by a level meter), not playing.
        assert_eq!(quiet_in(&dump, &hp), Some(true));
        // Something links into the source's node, but that isn't recording from it.
        assert_eq!(quiet_in(&dump, &mic), Some(true));

        // Audio running through the chain, even from a combine-stream: not quiet.
        let mut running = dump.clone();
        running[0]["info"]["state"] = "running".into();
        assert_eq!(quiet_in(&running, &hp), Some(false));

        // A paused app is still connected: it would be moved, so not quiet.
        let mut apps = dump.clone();
        apps.push(serde_json::json!({"id": 92, "type": "PipeWire:Interface:Link", "info": {"output-node-id": 50, "input-node-id": 31}}));
        apps.push(serde_json::json!({"id": 93, "type": "PipeWire:Interface:Link", "info": {"output-node-id": 40, "input-node-id": 50}}));
        assert_eq!(quiet_in(&apps, &hp), Some(false));
        assert_eq!(quiet_in(&apps, &mic), Some(false));

        // dont-reconnect given as a string counts too.
        let mut s = dump.clone();
        s[3]["info"]["props"]["node.dont-reconnect"] = "true".into();
        assert_eq!(quiet_in(&s, &hp), Some(true));

        let gone = Chain { id: "gone".into(), ..Default::default() };
        assert_eq!(quiet_in(&dump, &gone), None);
    }

    #[test]
    fn device_labels() {
        assert_eq!(device_label("scarlett_headphones", "loopback-13819-6", ""), "scarlett_headphones");
        assert_eq!(device_label("scarlett_mic1", "Mic 1", ""), "Mic 1 (scarlett_mic1)");
        assert_eq!(device_label("x", "", "Nick"), "Nick (x)");
        assert_eq!(device_label("x", "x", ""), "x");
        assert_eq!(device_label("eq", "filter-chain-200-31", ""), "eq");
        assert_eq!(device_label("lb", "loopback-guitar", ""), "loopback-guitar (lb)");
    }
}
