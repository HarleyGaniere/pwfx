//! Finds LADSPA and LV2 plugins and reads their ports.

use crate::host;
use crate::model::ControlPort;
use serde::Serialize;
use std::collections::HashSet;
use std::ffi::{c_char, c_int, c_ulong, CStr};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct PluginInfo {
    pub lv2: bool,
    /// LADSPA library path or LV2 URI.
    pub plugin: String,
    pub label: String,
    pub name: String,
    pub maker: String,
    pub audio_in: Vec<String>,
    pub audio_out: Vec<String>,
    pub controls: Vec<ControlPort>,
    pub details_loaded: bool,
}

// ---------------------------------------------------------------- LADSPA
//
// The LADSPA ABI (ladspa.h, SDK v1.1). Only the leading fields of the
// descriptor are declared; the rest are never accessed.

#[repr(C)]
struct LadspaPortRangeHint {
    hint: c_int,
    lower: f32,
    upper: f32,
}

#[repr(C)]
struct LadspaDescriptor {
    unique_id: c_ulong,
    label: *const c_char,
    properties: c_int,
    name: *const c_char,
    maker: *const c_char,
    copyright: *const c_char,
    port_count: c_ulong,
    port_descriptors: *const c_int,
    port_names: *const *const c_char,
    port_range_hints: *const LadspaPortRangeHint,
}

type DescriptorFn = unsafe extern "C" fn(c_ulong) -> *const LadspaDescriptor;

const PORT_INPUT: c_int = 0x1;
const PORT_OUTPUT: c_int = 0x2;
const PORT_CONTROL: c_int = 0x4;
const PORT_AUDIO: c_int = 0x8;

const HINT_BOUNDED_BELOW: c_int = 0x1;
const HINT_BOUNDED_ABOVE: c_int = 0x2;
const HINT_TOGGLED: c_int = 0x4;
const HINT_SAMPLE_RATE: c_int = 0x8;
const HINT_LOGARITHMIC: c_int = 0x10;
const HINT_INTEGER: c_int = 0x20;
const HINT_DEFAULT_MASK: c_int = 0x3C0;

const RATE: f64 = 48000.0;

fn ladspa_default(hint: c_int, lo: f64, hi: f64) -> f64 {
    let log = hint & HINT_LOGARITHMIC != 0 && lo > 0.0 && hi > 0.0;
    let mix = |w_lo: f64| {
        if log {
            (lo.ln() * w_lo + hi.ln() * (1.0 - w_lo)).exp()
        } else {
            lo * w_lo + hi * (1.0 - w_lo)
        }
    };
    match hint & HINT_DEFAULT_MASK {
        0x40 => lo,
        0x80 => mix(0.75),
        0xC0 => mix(0.5),
        0x100 => mix(0.25),
        0x140 => hi,
        0x200 => 0.0,
        0x240 => 1.0,
        0x280 => 100.0,
        0x2C0 => 440.0,
        _ => {
            let below = hint & HINT_BOUNDED_BELOW != 0;
            let above = hint & HINT_BOUNDED_ABOVE != 0;
            match (below, above) {
                (true, true) => 0f64.clamp(lo, hi),
                (true, false) => lo.max(0.0),
                (false, true) => hi.min(0.0),
                _ => 0.0,
            }
        }
    }
}

unsafe fn cstr(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

pub fn ladspa_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(env) = std::env::var_os("LADSPA_PATH").filter(|_| !host::in_flatpak()) {
        dirs.extend(std::env::split_paths(&env));
    }
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(Path::new(&home).join(".ladspa"));
    }
    for d in [
        "/usr/local/lib/ladspa",
        "/usr/local/lib64/ladspa",
        "/usr/lib/ladspa",
        "/usr/lib64/ladspa",
        "/usr/lib/x86_64-linux-gnu/ladspa",
        "/usr/lib/aarch64-linux-gnu/ladspa",
    ] {
        dirs.push(host::to_sandbox(Path::new(d)));
    }
    let mut seen = HashSet::new();
    dirs.into_iter()
        .filter(|d| d.canonicalize().map(|c| seen.insert(c)).unwrap_or(false))
        .collect()
}

