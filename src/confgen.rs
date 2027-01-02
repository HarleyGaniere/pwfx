//! Generates PipeWire filter-chain configuration (SPA JSON) for a chain.

use crate::model::{Chain, Effect};
use std::fmt::Write;

fn q(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn num(v: f64) -> String {
    if v.is_finite() {
        format!("{v}")
    } else {
        "0".into()
    }
}

/// How bypassed (turned off) effects and EQ bands are generated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// Kept in the chain with neutral values where possible, so turning them
    /// on and off changes values in the running chain instead of restarting.
    Full,
    /// Left out, so they cost no CPU. Used once the chain is quiet.
    Compact,
}

#[derive(Clone, Debug, Default)]
struct Node {
    kind: &'static str,
    name: String,
    label: String,
    plugin: String,
    control: Vec<(String, f64)>,
    config: Vec<(String, String)>,
}

impl Node {
    fn builtin(label: &str) -> Self {
        Node { kind: "builtin", label: label.into(), ..Default::default() }
    }
}

#[derive(Default)]
struct Stage {
    nodes: Vec<Node>,
    links: Vec<(String, String)>,
    /// One port reference per channel.
    ins: Vec<String>,
    outs: Vec<String>,
}

fn port(node: &str, port: &str) -> String {
    format!("{node}:{port}")
}

/// A chain of single-in/single-out builtin nodes, duplicated per channel.
fn serial(prefix: &str, channels: usize, template: &[Node]) -> Stage {
    let mut st = Stage::default();
    if template.is_empty() {
        return st;
    }
    for c in 0..channels {
        let mut prev: Option<String> = None;
        for (i, t) in template.iter().enumerate() {
            let mut n = t.clone();
            n.name = format!("{prefix}_c{c}_{i}");
            match &prev {
                None => st.ins.push(port(&n.name, "In")),
                Some(p) => st.links.push((port(p, "Out"), port(&n.name, "In"))),
            }
            prev = Some(n.name.clone());
            st.nodes.push(n);
        }
        st.outs.push(port(prev.as_deref().unwrap_or_default(), "Out"));
    }
    st
}

/// A high shelf at 0 Hz is a flat gain in the PipeWire biquad implementation.
fn gain_node(db: f64) -> Node {
    let mut n = Node::builtin("bq_highshelf");
    n.control = vec![("Freq".into(), 0.0), ("Q".into(), 1.0), ("Gain".into(), db)];
    n
}

/// Band types that are flat at 0 dB gain, so they can be bypassed by setting
/// the gain to 0 while the chain runs.
fn gain_band(kind: &str) -> bool {
    matches!(kind, "peaking" | "lowshelf" | "highshelf")
}

/// Whether a bypassed effect can stay in the graph with neutral values, so
/// bypassing it doesn't restart the chain.
fn neutral_bypass(e: &Effect) -> bool {
    match e.kind.as_str() {
        "gain" | "delay" => true,
        "eq" => e.bands.iter().all(|b| !b.enabled || gain_band(&b.kind)),
        _ => false,
    }
}

fn build_eq(e: &Effect, prefix: &str, ch: usize, bypass: bool, form: Form) -> Stage {
    // The preamp node is kept at 0 dB too, so the node layout (and so the
    // running chain) doesn't change when it is moved off 0 dB.
    let mut nodes = vec![gain_node(if bypass { 0.0 } else { e.preamp })];
    // Disabled peaking and shelf bands stay in at 0 dB, so switching them
    // on and off doesn't restart the chain.
    for b in e.bands.iter().filter(|b| b.enabled || (form == Form::Full && gain_band(&b.kind))) {
        let gain = if bypass || !b.enabled { 0.0 } else { b.gain };
        let mut n = Node::builtin(&format!("bq_{}", b.kind));
        n.control = vec![("Freq".into(), b.freq), ("Q".into(), b.q), ("Gain".into(), gain)];
        nodes.push(n);
    }
    serial(prefix, ch, &nodes)
}

fn build_convolver(e: &Effect, prefix: &str, ch: usize) -> Stage {
    let mut st = Stage::default();
    if e.file.is_empty() {
        return st;
    }
    for c in 0..ch {
        let mut n = Node::builtin("convolver");
        n.name = format!("{prefix}_c{c}");
        let file_ch = if !e.per_channel {
            0
        } else if e.file_channels > 0 {
            c as i64 % e.file_channels
        } else {
            c as i64
        };
        n.config.push(("filename".into(), q(&e.file)));
        n.config.push(("channel".into(), file_ch.to_string()));
        n.config.push(("gain".into(), num(10f64.powf(e.ir_gain_db / 20.0))));
        if e.ir_delay > 0 {
            n.config.push(("delay".into(), e.ir_delay.to_string()));
        }
        if e.ir_offset > 0 {
            n.config.push(("offset".into(), e.ir_offset.to_string()));
        }
        if e.ir_length > 0 {
            n.config.push(("length".into(), e.ir_length.to_string()));
        }
        st.ins.push(port(&n.name, "In"));
        st.outs.push(port(&n.name, "Out"));
        st.nodes.push(n);
    }
    st
}

