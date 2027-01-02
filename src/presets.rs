//! Saved presets for single effects and for whole effect chains.
//!
//! Each preset is a JSON file under `~/.config/pwfx/presets`:
//! `effects/<kind>/<name>.json` for effects (plugin effects one folder deeper,
//! per plugin, so a preset only shows for the plugin it was made with) and
//! `chains/<name>.json` for the effect list of a chain.

use crate::model::{config_dir, make_slug, write_atomic, Effect};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub fn base_dir() -> PathBuf {
    config_dir().join("presets")
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EffectPreset {
    name: String,
    kind: String,
    /// The plugin a plugin preset belongs to; empty for built-in effects.
    #[serde(default)]
    plugin_key: String,
    effect: Effect,
}

#[derive(Serialize, Deserialize)]
struct ChainPreset {
    name: String,
    effects: Vec<Effect>,
}

/// A preset as listed in the interface.
#[derive(Serialize, Debug, PartialEq)]
pub struct Listed {
    pub name: String,
    pub file: String,
    /// Short description, such as the number of effects in a chain preset.
    pub info: String,
}

/// Which plugin an effect uses, for plugin effects.
fn plugin_key(e: &Effect) -> String {
    match e.kind.as_str() {
        "ladspa" => e.label.clone(),
        "lv2" => e.plugin.clone(),
        _ => String::new(),
    }
}

fn slug(s: &str, fallback: &str) -> String {
    let s = make_slug(s, &[]);
    if s.is_empty() {
        fallback.to_string()
    } else {
        s
    }
}

fn effect_dir(base: &Path, e: &Effect) -> PathBuf {
    let dir = base.join("effects").join(slug(&e.kind, "effect"));
    match plugin_key(e) {
        k if k.is_empty() => dir,
        k => dir.join(slug(&k, "plugin")),
    }
}

fn chain_dir(base: &Path) -> PathBuf {
    base.join("chains")
}

/// `file` must be a preset file inside `base`.
fn checked(base: &Path, file: &str) -> Result<PathBuf, String> {
    let path = Path::new(file)
        .canonicalize()
        .map_err(|e| format!("Could not open the preset {file}: {e}"))?;
    let base = base.canonicalize().map_err(|e| e.to_string())?;
    if path.starts_with(&base) && path.extension().is_some_and(|x| x == "json") {
        Ok(path)
    } else {
        Err(format!("{file} is not a pwfx preset"))
    }
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{} is not a valid preset: {e}", path.display()))
}

fn list_dir<T: for<'de> Deserialize<'de>>(dir: &Path, describe: impl Fn(&T) -> (String, String)) -> Vec<Listed> {
    let mut list: Vec<Listed> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "json"))
        .filter_map(|p| {
            let preset = read_json::<T>(&p).ok()?;
            let (name, info) = describe(&preset);
            Some(Listed { name, info, file: p.display().to_string() })
        })
        .collect();
    list.sort_by_key(|l| l.name.to_lowercase());
    list
}

/// Saves `e` as a preset named `name`, replacing one of the same name.
pub fn save_effect(base: &Path, e: &Effect, name: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("The preset needs a name".into());
    }
    let mut effect = e.clone();
    effect.enabled = true;
    let preset = EffectPreset { name: name.into(), kind: e.kind.clone(), plugin_key: plugin_key(e), effect };
    let path = effect_dir(base, e).join(format!("{}.json", slug(name, "preset")));
    let json = serde_json::to_string_pretty(&preset).map_err(|e| e.to_string())?;
    write_atomic(&path, json.as_bytes()).map_err(|err| format!("Could not save {}: {err}", path.display()))?;
    Ok(path)
}

/// The presets that fit `e`: same effect type, and for plugins the same plugin.
pub fn list_effect(base: &Path, e: &Effect) -> Vec<Listed> {
    let key = plugin_key(e);
    let kind = e.kind.clone();
    list_dir::<EffectPreset>(&effect_dir(base, e), |p| (p.name.clone(), String::new()))
        .into_iter()
        .filter(|l| {
            read_json::<EffectPreset>(Path::new(&l.file)).is_ok_and(|p| p.kind == kind && p.plugin_key == key)
        })
        .collect()
}

/// Reads an effect preset for `current`. The result keeps `current`'s on/off
/// state and custom name.
pub fn load_effect(base: &Path, file: &str, current: &Effect) -> Result<Effect, String> {
    let p: EffectPreset = read_json(&checked(base, file)?)?;
    if p.kind != current.kind || p.plugin_key != plugin_key(current) {
        return Err(format!("The preset “{}” is for a different effect", p.name));
    }
    let mut e = p.effect;
    e.kind = current.kind.clone();
    e.enabled = current.enabled;
    e.title = current.title.clone();
    e.keep_on_bypass = current.keep_on_bypass;
    Ok(e)
}