/// Reads every plugin in one LADSPA library, given by its host path.
///
/// The library is loaded into this process. In the Flatpak that can fail for
/// libraries built against newer system libraries than the sandbox has; PipeWire
/// runs them on the host, so their details are then read there with
/// `analyseplugin` (from the LADSPA SDK).
pub fn ladspa_file(host_file: &Path) -> Result<Vec<PluginInfo>, String> {
    let use_host = host::in_flatpak() && host::has("analyseplugin");
    let mut list = ladspa_read(&host::to_sandbox(host_file), &host::to_host(host_file), use_host)?;
    let plugin = host::to_host(host_file).to_string_lossy().into_owned();
    for info in &mut list {
        info.plugin = plugin.clone();
    }
    Ok(list)
}

fn ladspa_load(path: &Path) -> Result<Vec<PluginInfo>, String> {
    let mut list = Vec::new();
    // SAFETY: loading a plugin library runs its initialisers; that is the
    // point of LADSPA hosting. The library is never unloaded (some plugins
    // crash on dlclose), so the descriptor pointers stay valid.
    unsafe {
        let lib = libloading::Library::new(path).map_err(|e| e.to_string())?;
        let func: DescriptorFn = *lib
            .get::<DescriptorFn>(b"ladspa_descriptor\0")
            .map_err(|_| format!("{} is not a LADSPA plugin library", path.display()))?;
        std::mem::forget(lib);

        for i in 0.. {
            let d = func(i);
            if d.is_null() {
                break;
            }
            let d = &*d;
            let mut info = PluginInfo {
                plugin: path.to_string_lossy().into_owned(),
                label: cstr(d.label),
                name: cstr(d.name),
                maker: cstr(d.maker),
                details_loaded: true,
                ..Default::default()
            };
            for p in 0..d.port_count as usize {
                let pd = *d.port_descriptors.add(p);
                let name = cstr(*d.port_names.add(p));
                if pd & PORT_AUDIO != 0 {
                    if pd & PORT_INPUT != 0 {
                        info.audio_in.push(name);
                    } else if pd & PORT_OUTPUT != 0 {
                        info.audio_out.push(name);
                    }
                } else if pd & PORT_CONTROL != 0 && pd & PORT_INPUT != 0 {
                    let h = &*d.port_range_hints.add(p);
                    let mult = if h.hint & HINT_SAMPLE_RATE != 0 { RATE } else { 1.0 };
                    let below = h.hint & HINT_BOUNDED_BELOW != 0;
                    let above = h.hint & HINT_BOUNDED_ABOVE != 0;
                    let mut c = ControlPort {
                        name,
                        toggled: h.hint & HINT_TOGGLED != 0,
                        integer: h.hint & HINT_INTEGER != 0,
                        min: if below { h.lower as f64 * mult } else { -1e6 },
                        max: if above { h.upper as f64 * mult } else { 1e6 },
                        has_range: below && above,
                        value: 0.0,
                    };
                    c.value = ladspa_default(h.hint, c.min, c.max);
                    if c.toggled {
                        c.min = 0.0;
                        c.max = 1.0;
                        c.has_range = true;
                    }
                    info.controls.push(c);
                }
            }
            list.push(info);
        }
    }
    Ok(list)
}

/// Loads `sandbox_file`; if that fails and `use_host` is set, reads
/// `host_file` with the host's `analyseplugin` instead.
fn ladspa_read(sandbox_file: &Path, host_file: &Path, use_host: bool) -> Result<Vec<PluginInfo>, String> {
    let e = match ladspa_load(sandbox_file) {
        Ok(list) => return Ok(list),
        Err(e) => e,
    };
    if !use_host {
        return Err(e);
    }
    let o = host::command("analyseplugin").arg(host_file).output().map_err(|_| e.clone())?;
    let list = parse_analyseplugin(&String::from_utf8_lossy(&o.stdout));
    if list.is_empty() {
        return Err(e);
    }
    Ok(list)
}

