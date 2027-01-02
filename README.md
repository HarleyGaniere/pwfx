# pwfx

A desktop app for adding equalizers, impulse responses (convolution) and
LADSPA/LV2 plugins to PipeWire devices.

pwfx is an independent project. It is not made by or affiliated with the
PipeWire project.

It is written in Rust, with a Qt Quick (QML) interface built on
[CXX-Qt](https://github.com/KDAB/cxx-qt). On KDE Plasma the controls use
the Breeze desktop style and your color scheme.

## What it does

You create **effect chains**:

- **Output chain**: a new virtual speaker. Audio you play to it goes through the
  effects and then to the real output device you choose (or the default one).
- **Input chain**: a new virtual microphone. It records from a real input
  through the effects.

Each chain holds any number of effects, applied from top to bottom:

| Effect | What it does |
| --- | --- |
| Equalizer | Parametric EQ (peaking, shelves, low/high pass, notch, band pass, all pass) with a live response graph. Imports and exports EqualizerAPO / AutoEq `ParametricEQ.txt` files. Has a 10-band graphic preset. |
| Impulse response | Convolution with a WAV/FLAC/… file: room or headphone correction, reverb, HRTF. Stereo files give each channel its own response. |
| Gain | Flat gain in dB. |
| Delay | Delay in ms, e.g. for lip-sync. |
| LADSPA plugin | Any installed LADSPA plugin. The browser reads the plugin's ports, control ranges and defaults directly. |
| LV2 plugin | Any LV2 plugin. The browser uses `lv2ls`/`lv2info` (lilv utilities); you can also enter the URI and ports by hand. |

Untick an effect to bypass it. Use the arrows to reorder.

## How it works

Every chain is a PipeWire `libpipewire-module-filter-chain` graph:

- The app's settings: `~/.config/pwfx/pwfx.json`
- Saved impulse responses: `~/.config/pwfx/ir/`. Files chosen with
  **Browse…** are copied there (unless you untick that), so a chain keeps
  working if the original is moved or deleted. Files you put there yourself
  show up in the **Saved** list.
- **Bypass All** (Ctrl+B) plays a chain's input without its effects, to
  compare. Each channel has a split before the effects and a mixer after
  them, so switching only changes two mixer gains in the running chain: no
  restart and no gap. The effects keep running while bypassed.
  Effects ticked **Keep on bypass**, such as a volume cap or a limiter, stay
  in the path during Bypass All, so comparing never skips what protects your
  ears.
- **Volume cap** (Add → Volume cap) keeps the average level under a limit in
  dB(A), with a set allowance for peaks. It only turns down, never up, and
  stays on during Bypass All. It uses LSP Autogain, measuring A-weighted like
  a sound level meter, then LSP Limiter, so it needs LSP Plugins (LADSPA).
  **Calibrate…** plays pink noise straight to the chain's device: measure it
  with a sound level meter set to dB(A), enter the reading, and the limit
  means real dB(A) at your ears as long as the volume knobs stay put.
- **Boost** (Add → Boost) raises quiet music toward a loudness target, by up
  to a set amount (LSP Autogain), or adds a fixed gain, like a volume booster.
- **Drive & cap** (Add → Drive & cap) is valve saturation (swh-plugins) and
  LSP Compressor, then a volume cap, with only their main settings. Bypass All
  switches off the drive and compressor and keeps the cap.
- **Levels** shows peak meters for what goes into a chain and what reaches
  its device. The red **CLIP** light comes on, and stays on until clicked,
  when the output reaches 0 dBFS, where it is clipped on its way to the
  device. The amber **OVER** light shows input above 0 dBFS, which is fine
  inside a chain, since effects work in floating point. The meters record
  with `pw-record` as passive streams, only while they are shown.
- Presets: `~/.config/pwfx/presets/`. **Presets…** next to an effect's name
  saves or loads that effect's settings; presets for a plugin only show for
  that plugin. **More → Chain Presets…** saves or loads a chain's whole list
  of effects, keeping the chain's name, device and Active setting. **Import…**
  and **Export…** there move chain presets as files, to back them up or
  share them; importing a whole `pwfx.json` adds each of its chains.
- Generated PipeWire config per chain: `~/.config/pwfx/chains/<id>.conf`
- A systemd user unit template: `~/.config/systemd/user/pwfx@.service`

Ticking **Active** enables and starts `pwfx@<id>.service`. It runs
`pipewire -c <chain>.conf` next to your main PipeWire daemon and starts with
PipeWire every time you log in.

In the equalizer, drag a point on the graph to change that band's
frequency and gain, scroll over it to change its Q, and double-click empty
space to add a band there.

**Apply** sends your changes to the running chain. Changed values (EQ
frequency, gain and Q, preamp, gain, delay time, plugin controls) are set
while it plays, with no gap in the sound. Changes to what the chain is made of
(adding, removing or moving an effect or band, a different filter type, a
new impulse response, the target device or channels) restart that chain.
Bypassing an EQ band, an equalizer, a gain or a delay doesn't, unless the
equalizer has an active low pass, high pass, notch, band pass or all pass
band. Bypassing a plugin or convolver does.

Effects and bands you turn off first stay in the running chain at 0 dB, so
turning them off and on is instant. They still use a little CPU. Once no app
has been connected to the chain for about 5 seconds, it is restarted without
them, which can't be heard and moves no apps. After that, turning one back
on restarts the chain. That causes a short gap, and apps playing to it may need moving back.
**Apply automatically** applies shortly after every edit, which is handy
while tuning an EQ.

**More → Show Generated Configuration** shows the exact config. **More → Save
as Drop-in** exports it for `~/.config/pipewire/pipewire.conf.d/` if you would
rather load it inside the main daemon. Don't also keep the chain active in that case.

**Make Default** makes the running chain the default output or input device
(through `wpctl`, or `pactl` as a fallback).

## Flatpak

This is the easiest way to install on Fedora Kinoite, Silverblue and other
atomic systems, and works on any distribution. You need Flathub:

```bash
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
```

The quickest way is a release: download `pwfx.flatpak` from the
[latest release](https://github.com/HarleyGaniere/pwfx/releases/latest), then
install it from the folder you saved it to:

```bash
flatpak install --user pwfx.flatpak
```

To build it yourself instead, install the builder:

```bash
flatpak install --user flathub org.flatpak.Builder
```

Then build and install from the repository folder:

```bash
git clone https://github.com/HarleyGaniere/pwfx.git
```

```bash
cd pwfx
```

```bash
flatpak run org.flatpak.Builder --user --install --install-deps-from=flathub --force-clean build-dir flatpak/io.github.HarleyGaniere.pwfx.yml
```

Run it from the menu (**pwfx**) or with:

```bash
flatpak run io.github.HarleyGaniere.pwfx
```

Every push also builds a bundle on GitHub Actions (**Actions → Flatpak →
Artifacts**). Install a downloaded bundle with:

```bash
flatpak install --user pwfx.flatpak
```

About the sandbox: the chains run as PipeWire processes on the host, under
systemd user services. The app therefore uses `flatpak-spawn --host` to run
`pw-dump`, `wpctl`, `systemctl --user`, `journalctl` and the lilv tools. That
permission (`org.freedesktop.Flatpak`) means the sandbox does not really
confine the app. The app also reads your home folder (for impulse response
files) and the system's `/usr` (for LADSPA plugins), and writes only
`~/.config/pwfx` and `~/.config/systemd/user`. Configs are shared with a
non-Flatpak install. A LADSPA plugin that needs libraries the KDE runtime
lacks won't show in the plugin browser. You can still add it by typing its
path, label and port names.

After changing dependencies in `Cargo.lock`, regenerate the offline crate list:

```bash
python3 flatpak/cargo-sources.py
```

## Building

You need Rust (stable), Qt 6 with Qt Quick, and a C++ compiler. The compiler
is needed because Qt itself is C++ and CXX-Qt generates binding code at build
time; there is no C or C++ source in this project.

On Fedora Kinoite or Silverblue, build inside a toolbox (`toolbox create`,
then `toolbox enter`) with the Fedora packages below, then run the binary on
the host. Or use the Flatpak above.

Arch:

```bash
sudo pacman -S rust qt6-base qt6-declarative
```

Fedora:

```bash
sudo dnf install cargo gcc-c++ qt6-qtbase-devel qt6-qtdeclarative-devel
```

Debian / Ubuntu / KDE neon:

```bash
sudo apt install cargo g++ qt6-base-dev qt6-declarative-dev qml6-module-qtquick-controls qml6-module-qtquick-dialogs qml6-module-qtquick-layouts qml6-module-qtquick-templates qml6-module-qtquick-window qml6-module-qtqml-workerscript
```

Build:

```bash
cargo build --release
```

If the build finds Qt 5 instead of Qt 6, point it at Qt 6's qmake:

```bash
QMAKE=qmake6 cargo build --release
```

Run it:

```bash
./target/release/pwfx
```

Install it for your user, with a menu entry:

```bash
cargo install --path .
```

```bash
install -Dm644 data/io.github.HarleyGaniere.pwfx.desktop ~/.local/share/applications/io.github.HarleyGaniere.pwfx.desktop
```

```bash
install -Dm644 data/io.github.HarleyGaniere.pwfx.svg ~/.local/share/icons/hicolor/scalable/apps/io.github.HarleyGaniere.pwfx.svg
```

`cargo install` puts `pwfx` in `~/.cargo/bin`, which must be on your `PATH`
for the menu entry to work.

Run the tests:

```bash
cargo test
```

### Runtime requirements

- PipeWire ≥ 0.3.60 with the filter-chain module, and a systemd user session
- On Plasma the Breeze look comes from `qqc2-desktop-style`, which Plasma
  already installs. Elsewhere the app falls back to Qt's Fusion style.
- Optional: LADSPA plugins (e.g. `swh-plugins`, `calf`, `bs2b-ladspa`); LV2
  plugins plus the lilv utilities (`lilv-utils` / `lilv`) for the LV2 browser
- For a limiter (keeps loud audio from getting louder than a set level):
  the Fast Lookahead Limiter from `swh-plugins` (LADSPA, settings in dB), or
  the LSP Limiter from Linux Studio Plugins (`lsp-plugins`, more modes; its
  threshold is a linear gain, 0.5 ≈ −6 dB, and turn **Gain boost** off if it
  should only turn audio down)

## Troubleshooting

- **Chain shows "Failed"**: open **More → Show Service Log**. A missing IR file
  or a wrong plugin port name is the usual cause.
- **LV2 plugins don't work**: PipeWire's LV2 support is often a separate
  package, and without it a chain with an LV2 plugin can't start. pwfx warns
  about this in the LV2 editor and plugin list. On Fedora, find the package
  with `dnf search pipewire lv2`.
- **Watch every chain's service**:

  ```bash
  journalctl --user -u 'pwfx@*' -f
  ```

- **Remove everything**: delete each chain in the app (this stops and disables its
  service), then remove `~/.config/pwfx` and `~/.config/systemd/user/pwfx@.service`.

## Code layout

| Path | Contents |
| --- | --- |
| `src/model.rs` | Chains and effects, stored as JSON |
| `src/confgen.rs` | Builds the filter-chain graph and PipeWire config |
| `src/pipewire.rs` | Device list (`pw-dump`), default device, systemd service control |
| `src/plugins.rs` | LADSPA scanning (loads plugin libraries directly, or reads them with the host's `analyseplugin` in Flatpak when they don't load there), LV2 via lilv tools, audio file channel detection |
| `src/presets.rs` | Effect and chain presets |
| `src/eq.rs` | EQ frequency response and EqualizerAPO / AutoEq import/export |
| `src/host.rs` | Running host programs and mapping host paths, also from inside Flatpak |
| `src/bridge.rs` | The `Backend` object the QML interface talks to |
| `qml/` | The interface |
| `data/` | Desktop entry, icon, AppStream metainfo |
| `flatpak/` | Flatpak manifest and offline crate list |

## Notes

- The response graph is computed at 48 kHz using standard biquad formulas.
- The preamp and Gain effects use a 0 Hz high shelf. This is the usual way to
  get a flat gain from the builtin filter-chain filters, and works on all
  PipeWire versions.
- A plugin with N audio inputs/outputs is instanced once per group of N
  channels. For example, a stereo compressor on a 5.1 chain gets 3 instances.

## License

pwfx is free software: you can redistribute it and/or modify it under the
terms of the GNU General Public License as published by the Free Software
Foundation, either version 3 of the License, or (at your option) any later
version. See [LICENSE](LICENSE).