/// Saves the effects of a chain as a preset named `name`, replacing one of the same name.
pub fn save_chain(base: &Path, effects: &[Effect], name: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("The preset needs a name".into());
    }
    let preset = ChainPreset { name: name.into(), effects: effects.to_vec() };
    let path = chain_dir(base).join(format!("{}.json", slug(name, "preset")));
    let json = serde_json::to_string_pretty(&preset).map_err(|e| e.to_string())?;
    write_atomic(&path, json.as_bytes()).map_err(|err| format!("Could not save {}: {err}", path.display()))?;
    Ok(path)
}

pub fn list_chain(base: &Path) -> Vec<Listed> {
    list_dir::<ChainPreset>(&chain_dir(base), |p| {
        let names: Vec<String> = p
            .effects
            .iter()
            .map(|e| if e.title.is_empty() { kind_name(e) } else { e.title.clone() })
            .collect();
        (p.name.clone(), names.join(" → "))
    })
}

fn kind_name(e: &Effect) -> String {
    match e.kind.as_str() {
        "eq" => "Equalizer".into(),
        "convolver" => "Impulse response".into(),
        "delay" => "Delay".into(),
        "gain" => "Gain".into(),
        "cap" => "Volume cap".into(),
        "drive" => "Drive & cap".into(),
        "boost" => "Boost".into(),
        _ if !e.plugin_name.is_empty() => e.plugin_name.clone(),
        "ladspa" => "LADSPA plugin".into(),
        "lv2" => "LV2 plugin".into(),
        k => k.into(),
    }
}

/// Reads the effects of a chain preset.
pub fn load_chain(base: &Path, file: &str) -> Result<Vec<Effect>, String> {
    let p: ChainPreset = read_json(&checked(base, file)?)?;
    Ok(p.effects)
}

/// What an imported file can hold: one chain preset, or a whole pwfx settings
/// file, whose chains each become a preset.
#[derive(Deserialize)]
#[serde(untagged)]
enum Importable {
    One(ChainPreset),
    Settings { chains: Vec<ChainPreset> },
}

/// Adds the chain presets in the file at `path`, renaming any whose name is
/// taken, and returns their names.
pub fn import_chains(base: &Path, path: &Path) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    let found = match serde_json::from_str::<Importable>(&text) {
        Ok(Importable::One(p)) => vec![p],
        Ok(Importable::Settings { chains }) => chains,
        Err(_) => return Err(format!("{} holds no pwfx chains", path.display())),
    };
    if found.is_empty() {
        return Err(format!("{} holds no pwfx chains", path.display()));
    }
    let taken = |name: &str| chain_dir(base).join(format!("{}.json", slug(name, "preset"))).exists();
    let mut names = Vec::new();
    for p in found {
        let wanted = if p.name.trim().is_empty() { "Imported chain".to_string() } else { p.name.trim().to_string() };
        let mut name = wanted.clone();
        let mut n = 2;
        while taken(&name) {
            name = format!("{wanted} {n}");
            n += 1;
        }
        save_chain(base, &p.effects, &name)?;
        names.push(name);
    }
    Ok(names)
}

/// Writes the chain preset `file` to `dest`, to back it up or share it.
pub fn export_chain(base: &Path, file: &str, dest: &Path) -> Result<(), String> {
    let text = std::fs::read(checked(base, file)?).map_err(|e| e.to_string())?;
    write_atomic(dest, &text).map_err(|e| format!("Could not write {}: {e}", dest.display()))
}