/// Parses the output of the LADSPA SDK's `analyseplugin` for one library.
pub fn parse_analyseplugin(text: &str) -> Vec<PluginInfo> {
    fn quoted(s: &str) -> String {
        let s = s.trim();
        s.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(s).to_string()
    }
    // A bound: a number, a number times the sample rate, or "..." for none.
    fn bound(s: &str) -> Option<f64> {
        let s = s.trim();
        match s.strip_suffix("*srate") {
            Some(n) => n.parse::<f64>().ok().map(|v| v * RATE),
            None => s.parse().ok(),
        }
    }
    let mut list: Vec<PluginInfo> = Vec::new();
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("Plugin Name:") {
            list.push(PluginInfo { name: quoted(v), details_loaded: true, ..Default::default() });
            continue;
        }
        let Some(info) = list.last_mut() else { continue };
        if let Some(v) = line.strip_prefix("Plugin Label:") {
            info.label = quoted(v);
        } else if let Some(v) = line.strip_prefix("Maker:") {
            info.maker = quoted(v);
        } else if line.starts_with('\t') || line.starts_with("Ports:") {
            let port = line.strip_prefix("Ports:").unwrap_or(line).trim_start();
            let Some(rest) = port.strip_prefix('"') else { continue };
            let Some(end) = rest.rfind('"') else { continue };
            let name = rest[..end].to_string();
            let parts: Vec<&str> = rest[end + 1..].split(',').map(str::trim).collect();
            let input = parts.first().is_some_and(|p| *p == "input");
            let output = parts.first().is_some_and(|p| *p == "output");
            let kind = parts.get(1).copied().unwrap_or("");
            if kind == "audio" {
                if input {
                    info.audio_in.push(name);
                } else if output {
                    info.audio_out.push(name);
                }
                continue;
            }
            if kind != "control" || !input {
                continue;
            }
            let mut c = ControlPort { name, min: -1e6, max: 1e6, ..Default::default() };
            let (mut below, mut above) = (false, false);
            let mut default: Option<&str> = None;
            let mut log = false;
            for p in &parts[2..] {
                if p.contains("TOGGLED") || *p == "toggled" {
                    c.toggled = true;
                } else if *p == "integer" {
                    c.integer = true;
                } else if *p == "logarithmic" {
                    log = true;
                } else if let Some(d) = p.strip_prefix("default ") {
                    default = Some(d);
                } else if let Some((lo, hi)) = p.split_once(" to ") {
                    if let Some(v) = bound(lo) {
                        c.min = v;
                        below = true;
                    }
                    if let Some(v) = bound(hi) {
                        c.max = v;
                        above = true;
                    }
                }
            }
            c.has_range = below && above;
            let hint = |code: c_int| {
                code | if below { HINT_BOUNDED_BELOW } else { 0 }
                    | if above { HINT_BOUNDED_ABOVE } else { 0 }
                    | if log { HINT_LOGARITHMIC } else { 0 }
            };
            // Older SDKs print the default's name, newer ones its value.
            c.value = match default {
                Some("minimum") => ladspa_default(hint(0x40), c.min, c.max),
                Some("low") => ladspa_default(hint(0x80), c.min, c.max),
                Some("middle") => ladspa_default(hint(0xC0), c.min, c.max),
                Some("high") => ladspa_default(hint(0x100), c.min, c.max),
                Some("maximum") => ladspa_default(hint(0x140), c.min, c.max),
                Some(d) => bound(d).unwrap_or_else(|| ladspa_default(hint(0), c.min, c.max)),
                None => ladspa_default(hint(0), c.min, c.max),
            };
            if c.toggled {
                c.min = 0.0;
                c.max = 1.0;
                c.has_range = true;
            }
            info.controls.push(c);
        }
    }
    list.retain(|i| !i.label.is_empty());
    list
}

/// A plugin library that could not be read, and why.
#[derive(Serialize, Clone, Debug)]
pub struct ScanError {
    pub file: String,
    pub error: String,
}