fn build_delay(e: &Effect, prefix: &str, ch: usize, bypass: bool) -> Stage {
    let secs = e.delay_ms.max(0.0) / 1000.0;
    let mut n = Node::builtin("delay");
    // A buffer of at least 2 s, so delays up to that can change while running.
    n.config.push(("max-delay".into(), num((secs * 2.0).ceil().max(2.0))));
    n.control.push(("Delay (s)".into(), if bypass { 0.0 } else { secs }));
    serial(prefix, ch, &[n])
}

fn build_gain(e: &Effect, prefix: &str, ch: usize, bypass: bool) -> Stage {
    serial(prefix, ch, &[gain_node(if bypass { 0.0 } else { e.gain_db })])
}

/// Plugins with N audio ports are instanced once per group of N channels.
fn build_plugin(e: &Effect, prefix: &str, ch: usize) -> Stage {
    let mut st = Stage::default();
    let width = e.audio_in.len().min(e.audio_out.len());
    if e.plugin.is_empty() || width == 0 {
        return st;
    }
    let lv2 = e.kind == "lv2";
    for i in 0..ch.div_ceil(width) {
        st.nodes.push(Node {
            kind: if lv2 { "lv2" } else { "ladspa" },
            name: format!("{prefix}_i{i}"),
            label: if lv2 { String::new() } else { e.label.clone() },
            plugin: e.plugin.clone(),
            control: e.controls.iter().map(|c| (c.name.clone(), c.value)).collect(),
            config: Vec::new(),
        });
    }
    for c in 0..ch {
        let node = format!("{prefix}_i{}", c / width);
        st.ins.push(port(&node, &e.audio_in[c % width]));
        st.outs.push(port(&node, &e.audio_out[c % width]));
    }
    st
}

/// The Autogain level target and the Limiter threshold (dBFS) of a volume cap.
pub fn cap_levels(e: &Effect) -> (f64, f64) {
    let target = (e.cap_limit_db - e.cap_offset_db).clamp(-60.0, 0.0);
    let threshold = (e.cap_limit_db + e.cap_headroom_db - e.cap_offset_db).clamp(-48.0, 0.0);
    (target, threshold)
}