pub fn delete(base: &Path, file: &str) -> Result<(), String> {
    let path = checked(base, file)?;
    std::fs::remove_file(&path).map_err(|e| format!("Could not delete {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_base(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("pwfx-presets-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    #[test]
    fn import_and_export_chains() {
        let base = temp_base("import");
        let mut g = Effect::new("gain");
        g.gain_db = -3.0;
        save_chain(&base, &[g.clone()], "Headphones").unwrap();
        // One preset, whose name is taken: it gets a new name.
        let one = base.join("one.json");
        std::fs::write(&one, serde_json::to_string(&ChainPreset { name: "Headphones".into(), effects: vec![g.clone()] }).unwrap()).unwrap();
        assert_eq!(import_chains(&base, &one).unwrap(), vec!["Headphones 2"]);
        // A whole settings file: every chain, other fields ignored.
        let all = base.join("pwfx.json");
        std::fs::write(&all, r#"{"chains":[{"id":"a","name":"Monitors","enabled":true,"effects":[]},{"id":"b","name":"","effects":[{"type":"gain","gainDb":2.0}]}]}"#).unwrap();
        assert_eq!(import_chains(&base, &all).unwrap(), vec!["Monitors", "Imported chain"]);
        let listed = list_chain(&base);
        assert_eq!(listed.len(), 4);
        let imported = listed.iter().find(|p| p.name == "Imported chain").unwrap();
        assert_eq!(load_chain(&base, &imported.file).unwrap()[0].gain_db, 2.0);
        // Not a chain.
        let bad = base.join("bad.json");
        std::fs::write(&bad, r#"{"hello":1}"#).unwrap();
        assert!(import_chains(&base, &bad).is_err());
        // Export and import back.
        let out = base.join("out").join("shared.json");
        std::fs::create_dir_all(out.parent().unwrap()).unwrap();
        export_chain(&base, &listed.iter().find(|p| p.name == "Headphones").unwrap().file, &out).unwrap();
        assert_eq!(import_chains(&base, &out).unwrap(), vec!["Headphones 3"]);
    }

    #[test]
    fn effect_presets() {
        let base = temp_base("effect");
        let mut eq = Effect::new("eq");
        eq.preamp = -5.0;
        eq.title = "Mine".into();
        eq.enabled = false;
        let path = save_effect(&base, &eq, "  Warm  ").unwrap();
        assert!(path.ends_with("effects/eq/warm.json"));

        // Listed for another EQ, not for a gain.
        let other = Effect::new("eq");
        let list = list_effect(&base, &other);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Warm");
        assert!(list_effect(&base, &Effect::new("gain")).is_empty());

        // Loading keeps the target's on/off state and custom name.
        let mut target = Effect::new("eq");
        target.title = "Speakers".into();
        target.enabled = true;
        let loaded = load_effect(&base, &list[0].file, &target).unwrap();
        assert_eq!(loaded.preamp, -5.0);
        assert_eq!((loaded.title.as_str(), loaded.enabled), ("Speakers", true));
        assert!(load_effect(&base, &list[0].file, &Effect::new("gain")).is_err());

        // Saving under the same name replaces it.
        eq.preamp = -2.0;
        save_effect(&base, &eq, "warm").unwrap();
        let list = list_effect(&base, &other);
        assert_eq!(list.len(), 1);
        assert_eq!(load_effect(&base, &list[0].file, &other).unwrap().preamp, -2.0);

        delete(&base, &list[0].file).unwrap();
        assert!(list_effect(&base, &other).is_empty());
        assert!(save_effect(&base, &eq, "   ").is_err());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn plugin_presets_stay_with_their_plugin() {
        let base = temp_base("plugin");
        let mut lim = Effect::new("ladspa");
        lim.label = "http://lsp-plug.in/plugins/ladspa/limiter_stereo".into();
        save_effect(&base, &lim, "Safe").unwrap();
        let mut other = Effect::new("ladspa");
        other.label = "fastLookaheadLimiter".into();
        assert!(list_effect(&base, &other).is_empty());
        let list = list_effect(&base, &lim);
        assert_eq!(list.len(), 1);
        assert!(load_effect(&base, &list[0].file, &other).is_err());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn chain_presets() {
        let base = temp_base("chain");
        let mut ir = Effect::new("convolver");
        ir.title = "DT770".into();
        let mut lim = Effect::new("ladspa");
        lim.plugin_name = "Limiter Stereo".into();
        lim.enabled = false;
        save_chain(&base, &[ir, Effect::new("gain"), lim], "Headphones").unwrap();
        let list = list_chain(&base);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].info, "DT770 → Gain → Limiter Stereo");
        let effects = load_chain(&base, &list[0].file).unwrap();
        assert_eq!(effects.len(), 3);
        assert!(!effects[2].enabled, "on/off states are part of a chain preset");
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn only_preset_files_are_touched() {
        let base = temp_base("paths");
        let outside = std::env::temp_dir().join(format!("pwfx-outside-{}.json", std::process::id()));
        std::fs::write(&outside, "{}").unwrap();
        assert!(delete(&base, &outside.display().to_string()).is_err());
        assert!(outside.exists());
        std::fs::remove_file(&outside).unwrap();
        std::fs::remove_dir_all(&base).unwrap();
    }
}