pub fn scan_ladspa() -> (Vec<PluginInfo>, Vec<ScanError>) {
    let mut all = Vec::new();
    let mut errors = Vec::new();
    for dir in ladspa_dirs() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "so"))
            .collect();
        files.sort();
        for f in files {
            match ladspa_file(&f) {
                Ok(list) => all.extend(list),
                Err(error) => errors.push(ScanError { file: host::to_host(&f).display().to_string(), error }),
            }
        }
    }
    (all, errors)
}

/// Whether PipeWire on the host can load LV2 plugins in a filter chain. Its
/// LV2 support is a separate library, often packaged on its own: in PipeWire
/// 1.4 and later spa-0.2/filter-graph/libspa-filter-graph-plugin-lv2.so,
/// before that pipewire-0.3/libpipewire-module-filter-chain-lv2.so.
/// None when PipeWire's libraries weren't found at all.
/// The host path of the LSP Plugins LADSPA library, which the volume cap uses.
pub fn lsp_ladspa() -> Option<String> {
    find_ladspa("lsp-plugins-ladspa.so")
}

/// The host path of a LADSPA library, by file name.
pub fn find_ladspa(file: &str) -> Option<String> {
    ladspa_dirs()
        .into_iter()
        .map(|d| d.join(file))
        .find(|f| f.is_file())
        .map(|f| host::to_host(&f).to_string_lossy().into_owned())
}

pub fn pipewire_lv2() -> Option<bool> {
    lv2_support_in(|p| host::to_sandbox(Path::new(p)).exists())
}

fn lv2_support_in(exists: impl Fn(&str) -> bool) -> Option<bool> {
    let dirs = ["/usr/lib64", "/usr/lib", "/usr/lib/x86_64-linux-gnu", "/usr/lib/aarch64-linux-gnu"];
    let mut found_pipewire = false;
    for d in dirs {
        let new = format!("{d}/spa-0.2/filter-graph/libspa-filter-graph-plugin-lv2.so");
        let old = format!("{d}/pipewire-0.3/libpipewire-module-filter-chain-lv2.so");
        if exists(&new) || exists(&old) {
            return Some(true);
        }
        found_pipewire |= exists(&format!("{d}/pipewire-0.3/libpipewire-module-filter-chain.so"));
    }
    found_pipewire.then_some(false)
}

// ---------------------------------------------------------------- LV2 (via lilv's command line tools)

fn tool(program: &str, args: &[&str]) -> Option<String> {
    let o = host::command(program).args(args).output().ok()?;
    Some(String::from_utf8_lossy(&o.stdout).into_owned())
}

pub fn lv2_available() -> bool {
    host::has("lv2ls")
}

pub fn scan_lv2() -> Vec<PluginInfo> {
    if !lv2_available() {
        return Vec::new();
    }
    let uris: Vec<String> = tool("lv2ls", &[]).unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    let names: Vec<String> = tool("lv2ls", &["-n"]).unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    let have_names = names.len() == uris.len();
    uris.iter()
        .enumerate()
        .map(|(i, u)| PluginInfo {
            lv2: true,
            plugin: u.clone(),
            name: if have_names { names[i].clone() } else { u.clone() },
            ..Default::default()
        })
        .collect()
}

#[derive(Default)]
struct Lv2Port {
    types: Vec<String>,
    props: Vec<String>,
    symbol: String,
    min: Option<f64>,
    max: Option<f64>,
    def: f64,
}