fn controls_of(c: &[(&str, f64)]) -> Vec<(String, f64)> {
    c.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

fn db_to_g(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// LSP plugins in a row, each instanced per stereo pair (or once, mono, for
/// a mono chain): `parts` are (node name part, plugin label without
/// _mono/_stereo, controls).
fn lsp_serial(plugin: &str, prefix: &str, ch: usize, parts: &[(&str, &str, Vec<(String, f64)>)]) -> Stage {
    let mut st = Stage::default();
    if plugin.is_empty() || ch == 0 || parts.is_empty() {
        return st;
    }
    let mono = ch == 1;
    let kind = if mono { "mono" } else { "stereo" };
    let ins: &[&str] = if mono { &["Input"] } else { &["Input L", "Input R"] };
    let outs: &[&str] = if mono { &["Output"] } else { &["Output L", "Output R"] };
    let name = |part: &str, i: usize| format!("{prefix}_{part}{i}");
    for i in 0..ch.div_ceil(ins.len()) {
        for (part, label, control) in parts {
            st.nodes.push(Node {
                kind: "ladspa",
                name: name(part, i),
                label: format!("http://lsp-plug.in/plugins/ladspa/{label}_{kind}"),
                plugin: plugin.to_string(),
                control: control.clone(),
                config: Vec::new(),
            });
        }
        for w in parts.windows(2) {
            for (p, o) in ins.iter().zip(outs) {
                st.links.push((port(&name(w[0].0, i), o), port(&name(w[1].0, i), p)));
            }
        }
    }
    let (first, last) = (parts[0].0, parts[parts.len() - 1].0);
    for c in 0..ch {
        let (i, p) = (c / ins.len(), c % ins.len());
        st.ins.push(port(&name(first, i), ins[p]));
        st.outs.push(port(&name(last, i), outs[p]));
    }
    st
}

/// A volume cap: LSP Autogain that can only turn down, measuring A-weighted
/// like a sound level meter, then LSP Limiter for the peaks it is too slow for.
fn build_cap(e: &Effect, prefix: &str, ch: usize) -> Stage {
    let (target, threshold) = cap_levels(e);
    let gain = controls_of(&[
        ("Weighting function", 1.0),
        ("Desired loudness level (LUFS)", target),
        ("Enable maximum amplification gain limitation", 1.0),
        ("The maximum amplification gain (dB)", 0.0),
        ("Enable quick amplifier", 0.0),
        ("Sidechain lookahead (ms)", 0.0),
    ]);
    // Gain boost would raise the output by as much as the threshold lowers it.
    let limit = controls_of(&[("Threshold (G)", db_to_g(threshold)), ("Gain boost", 0.0), ("Lookahead (ms)", 1.0)]);
    lsp_serial(&e.plugin, prefix, ch, &[("ag", "autogain", gain), ("lim", "limiter", limit)])
}

/// The drive of Drive & cap: valve saturation per channel (if installed),
/// then LSP Compressor.
fn build_drive(e: &Effect, prefix: &str, ch: usize) -> Stage {
    let comp = controls_of(&[
        ("Attack threshold (G)", db_to_g(e.comp_threshold_db)),
        ("Ratio", e.comp_ratio),
        ("Attack time (ms)", e.comp_attack_ms),
        ("Release time (ms)", e.comp_release_ms),
        ("Makeup gain (G)", db_to_g(e.comp_makeup_db)),
        ("Sidechain lookahead (ms)", 0.0),
    ]);
    let st = lsp_serial(&e.plugin, &format!("{prefix}d"), ch, &[("comp", "compressor", comp)]);
    if e.valve_plugin.is_empty() || st.nodes.is_empty() {
        return st;
    }
    let mut valve = Node {
        kind: "ladspa",
        label: "valve".into(),
        plugin: e.valve_plugin.clone(),
        control: controls_of(&[("Distortion level", e.drive_level), ("Distortion character", e.drive_character)]),
        ..Default::default()
    };
    let mut v = Stage::default();
    for c in 0..ch {
        valve.name = format!("{prefix}d_valve_c{c}");
        v.ins.push(port(&valve.name, "Input"));
        v.outs.push(port(&valve.name, "Output"));
        v.nodes.push(valve.clone());
    }
    join(Some(v), st, ch).unwrap_or_default()
}

/// Boost: LSP Autogain that raises quiet music toward a loudness, up to a
/// limit, or a fixed gain.
fn build_boost(e: &Effect, prefix: &str, ch: usize) -> Stage {
    if !e.boost_auto {
        return serial(prefix, ch, &[gain_node(e.gain_db)]);
    }
    let gain = controls_of(&[
        ("Weighting function", 5.0),
        ("Desired loudness level (LUFS)", e.boost_target_lufs.clamp(-60.0, 0.0)),
        ("Enable maximum amplification gain limitation", 1.0),
        ("The maximum amplification gain (dB)", e.boost_max_db.clamp(0.0, 108.0)),
        ("The level of silence (LUFS)", -60.0),
        ("Enable quick amplifier", 0.0),
        ("Sidechain lookahead (ms)", 0.0),
    ]);
    lsp_serial(&e.plugin, prefix, ch, &[("ag", "autogain", gain)])
}

/// An effect as the parts Bypass All treats separately: (stage, kept during
/// Bypass All). Drive & cap compares its drive but keeps its cap.
fn build_parts(e: &Effect, prefix: &str, ch: usize, bypass: bool, form: Form) -> Vec<(Stage, bool)> {
    if e.kind == "drive" {
        return vec![(build_drive(e, prefix, ch), false), (build_cap(e, prefix, ch), e.keep_on_bypass)];
    }
    vec![(build_effect(e, prefix, ch, bypass, form), e.keep_on_bypass)]
}

/// Builds an effect; `bypass` builds it with neutral values (see `neutral_bypass`).
fn build_effect(e: &Effect, prefix: &str, ch: usize, bypass: bool, form: Form) -> Stage {
    match e.kind.as_str() {
        "eq" => build_eq(e, prefix, ch, bypass, form),
        "convolver" => build_convolver(e, prefix, ch),
        "delay" => build_delay(e, prefix, ch, bypass),
        "gain" => build_gain(e, prefix, ch, bypass),
        "cap" => build_cap(e, prefix, ch),
        "boost" => build_boost(e, prefix, ch),
        "ladspa" | "lv2" => build_plugin(e, prefix, ch),
        _ => Stage::default(),
    }
}

#[cfg(test)]
fn graph(chain: &Chain) -> Stage {
    graph_in(chain, Form::Full)
}

/// Links `b` after `a`, channel by channel.
fn join(a: Option<Stage>, b: Stage, ch: usize) -> Option<Stage> {
    Some(match a {
        None => b,
        Some(mut a) => {
            for c in 0..ch {
                a.links.push((a.outs[c].clone(), b.ins[c].clone()));
            }
            a.nodes.extend(b.nodes);
            a.links.extend(b.links);
            a.outs = b.outs;
            a
        }
    })
}

fn graph_in(chain: &Chain, form: Form) -> Stage {
    let ch = chain.positions().len();
    let mut all: Option<Stage> = None;
    // Consecutive effects that Bypass All switches off, not yet wrapped.
    let mut run: Option<Stage> = None;
    let mut runs = 0;
    for (i, e) in chain.effects.iter().enumerate() {
        if !e.enabled && (form == Form::Compact || !neutral_bypass(e)) {
            continue;
        }
        for (st, keep) in build_parts(e, &format!("fx{i}"), ch, !e.enabled, form) {
            if st.nodes.is_empty() {
                continue;
            }
            if keep {
                if let Some(r) = run.take() {
                    all = join(all, with_bypass(r, ch, chain.bypass, runs), ch);
                    runs += 1;
                }
                all = join(all, st, ch);
            } else {
                run = join(run, st, ch);
            }
        }
    }
    if let Some(r) = run.take() {
        all = join(all, with_bypass(r, ch, chain.bypass, runs), ch);
    }
    all.unwrap_or_else(|| serial("passthrough", ch, &[Node::builtin("copy")]))
}

/// Puts a split before and a mixer after the effects of each channel. The
/// mixer plays the effects (Gain 1) or the unchanged input (Gain 2), so
/// bypassing everything for a comparison is a value change in the running
/// chain, not a restart.
/// `run` numbers the groups of effects when effects kept during Bypass All
/// split the chain into several.
fn with_bypass(fx: Stage, ch: usize, bypass: bool, run: usize) -> Stage {
    let prefix = if run == 0 { "bypass".to_string() } else { format!("bypass{run}") };
    let mut st = Stage::default();
    for c in 0..ch {
        let mut split = Node::builtin("copy");
        split.name = format!("{prefix}_c{c}_in");
        let mut mix = Node::builtin("mixer");
        mix.name = format!("{prefix}_c{c}_out");
        mix.control = vec![
            ("Gain 1".into(), if bypass { 0.0 } else { 1.0 }),
            ("Gain 2".into(), if bypass { 1.0 } else { 0.0 }),
        ];
        st.ins.push(port(&split.name, "In"));
        st.links.push((port(&split.name, "Out"), fx.ins[c].clone()));
        st.links.push((fx.outs[c].clone(), port(&mix.name, "In 1")));
        st.links.push((port(&split.name, "Out"), port(&mix.name, "In 2")));
        st.outs.push(port(&mix.name, "Out"));
        st.nodes.push(split);
        st.nodes.push(mix);
    }
    st.nodes.extend(fx.nodes);
    st.links.extend(fx.links);
    st
}

fn module_args(chain: &Chain, i1: &str, values: bool, form: Form) -> String {
    let pos = chain.positions();
    let g = graph_in(chain, form);
    let i2 = format!("{i1}    ");
    let i3 = format!("{i2}    ");
    let i4 = format!("{i3}    ");
    let mut s = String::new();

    let _ = writeln!(s, "{i1}node.description = {}", q(&chain.name));
    let _ = writeln!(s, "{i1}media.name = {}", q(&chain.name));
    let _ = writeln!(s, "{i1}audio.channels = {}", pos.len());
    let _ = writeln!(s, "{i1}audio.position = [ {} ]", pos.join(" "));
    let _ = writeln!(s, "{i1}filter.graph = {{");
    let _ = writeln!(s, "{i2}nodes = [");
    for n in &g.nodes {
        let _ = writeln!(s, "{i3}{{");
        let _ = writeln!(s, "{i4}type = {}", n.kind);
        let _ = writeln!(s, "{i4}name = {}", q(&n.name));
        if !n.plugin.is_empty() {
            let _ = writeln!(s, "{i4}plugin = {}", q(&n.plugin));
        }
        if !n.label.is_empty() {
            let _ = writeln!(s, "{i4}label = {}", q(&n.label));
        }
        if !n.config.is_empty() {
            let kv: Vec<String> = n.config.iter().map(|(k, v)| format!("{} = {v}", q(k))).collect();
            let _ = writeln!(s, "{i4}config = {{ {} }}", kv.join(" "));
        }
        if !n.control.is_empty() {
            let kv: Vec<String> = n
                .control
                .iter()
                .map(|(k, v)| format!("{} = {}", q(k), if values { num(*v) } else { "_".into() }))
                .collect();
            let _ = writeln!(s, "{i4}control = {{ {} }}", kv.join(" "));
        }
        let _ = writeln!(s, "{i3}}}");
    }
    let _ = writeln!(s, "{i2}]");
    let _ = writeln!(s, "{i2}links = [");
    for (o, i) in &g.links {
        let _ = writeln!(s, "{i3}{{ output = {} input = {} }}", q(o), q(i));
    }
    let _ = writeln!(s, "{i2}]");
    let list = |v: &[String]| v.iter().map(|x| q(x)).collect::<Vec<_>>().join(" ");
    let _ = writeln!(s, "{i2}inputs = [ {} ]", list(&g.ins));
    let _ = writeln!(s, "{i2}outputs = [ {} ]", list(&g.outs));
    let _ = writeln!(s, "{i1}}}");

    let name = chain.node_name();
    let target = if chain.target.is_empty() {
        String::new()
    } else {
        format!("{i2}target.object = {}\n", q(&chain.target))
    };
    let stream = |suffix: &str, what: &str| {
        format!(
            "{i2}node.name = {}\n{i2}node.description = {}\n{i2}node.passive = true\n{i2}stream.dont-remix = true\n{target}",
            q(&format!("{name}.{suffix}")),
            q(&format!("{} ({what})", chain.name))
        )
    };
    let device = |class: &str| {
        format!(
            "{i2}node.name = {}\n{i2}node.description = {}\n{i2}media.class = {class}\n",
            q(&name),
            q(&chain.name)
        )
    };
    let (capture, playback) = if chain.is_output() {
        (device("Audio/Sink"), stream("output", "output"))
    } else {
        (stream("input", "input"), device("Audio/Source"))
    };
    let _ = write!(s, "{i1}capture.props = {{\n{capture}{i1}}}\n");
    let _ = write!(s, "{i1}playback.props = {{\n{playback}{i1}}}\n");
    s
}

/// `nofail` keeps PipeWire running when the chain can't load, for a drop-in
/// in PipeWire's own config. A chain run on its own leaves it out, so a chain
/// that can't load stops with an error instead of running empty.
fn module_entry(chain: &Chain, values: bool, form: Form, nofail: bool) -> String {
    format!(
        "    {{ name = libpipewire-module-filter-chain\n{}        args = {{\n{}        }}\n    }}\n",
        if nofail { "        flags = [ nofail ]\n" } else { "" },
        module_args(chain, "            ", values, form)
    )
}

fn header(chain: &Chain) -> String {
    format!(
        "# Generated by pwfx for \"{}\". Changes made here are overwritten.\n\n",
        chain.name.replace('\n', " ")
    )
}

/// A complete config, run with `pipewire -c <file>`.
pub fn standalone(chain: &Chain) -> String {
    standalone_in(chain, Form::Full)
}

pub fn standalone_in(chain: &Chain, form: Form) -> String {
    standalone_with(chain, true, form)
}

/// The config without control values. Two chains with the same layout differ
/// only in control values, which can be changed while the chain runs.
pub fn layout(chain: &Chain, form: Form) -> String {
    standalone_with(chain, false, form)
}

/// Whether the compact form leaves anything out.
pub fn can_compact(chain: &Chain) -> bool {
    layout(chain, Form::Full) != layout(chain, Form::Compact)
}

/// Every control as ("node:control", value), in graph order.
pub fn controls(chain: &Chain, form: Form) -> Vec<(String, f64)> {
    graph_in(chain, form)
        .nodes
        .iter()
        .flat_map(|n| n.control.iter().map(|(k, v)| (port(&n.name, k), *v)))
        .collect()
}

/// The controls of `new` that differ from `old`, when both have the same
/// layout in `form`.
pub fn changed_controls(old: &Chain, new: &Chain, form: Form) -> Option<Vec<(String, f64)>> {
    if layout(old, form) != layout(new, form) {
        return None;
    }
    let before = controls(old, form);
    Some(controls(new, form).into_iter().zip(before).filter(|(n, o)| n.1 != o.1).map(|(n, _)| n).collect())
}

/// The SPA JSON value for `pw-cli set-param <node> Props`.
pub fn props_param(values: &[(String, f64)]) -> String {
    // Always write a float: "200" would be sent as an Int, which controls ignore.
    let float = |v: f64| {
        let n = num(v);
        if n.contains(['.', 'e', 'E']) { n } else { format!("{n}.0") }
    };
    let list: Vec<String> = values.iter().map(|(k, v)| format!("{} {}", q(k), float(*v))).collect();
    format!("{{ params = [ {} ] }}", list.join(" "))
}

fn standalone_with(chain: &Chain, values: bool, form: Form) -> String {
    let mut s = header(chain);
    s += "context.properties = {\n    log.level = 0\n}\n\n";
    s += "context.spa-libs = {\n    audio.convert.* = audioconvert/libspa-audioconvert\n    support.*       = support/libspa-support\n}\n\n";
    s += "context.modules = [\n";
    s += "    { name = libpipewire-module-rt\n        args = { nice.level = -11 }\n        flags = [ ifexists nofail ]\n    }\n";
    s += "    { name = libpipewire-module-protocol-native }\n";
    s += "    { name = libpipewire-module-client-node }\n";
    s += "    { name = libpipewire-module-adapter }\n";
    s += &module_entry(chain, values, form, false);
    s += "]\n";
    s
}

/// Only the filter-chain module, for `~/.config/pipewire/pipewire.conf.d/`.
pub fn drop_in(chain: &Chain) -> String {
    format!("{}context.modules = [\n{}]\n", header(chain), module_entry(chain, true, Form::Full, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{EqBand, Effect};

    fn chain() -> Chain {
        Chain { id: "t".into(), name: "T \"q\"".into(), ..Default::default() }
    }

    #[test]
    fn empty_chain_is_passthrough() {
        let mut c = chain();
        c.channels = "5.1".into();
        let g = graph(&c);
        assert_eq!(g.nodes.len(), 6);
        assert_eq!(g.ins.len(), 6);
        assert!(g.nodes.iter().all(|n| n.label == "copy"));
    }

    #[test]
    fn effects_are_linked_per_channel() {
        let mut c = chain();
        let mut eq = Effect::new("eq");
        eq.preamp = -3.0;
        eq.bands.push(EqBand { kind: "lowshelf".into(), freq: 100.0, gain: 4.0, q: 0.7, enabled: true });
        eq.bands.push(EqBand { enabled: false, ..Default::default() });
        c.effects.push(eq);
        let mut cv = Effect::new("convolver");
        cv.file = "/ir.wav".into();
        cv.file_channels = 2;
        c.effects.push(cv);
        let mut off = Effect::new("gain");
        off.gain_db = 3.0;
        off.enabled = false;
        c.effects.push(off);

        let g = graph(&c);
        // Per channel: preamp + 2 enabled bands + the disabled peaking band at
        // 0 dB, one convolver, the bypassed gain at 0 dB, and the bypass split and mixer.
        assert_eq!(g.nodes.len(), 2 * 4 + 2 + 2 + 2 * 2);
        assert_eq!(g.ins, vec!["bypass_c0_in:In", "bypass_c1_in:In"]);
        assert_eq!(g.outs, vec!["bypass_c0_out:Out", "bypass_c1_out:Out"]);
        assert!(g.links.contains(&("bypass_c1_in:Out".into(), "fx0_c1_0:In".into())));
        assert!(g.links.contains(&("fx2_c1_0:Out".into(), "bypass_c1_out:In 1".into())));
        assert!(g.links.contains(&("fx0_c1_3:Out".into(), "fx1_c1:In".into())));
        assert!(g.links.contains(&("fx1_c1:Out".into(), "fx2_c1_0:In".into())));
        let off_gain = g.nodes.iter().find(|n| n.name == "fx2_c0_0").unwrap();
        assert_eq!(off_gain.control[2], ("Gain".into(), 0.0));
        let conv: Vec<_> = g.nodes.iter().filter(|n| n.label == "convolver").collect();
        assert_eq!(conv[1].config[1], ("channel".into(), "1".into()));
    }

    #[test]
    fn stereo_plugin_instances() {
        let mut c = chain();
        c.channels = "5.1".into();
        let mut p = Effect::new("ladspa");
        p.plugin = "/usr/lib/ladspa/sc4_1882.so".into();
        p.label = "sc4".into();
        p.audio_in = vec!["L in".into(), "R in".into()];
        p.audio_out = vec!["L out".into(), "R out".into()];
        c.effects.push(p);
        let g = graph(&c);
        assert_eq!(g.nodes.len(), 3 + 6 * 2);
        assert!(g.links.contains(&("bypass_c5_in:Out".into(), "fx0_i2:R in".into())));
        assert!(g.links.contains(&("fx0_i2:R out".into(), "bypass_c5_out:In 1".into())));
    }

    #[test]
    fn input_chain_props_and_quoting() {
        let mut c = chain();
        c.direction = "input".into();
        c.target = "alsa_input.mic".into();
        let s = standalone(&c);
        assert!(s.contains("node.description = \"T \\\"q\\\"\""));
        assert!(s.contains("node.name = \"pwfx.t.input\""));
        assert!(s.contains("target.object = \"alsa_input.mic\""));
        assert!(s.contains("media.class = Audio/Source"));
    }

    #[test]
    fn value_changes_keep_the_layout() {
        let mut a = chain();
        a.effects.push(Effect::new("eq"));
        a.effects.push(Effect::new("gain"));
        a.effects.push(Effect::new("delay"));
        let mut b = a.clone();
        b.effects[0].bands[0].freq = 200.0;
        b.effects[0].preamp = -3.0; // off 0 dB: still the same nodes
        b.effects[1].gain_db = 2.0;
        b.effects[2].delay_ms = 25.0;
        let changed = changed_controls(&a, &b, Form::Full).expect("same layout");
        let names: Vec<&str> = changed.iter().map(|(k, _)| k.as_str()).collect();
        assert!(names.contains(&"fx0_c0_1:Freq") && names.contains(&"fx0_c1_1:Freq"));
        assert!(names.contains(&"fx0_c0_0:Gain"));
        assert!(names.contains(&"fx1_c1_0:Gain"));
        assert!(changed.contains(&("fx2_c0_0:Delay (s)".to_string(), 0.025)));
        assert_eq!(changed.len(), 8); // 4 controls x 2 channels
        assert_eq!(changed_controls(&a, &a, Form::Full), Some(vec![]));
    }

    #[test]
    fn structure_changes_need_a_restart() {
        let mut a = chain();
        a.effects.push(Effect::new("eq"));
        let mut b = a.clone();
        b.effects[0].bands[0].kind = "lowshelf".into();
        assert_eq!(changed_controls(&a, &b, Form::Full), None);
        let mut lp = a.clone();
        lp.effects[0].bands[0].kind = "lowpass".into();
        let mut b = lp.clone();
        b.effects[0].bands[0].enabled = false;
        assert_eq!(changed_controls(&lp, &b, Form::Full), None);
        let mut b = a.clone();
        b.effects.push(Effect::new("gain"));
        assert_eq!(changed_controls(&a, &b, Form::Full), None);
        let mut b = a.clone();
        b.target = "scarlett_headphones".into();
        assert_eq!(changed_controls(&a, &b, Form::Full), None);
    }

    #[test]
    fn props_param_format() {
        let p = props_param(&[("fx0_c0_1:Freq".into(), 200.0), ("fx2_c0_0:Delay (s)".into(), 0.025)]);
        assert_eq!(p, r#"{ params = [ "fx0_c0_1:Freq" 200.0 "fx2_c0_0:Delay (s)" 0.025 ] }"#);
    }

    #[test]
    fn bypass_without_restart() {
        let mut a = chain();
        a.effects.push(Effect::new("eq"));
        a.effects[0].bands[0].gain = 6.0;
        a.effects[0].preamp = -3.0;
        a.effects.push(Effect::new("gain"));
        a.effects[1].gain_db = 4.0;
        // A bypassed band: gain 0, same nodes.
        let mut b = a.clone();
        b.effects[0].bands[0].enabled = false;
        let ch = changed_controls(&a, &b, Form::Full).expect("band bypass is live");
        assert!(ch.iter().all(|(k, v)| k.ends_with(":Gain") && *v == 0.0) && ch.len() == 2);
        // A bypassed EQ and gain: everything at 0 dB, same nodes.
        let mut b = a.clone();
        b.effects[0].enabled = false;
        b.effects[1].enabled = false;
        let ch = changed_controls(&a, &b, Form::Full).expect("effect bypass is live");
        assert!(ch.iter().all(|(_, v)| *v == 0.0) && ch.len() == 6);
        // A lowpass band can't be made flat, so that EQ is removed (restart).
        let mut c = a.clone();
        c.effects[0].bands[0].kind = "lowpass".into();
        let mut d = c.clone();
        d.effects[0].enabled = false;
        assert_eq!(changed_controls(&c, &d, Form::Full), None);
        assert_eq!(graph(&d).nodes.len(), 2 + 4); // only the gain effect, and the bypass mixer
        // A disabled lowpass band is left out entirely.
        let mut d = c.clone();
        d.effects[0].bands[0].enabled = false;
        assert_eq!(graph(&d).nodes.len(), 2 + 2 + 4);
    }

    #[test]
    fn only_drop_ins_ignore_load_failures() {
        let c = chain();
        assert!(!standalone(&c).contains("libpipewire-module-filter-chain\n        flags = [ nofail ]"));
        assert!(drop_in(&c).contains("libpipewire-module-filter-chain\n        flags = [ nofail ]"));
    }

    #[test]
    fn volume_cap() {
        let mut a = chain();
        let mut cap = Effect::new("cap");
        assert!(cap.keep_on_bypass);
        cap.plugin = "/usr/lib64/ladspa/lsp-plugins-ladspa.so".into();
        cap.cap_limit_db = 75.0;
        cap.cap_offset_db = 105.0;
        cap.cap_headroom_db = 15.0;
        a.effects.push(cap.clone());
        assert_eq!(cap_levels(&cap), (-30.0, -15.0));
        let g = graph(&a);
        assert_eq!(g.ins, vec!["fx0_ag0:Input L", "fx0_ag0:Input R"]);
        assert_eq!(g.outs, vec!["fx0_lim0:Output L", "fx0_lim0:Output R"]);
        assert!(g.links.contains(&("fx0_ag0:Output R".into(), "fx0_lim0:Input R".into())));
        let text = standalone(&a);
        assert!(text.contains("http://lsp-plug.in/plugins/ladspa/autogain_stereo"));
        assert!(text.contains("\"Desired loudness level (LUFS)\" = -30"));
        assert!(text.contains("\"Weighting function\" = 1"));
        // Changing the limit is a live change of the two levels.
        let mut b = a.clone();
        b.effects[0].cap_limit_db = 85.0;
        let ch = changed_controls(&a, &b, Form::Full).expect("live");
        assert_eq!(ch.len(), 2);
        assert_eq!(ch[0], ("fx0_ag0:Desired loudness level (LUFS)".into(), -20.0));
        // Mono chains use the mono plugins; without LSP, nothing is built.
        let mut m = chain();
        m.channels = "mono".into();
        m.effects.push(cap.clone());
        assert_eq!(graph(&m).ins, vec!["fx0_ag0:Input"]);
        cap.plugin.clear();
        assert!(build_cap(&cap, "fx0", 2).nodes.is_empty());
    }

    #[test]
    fn drive_and_boost() {
        let lsp = "/usr/lib64/ladspa/lsp-plugins-ladspa.so";
        let mut a = chain();
        let mut b = Effect::new("boost");
        b.plugin = lsp.into();
        let mut d = Effect::new("drive");
        d.plugin = lsp.into();
        d.valve_plugin = "/usr/lib64/ladspa/valve_1209.so".into();
        a.effects.push(b.clone());
        a.effects.push(d.clone());
        let g = graph(&a);
        // [Bypass All: boost → valve → compressor] → autogain cap → limiter.
        assert_eq!(g.ins, vec!["bypass_c0_in:In", "bypass_c1_in:In"]);
        assert!(g.links.contains(&("bypass_c0_in:Out".into(), "fx0_ag0:Input L".into())));
        assert!(g.links.contains(&("fx0_ag0:Output L".into(), "fx1d_valve_c0:Input".into())));
        assert!(g.links.contains(&("fx1d_valve_c1:Output".into(), "fx1d_comp0:Input R".into())));
        assert!(g.links.contains(&("fx1d_comp0:Output L".into(), "bypass_c0_out:In 1".into())));
        assert!(g.links.contains(&("bypass_c0_out:Out".into(), "fx1_ag0:Input L".into())));
        assert_eq!(g.outs, vec!["fx1_lim0:Output L", "fx1_lim0:Output R"]);
        let text = standalone(&a);
        assert!(text.contains("\"Weighting function\" = 5"));
        assert!(text.contains("\"Distortion level\" = 0.3"));
        // Settings change live.
        let mut c = a.clone();
        c.effects[1].comp_ratio = 8.0;
        c.effects[0].boost_target_lufs = -16.0;
        assert_eq!(changed_controls(&a, &c, Form::Full).expect("live").len(), 2);
        // A fixed boost is a plain gain.
        b.boost_auto = false;
        assert_eq!(b.gain_db, 9.5);
        assert_eq!(build_boost(&b, "fx0", 2).nodes[0].label, "bq_highshelf");
        // Without the valve plugin, the drive is the compressor alone.
        d.valve_plugin.clear();
        assert_eq!(build_drive(&d, "fx1", 2).nodes.len(), 1);
    }

    #[test]
    fn kept_effects_stay_during_bypass_all() {
        let mut a = chain();
        for (db, keep) in [(3.0, false), (-10.0, true), (2.0, false), (-1.0, true)] {
            let mut g = Effect::new("gain");
            g.gain_db = db;
            g.keep_on_bypass = keep;
            a.effects.push(g);
        }
        let g = graph(&a);
        // Each effect that is switched off gets its own split and mixer; kept ones sit between them.
        assert_eq!(g.ins, vec!["bypass_c0_in:In", "bypass_c1_in:In"]);
        assert!(g.links.contains(&("bypass_c0_out:Out".into(), "fx1_c0_0:In".into())));
        assert!(g.links.contains(&("fx1_c0_0:Out".into(), "bypass1_c0_in:In".into())));
        assert!(g.links.contains(&("bypass1_c0_out:Out".into(), "fx3_c0_0:In".into())));
        assert_eq!(g.outs, vec!["fx3_c0_0:Out", "fx3_c1_0:Out"]);
        // Bypassing still only changes mixer gains, and leaves the kept effects alone.
        let mut b = a.clone();
        b.bypass = true;
        let ch = changed_controls(&a, &b, Form::Full).expect("still live");
        assert_eq!(ch.len(), 8);
        assert!(ch.iter().all(|(k, _)| k.starts_with("bypass")));
        // Only kept effects: nothing to bypass.
        let mut k = chain();
        let mut g = Effect::new("gain");
        g.keep_on_bypass = true;
        k.effects.push(g);
        assert!(graph(&k).nodes.iter().all(|n| !n.name.starts_with("bypass")));
    }

    #[test]
    fn bypass_all_switches_live() {
        let mut a = chain();
        let mut lim = Effect::new("ladspa");
        lim.plugin = "/usr/lib/ladspa/lsp-plugins-ladspa.so".into();
        lim.label = "limiter".into();
        lim.audio_in = vec!["Input L".into(), "Input R".into()];
        lim.audio_out = vec!["Output L".into(), "Output R".into()];
        a.effects.push(Effect::new("eq"));
        a.effects.push(lim);
        let mix = |c: &Chain| {
            let g = graph(c);
            let n = g.nodes.iter().find(|n| n.name == "bypass_c0_out").unwrap().clone();
            (n.label, n.control)
        };
        assert_eq!(mix(&a), ("mixer".into(), vec![("Gain 1".into(), 1.0), ("Gain 2".into(), 0.0)]));
        // The input reaches both the effects and the mixer's dry input.
        let g = graph(&a);
        assert!(g.links.contains(&("bypass_c0_in:Out".into(), "bypass_c0_out:In 2".into())));
        let mut b = a.clone();
        b.bypass = true;
        assert_eq!(mix(&b).1, vec![("Gain 1".into(), 0.0), ("Gain 2".into(), 1.0)]);
        // Only the mixer gains change, even with a plugin and a convolver-free chain.
        let ch = changed_controls(&a, &b, Form::Full).expect("bypass all is live");
        assert_eq!(ch.len(), 4);
        assert!(ch.iter().all(|(k, _)| k.starts_with("bypass_c")));
        assert!(changed_controls(&a, &b, Form::Compact).is_some());
        // An empty chain stays a plain passthrough.
        let mut e = chain();
        e.bypass = true;
        assert!(graph(&e).nodes.iter().all(|n| n.label == "copy"));
    }

    #[test]
    fn compact_leaves_out_what_is_off() {
        let mut a = chain();
        let mut eq = Effect::new("eq");
        eq.bands.push(EqBand { kind: "peaking".into(), freq: 200.0, gain: 3.0, q: 1.0, enabled: false });
        a.effects.push(eq);
        let mut off = Effect::new("gain");
        off.enabled = false;
        a.effects.push(off);
        let mut zero = Effect::new("gain"); // on, at 0 dB: kept
        zero.gain_db = 0.0;
        a.effects.push(zero);
        assert!(can_compact(&a));
        let full = graph_in(&a, Form::Full);
        let compact = graph_in(&a, Form::Compact);
        // Full per channel: preamp, 2 bands, off gain, 0 dB gain. Compact drops the off band and gain.
        assert_eq!(full.nodes.len(), 2 * 5 + 4);
        assert_eq!(compact.nodes.len(), 2 * 3 + 4);
        assert!(compact.links.contains(&("fx0_c0_1:Out".into(), "fx2_c0_0:In".into())));
        // Values still change live inside the compact form.
        let mut b = a.clone();
        b.effects[0].bands[0].gain = -2.0;
        assert_eq!(changed_controls(&a, &b, Form::Compact).map(|v| v.len()), Some(2));
        // Turning something back on changes the compact layout.
        let mut b = a.clone();
        b.effects[1].enabled = true;
        assert_eq!(changed_controls(&a, &b, Form::Compact), None);
        // Nothing to leave out.
        let mut c = chain();
        c.effects.push(Effect::new("eq"));
        assert!(!can_compact(&c));
    }
}