/// Parses `lv2info` output into ports. Filter-chain names LV2 ports by symbol.
pub fn parse_lv2info(info: &mut PluginInfo, out: &str) {
    let mut ports: Vec<Lv2Port> = Vec::new();
    let mut key = String::new();
    for raw in out.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("Port ") && line.ends_with(':') && line[5..line.len() - 1].chars().all(|c| c.is_ascii_digit()) {
            ports.push(Lv2Port::default());
            key.clear();
            continue;
        }
        let mut value = line.to_string();
        let mut has_key = false;
        if let Some((k, v)) = line.split_once(':') {
            let looks_like_key = k.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                && k.chars().all(|c| c.is_ascii_alphabetic() || c == ' ')
                && !v.starts_with("//");
            if looks_like_key {
                key = k.to_string();
                value = v.trim().to_string();
                has_key = true;
            }
        }
        let Some(p) = ports.last_mut() else {
            if has_key && key == "Name" {
                info.name = value;
            }
            continue;
        };
        match key.as_str() {
            "Type" => p.types.push(value),
            "Properties" => p.props.push(value),
            "Symbol" => p.symbol = value,
            "Minimum" => p.min = value.parse().ok(),
            "Maximum" => p.max = value.parse().ok(),
            "Default" => p.def = value.parse().unwrap_or(0.0),
            _ => {}
        }
    }
    let has = |l: &[String], s: &str| l.iter().any(|x| x.ends_with(s));
    info.audio_in.clear();
    info.audio_out.clear();
    info.controls.clear();
    for p in ports {
        let input = has(&p.types, "#InputPort");
        if has(&p.types, "#AudioPort") {
            if input {
                info.audio_in.push(p.symbol);
            } else {
                info.audio_out.push(p.symbol);
            }
        } else if has(&p.types, "#ControlPort") && input {
            info.controls.push(ControlPort {
                name: p.symbol,
                value: p.def,
                min: p.min.unwrap_or(-1e6),
                max: p.max.unwrap_or(1e6),
                has_range: p.min.is_some() && p.max.is_some(),
                toggled: has(&p.props, "#toggled"),
                integer: has(&p.props, "#integer") || has(&p.props, "#enumeration"),
            });
        }
    }
    info.details_loaded = true;
}

pub fn lv2_details(uri: &str) -> Result<PluginInfo, String> {
    if !host::has("lv2info") {
        return Err("lv2info is not installed (it is part of the lilv utilities).".into());
    }
    let out = tool("lv2info", &[uri]).unwrap_or_default();
    if out.trim().is_empty() {
        return Err(format!("lv2info returned no information for {uri}"));
    }
    let mut info = PluginInfo { lv2: true, plugin: uri.to_string(), name: uri.to_string(), ..Default::default() };
    parse_lv2info(&mut info, &out);
    Ok(info)
}

// ---------------------------------------------------------------- Audio files

/// Channels in a WAV/RF64/RIFX or FLAC file, 0 if unknown.
pub fn audio_file_channels(path: &Path) -> i64 {
    fn inner(path: &Path) -> std::io::Result<i64> {
        let mut f = std::fs::File::open(path)?;
        let mut head = [0u8; 12];
        f.read_exact(&mut head)?;
        if &head[0..4] == b"fLaC" {
            // METADATA_BLOCK_HEADER (4 bytes) then STREAMINFO; channels-1 is in bits 3..1 of byte 12.
            let mut block = [0u8; 4 + 34];
            f.seek(SeekFrom::Start(4))?;
            f.read_exact(&mut block)?;
            if block[0] & 0x7f != 0 {
                return Ok(0);
            }
            return Ok((((block[4 + 12] >> 1) & 0x7) + 1) as i64);
        }
        let riff = matches!(&head[0..4], b"RIFF" | b"RF64" | b"RIFX");
        if !riff || &head[8..12] != b"WAVE" {
            return Ok(0);
        }
        let big = &head[0..4] == b"RIFX";
        let mut pos = 12u64;
        for _ in 0..64 {
            f.seek(SeekFrom::Start(pos))?;
            let mut ch = [0u8; 8];
            f.read_exact(&mut ch)?;
            let size_bytes = [ch[4], ch[5], ch[6], ch[7]];
            let size = if big { u32::from_be_bytes(size_bytes) } else { u32::from_le_bytes(size_bytes) } as u64;
            if &ch[0..4] == b"fmt " {
                let mut fmt = [0u8; 4];
                f.read_exact(&mut fmt)?;
                let b = [fmt[2], fmt[3]];
                return Ok(if big { u16::from_be_bytes(b) } else { u16::from_le_bytes(b) } as i64);
            }
            pos += 8 + size + (size & 1);
        }
        Ok(0)
    }
    inner(path).unwrap_or(0)
}

#[cfg(test)]
mod tests {

    #[test]
    fn analyseplugin_output() {
        let text = "\nPlugin Name: \"Fast Lookahead limiter\"\nPlugin Label: \"fastLookaheadLimiter\"\n\
Maker: \"Steve Harris <steve@plugin.org.uk>\"\n\
Ports:\t\"Input gain (dB)\" input, control, -20 to 20, default 0\n\
\t\"Limit (dB)\" input, control, -20 to 0, default 0\n\
\t\"Release time (s)\" input, control, 0.01 to 2, default 0.5075\n\
\t\"Attenuation (dB)\" output, control, 0 to 70\n\
\t\"Input 1\" input, audio\n\t\"Input 2\" input, audio\n\
\t\"Output 1\" output, audio\n\t\"Output 2\" output, audio\n\t\"latency\" output, control\n\n\
Plugin Name: \"LSP Limiter Stereo\"\nPlugin Label: \"http://lsp-plug.in/plugins/ladspa/limiter_stereo\"\n\
Ports:\t\"Input L\" input, audio\n\
\t\"Bypass\" input, control, 0 to ..., ERROR: TOGGLED INCOMPATIBLE WITH OTHER HINT, default 0\n\
\t\"Lookahead (ms)\" input, control, 0.1 to 20, default 5.3183, logarithmic\n\
\t\"Cutoff\" input, control, 0.0001*srate to 0.45*srate, default middle\n\
\t\"Mode\" input, control, 0 to 11, default 0, integer\n\
\t\"Output L\" output, audio\n";
        let l = parse_analyseplugin(text);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].label, "fastLookaheadLimiter");
        assert_eq!(l[0].maker, "Steve Harris <steve@plugin.org.uk>");
        assert_eq!(l[0].audio_in, ["Input 1", "Input 2"]);
        assert_eq!(l[0].audio_out, ["Output 1", "Output 2"]);
        let names: Vec<&str> = l[0].controls.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Input gain (dB)", "Limit (dB)", "Release time (s)"]);
        assert_eq!((l[0].controls[2].min, l[0].controls[2].max, l[0].controls[2].value), (0.01, 2.0, 0.5075));
        let c = &l[1].controls;
        assert!(c[0].toggled && c[0].has_range && c[0].max == 1.0);
        assert_eq!(c[1].value, 5.3183);
        assert!((c[2].min - 4.8).abs() < 1e-9 && (c[2].max - 21600.0).abs() < 1e-9);
        assert!((c[2].value - (4.8f64.ln() * 0.5 + 21600f64.ln() * 0.5).exp()).abs() > 0.0); // linear, not log
        assert!((c[2].value - (4.8 + 21600.0) / 2.0).abs() < 1e-6);
        assert!(c[3].integer);
    }

    /// Where the LADSPA SDK is installed, the parsed output matches what
    /// loading the library directly gives, for every installed plugin.
    #[test]
    fn analyseplugin_matches_loader() {
        let Ok(rd) = std::fs::read_dir("/usr/lib/ladspa") else { return };
        if std::process::Command::new("analyseplugin").arg("-h").output().is_err() {
            return;
        }
        let mut checked = 0;
        for f in rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "so")) {
            let Ok(direct) = ladspa_load(&f) else { continue };
            let o = std::process::Command::new("analyseplugin").arg(&f).output().unwrap();
            let parsed = parse_analyseplugin(&String::from_utf8_lossy(&o.stdout));
            assert_eq!(parsed.len(), direct.len(), "{}", f.display());
            for (a, b) in parsed.iter().zip(&direct) {
                assert_eq!((&a.label, &a.name, &a.maker), (&b.label, &b.name, &b.maker));
                assert_eq!((&a.audio_in, &a.audio_out), (&b.audio_in, &b.audio_out), "{}", a.label);
                assert_eq!(a.controls.len(), b.controls.len(), "{}", a.label);
                for (x, y) in a.controls.iter().zip(&b.controls) {
                    assert_eq!((&x.name, x.toggled, x.integer, x.has_range), (&y.name, y.toggled, y.integer, y.has_range), "{} {}", a.label, x.name);
                    let close = |p: f64, q: f64| (p - q).abs() <= 1e-4 * p.abs().max(q.abs()).max(1.0);
                    assert!(close(x.min, y.min) && close(x.max, y.max), "{} {}: {} {} vs {} {}", a.label, x.name, x.min, x.max, y.min, y.max);
                    // A logarithmic range starting at 0 has no log midpoint: the SDK
                    // then prints 0, the loader a linear guess. Both are fine.
                    let degenerate = x.min <= 0.0 && x.value == 0.0;
                    assert!(degenerate || close(x.value, y.value), "{} {}: default {} vs {}", a.label, x.name, x.value, y.value);
                }
                checked += 1;
            }
        }
        eprintln!("compared {checked} plugins");
    }

    use super::*;

    #[test]
    fn lv2_support_paths() {
        let have = |files: &'static [&'static str]| move |p: &str| files.contains(&p);
        assert_eq!(lv2_support_in(have(&["/usr/lib64/spa-0.2/filter-graph/libspa-filter-graph-plugin-lv2.so"])), Some(true));
        assert_eq!(
            lv2_support_in(have(&["/usr/lib/x86_64-linux-gnu/pipewire-0.3/libpipewire-module-filter-chain-lv2.so"])),
            Some(true)
        );
        assert_eq!(lv2_support_in(have(&["/usr/lib64/pipewire-0.3/libpipewire-module-filter-chain.so"])), Some(false));
        assert_eq!(lv2_support_in(have(&[])), None);
    }

    #[test]
    fn lv2info_parsing() {
        let out = "http://example.org/amp\n\n\tName:              Simple Amp\n\tClass: http://lv2plug.in/ns/lv2core#AmplifierPlugin\n\
            \tPort 0:\n\t\tType:        http://lv2plug.in/ns/lv2core#ControlPort\n\t\t             http://lv2plug.in/ns/lv2core#InputPort\n\
            \t\tSymbol:      gain\n\t\tName:        Gain\n\t\tMinimum:     -90.000000\n\t\tMaximum:     24.000000\n\t\tDefault:     0.000000\n\
            \tPort 1:\n\t\tType:        http://lv2plug.in/ns/lv2core#AudioPort\n\t\t             http://lv2plug.in/ns/lv2core#InputPort\n\t\tSymbol:      in\n\
            \tPort 2:\n\t\tType:        http://lv2plug.in/ns/lv2core#OutputPort\n\t\t             http://lv2plug.in/ns/lv2core#AudioPort\n\t\tSymbol:      out\n";
        let mut info = PluginInfo::default();
        parse_lv2info(&mut info, out);
        assert_eq!(info.name, "Simple Amp");
        assert_eq!(info.audio_in, vec!["in"]);
        assert_eq!(info.audio_out, vec!["out"]);
        assert_eq!(info.controls.len(), 1);
        assert_eq!(info.controls[0].name, "gain");
        assert_eq!(info.controls[0].min, -90.0);
        assert!(info.controls[0].has_range);
    }

    #[test]
    fn wav_channels() {
        let dir = std::env::temp_dir().join(format!("pwfx-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("ir.wav");
        let mut d = Vec::new();
        d.extend_from_slice(b"RIFF");
        d.extend_from_slice(&36u32.to_le_bytes());
        d.extend_from_slice(b"WAVEfmt ");
        d.extend_from_slice(&16u32.to_le_bytes());
        d.extend_from_slice(&1u16.to_le_bytes()); // PCM
        d.extend_from_slice(&2u16.to_le_bytes()); // channels
        d.extend_from_slice(&[0u8; 12]);
        std::fs::write(&p, &d).unwrap();
        assert_eq!(audio_file_channels(&p), 2);
        assert_eq!(audio_file_channels(&dir.join("missing.wav")), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn ladspa_defaults() {
        // DEFAULT_LOW between 1.5 and 400
        assert!((ladspa_default(0x80 | 0x3, 1.5, 400.0) - 101.125).abs() < 1e-9);
        assert_eq!(ladspa_default(0x2C0, 0.0, 1.0), 440.0);
    }
}
