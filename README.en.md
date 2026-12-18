# Bastion

**A simple, sober and elegant graphical interface to fully manage UFW, Fail2Ban and ClamAV — and to maintain a Debian Linux box (APT cache, logs, temporary files, trash, kernels, Snap/Flatpak/Docker) — locally or on a remote machine over SSH.**

Written in pure Rust (interface [egui](https://github.com/emilk/egui), embedded [russh](https://github.com/Eugeny/russh) SSH client), shipped as a self-contained **AppImage**. The interface speaks **eight languages: French, English, Spanish, German, Portuguese, Italian, Ukrainian and Russian** (automatic detection, changeable in the settings).

**Français** · English — [lire en français](README.md)

---

## Screenshots

**Connection** — compact window (360–720 px): navigation at the bottom, stacked cards.

![Connection screen](screenshots/connexion.png)

**Firewall** — wide window: status header, three counters, policies and logging in one card, rules table.

![Firewall screen](screenshots/pare-feu.png)

**Fail2Ban** — master/detail: jail list on the left, details and banning on the right (dark theme).

![Fail2Ban screen](screenshots/fail2ban.png)

Recommended Fail2Ban policy: what it changes, what is actually in force, and a button to apply it — here on a machine still using the stock settings.

![Fail2Ban policy](screenshots/fail2ban-politique.png)

**Antivirus** — ClamAV services, signature databases and on-demand scanning.

![Antivirus screen](screenshots/antivirus.png)

**Maintenance** — a single block: the **items to clean**, one checkbox per routine with its real measured size, and a button to run the selection. The list goes two-column in a wide window and stacks in a narrow one.

![Maintenance screen](screenshots/entretien.png)

While a pass runs, the screen becomes the work tracker: current step (spinner + timer), finished steps with the measured gain, upcoming steps, progress bar.

![Maintenance run](screenshots/entretien-sequence.png)

Once the pass is over: a one-line summary, then the **before/after** comparison carrying the figures — no value is repeated elsewhere.

![Cleanup result](screenshots/entretien-sombre.png)

In a narrow window (360 px) the list stacks and navigation moves to the bottom; there is **no top bar**: the current target lives in the sidebar footer, and the screen gets its full height.

![Maintenance in a narrow window](screenshots/entretien-etroit.png)

**Service missing** — every screen that depends on a package offers to install it, with a confirmation that states the exact packages and rules applied.

![Missing service](screenshots/installation.png)

Installing UFW on an SSH target reached on port 2222: the administration port stays open, no other.

![Installation confirmation](screenshots/installation-confirmation.png)

**Journal** — every executed command, timestamped, with its return code.

![Journal screen](screenshots/journal.png)

**Settings** — language (8), system/light/dark theme, text size, auto-refresh, shortcuts and local data.

![Settings screen](screenshots/reglages.png)

---

## Interface

One single visual grammar for the seven screens, designed to be read at a glance:

- **No top bar**: the current target (“Local (root helper)”, “user@host” or “Not connected”) is shown once, in the sidebar footer, next to the version. Refresh per card and `Ctrl+R`, settings and journal in the navigation, disconnect on the Connection screen — nothing is repeated;
- **Screen title and subtitle**, then **cards** with 13 px corners and no shadow: depth comes from colour layers (darker chrome, work background, cards);
- **Number tiles** at the top of domain screens (rules / allows / blocks, jails / banned / failures): one figure per tile, never the same information twice — maintenance reads as a check list instead, with a disk gauge and a “reclaimable” total;
- **Check list and timeline** for maintenance: one line per routine with its measure, a one-click selection, then, during the pass, the steps (done / running / upcoming) and the numeric before/after comparison;
- **Single terracotta accent** (taken from the icon); green, amber and red stay reserved for states — never decorative colour;
- **Compact mode** below 720 px: the sidebar becomes bottom navigation and secondary table columns fade out;
- **System / light / dark theme**, adjustable text size, AA contrast verified by tests.

The rationale behind every choice (personas, journeys, rejected options) is detailed in **[docs/ERGONOMIE.md](docs/ERGONOMIE.md)** (in French).

---

## Features

### UFW firewall
- Firewall state at a glance (active/inactive, service, version), enable/disable with confirmation and a single switch;
- Default policies (incoming / outgoing / routed: allow, deny, reject) and logging level gathered in one card, applied immediately;
- Rules: numbered list, instant search, add (port, range, list, service, application profile, source/destination CIDR address, insertion position, comment) with a **preview of the exact command**, delete with confirmation;
- UFW report, reload, reset (double confirmation by typing).

### Fail2Ban
- Service state (start / stop / restart / reload) and three counters: jails, banned IPs, failures;
- Jails: filterable list with aligned columns, details (failures, banned, watched files, bantime / findtime / maxretry);
- Ban / unban an IP (with undo through a notification), global list (“all banned IPs”);
- **Recommended policy for an everyday computer**: a dedicated card explaining the settings, showing the **values actually in force** (read from the `sshd` jail, therefore never a promise) and letting you (re)apply them. Four failed attempts within 10 minutes are enough to ban, the ban lasts 1 hour and **doubles on every repeat offence up to one week**, the `sshd` jail is enabled and the machine itself is never banned;
- Service logs (`journalctl -u fail2ban`) and UFW blocks (`journalctl -k --grep UFW`).

### ClamAV antivirus
- State of the `clamav-daemon` and `clamav-freshclam` services (start / restart / stop);
- Signature databases: engine, signature count, date, on-demand update;
- On-demand scan of a path (through the daemon when it runs, standalone otherwise) — read-only, no file is modified or deleted; while scanning, a red spinner and a timer, then results listed in plain text;
- `clamd` and `freshclam` logs.

### Maintenance
- Read-only **diagnosis**: free space, APT cache, systemd logs, temporary files, user trash and caches, number of removable kernels, Snap revisions, Flatpak/Docker presence; disk usage gauge;
- **Before/after comparison**: every measure is taken again after the pass, the difference is shown in plain text (green when the news is good) with the **reclaimed space**;
- **Recommended selection** (safe tasks, in order: APT cache, orphans, 30-day logs, temporary files, then trash and caches) and **every routine checkable one by one**: APT cache, orphan packages, old kernels, logs (7/14/30-day retention), temporary files, disabled Snap revisions, unused Flatpak runtimes, unused Docker data;
- **Items to clean, directly on the screen**: one checkbox per routine, its real measure (bytes, packages, kernels, revisions) and its explanation in a tooltip; “select all” and “recommended” in one click; running the selection reorders it in safety order, never in click order; with 0 selected, the button is disabled;
- **While running**: spinner, timer, current step highlighted, gain of every finished step; **afterwards**: check mark, measured gain and a summary notification;
- **Visible safeguards**: every action asks for confirmation and recalls what will be deleted and what will not. Kernels always keep the running one and the most recent; Docker volumes are never deleted; trash and caches are only offered in a local session. Full detail: **[docs/ENTRETIEN.md](docs/ENTRETIEN.md)** (in French).

### Installing the services
- If **UFW**, **Fail2Ban** or **ClamAV** is missing on the target, the relevant screen collapses to a banner offering to install it — locally as well as over SSH, without a terminal;
- The confirmation states the **exact packages** and the **settings applied**; the operation requires root and runs in front of you (spinner + timer), every command being journaled;
- **UFW: nothing beyond the strict minimum.** Incoming “deny”, outgoing “allow”, **only the SSH port of the connection** is opened (`comment 'SSH (Bastion)'`), then the firewall is enabled — in that order, and never enabled if the SSH rule failed. No other port (HTTP, SMB, mDNS…) is opened;
- Fail2Ban is enabled at boot and started; ClamAV installs `clamav`, `clamav-daemon` and `clamav-freshclam`, enabled then started (a slow start does not invalidate the installation);
- Afterwards, the probe and the screen data are reloaded automatically.

### Access
- **Local**: a single root authentication per session (polkit/`pkexec`), through a minimal helper with a strict allow-list;
- **SSH**: password or private key (with passphrase), saved profiles, optional `sudo` prefix, host key validation on first connection (TOFU) and a strong warning if it changes.

### Comfort
- **Mobile-first responsive interface**: below 720 px wide (small window, small screen), navigation moves to the bottom, tiles stack in one column and tables hide their secondary columns; above, cards form a multi-column grid and navigation becomes a sidebar (224 px);
- Default window 1040 × 820 (sidebar + two columns), resizable from 360 × 480 to the whole screen;
- Built-in journal: every executed command — and every local cleanup — is timestamped and visible (counted filters, copy a line or the whole view, confirmed clearing);
- Auto-refresh (3–60 s), success notifications that can be turned off, undo of bans/unbans;
- Non-repeating error notifications: a dismissed message (`cross` or `Escape`) does not come back on every refresh cycle — it stays visible in the status bar;
- System/light/dark theme, adjustable text size (A− / A / A+), keyboard shortcuts (`Ctrl+1…7`, `Ctrl+R`, `Ctrl+N`, `Escape`);
- Language: French, English, Spanish, German, Portuguese, Italian, Ukrainian, Russian — detected on first launch, persisted.

## Security (in short)

| Mechanism | Detail |
|---|---|
| Single root escalation | The first access to the tools starts `pkexec bastion --serve …`: **one** password prompt per session. The root helper only runs a closed list of programs and argument shapes (`ufw`, `fail2ban-client`, `systemctl`, `journalctl`, `clamscan`, `clamdscan`, and for maintenance `apt-get`, `systemd-tmpfiles`, `dpkg-query`, `du`, `df`, `uname`, `snap`, `flatpak`, `docker`), validated by a structural allow-list on both sides (interface + helper). |
| Controlled installation | The “Install” button only carries one service (`ufw`, `fail2ban`, `clamav`) and the SSH port to preserve. In the core, the sequence is frozen: `apt-get update` then `apt-get install -y --no-install-recommends` with **three exact package sets** (nothing else can be installed), the UFW policies, the SSH rule and `ufw --force enable`. A failed mandatory step stops everything: the firewall is **never** enabled without the SSH rule. |
| Fail2Ban policy written without an injection surface | The root helper accepts a **symbolic** program (`bastion-jail-policy`) taking **no argument**: it writes `/etc/fail2ban/jail.d/50-bastion.conf`, whose content and path are core constants. Atomic write (temporary + `rename`, symlinks replaced without being followed), refused if Fail2Ban is not installed, and **restricted to the local machine**: system configuration never crosses the network. |
| Maintenance without root for the user | Trash and caches belong to the user: cleaned by the interface (never by the root helper), paths checked inside `$HOME`, symlinks not followed, linked targets refused. Command details and safeguards are in **[docs/ENTRETIEN.md](docs/ENTRETIEN.md)**. |
| No shell | Locally, direct argv execution. Over SSH, every argument is POSIX-escaped (`quote_shell`, unit-tested). No injection possible. |
| Private UNIX socket | `/run/user/<uid>/bastion.sock`, permissions 0600, `SO_PEERCRED` check, automatic shutdown after inactivity. |
| Passwords | Never written to disk, wiped from memory after connecting. |
| Server keys | SHA256 fingerprint shown on first connection, remembered, strong warning if it changes. |

The complete ergonomics study (personas, journeys, design system, rejected options) is in **[docs/ERGONOMIE.md](docs/ERGONOMIE.md)** (in French).

## Usage

```bash
# Make executable, then run:
chmod +x Bastion-0.4.0-x86_64.AppImage
./Bastion-0.4.0-x86_64.AppImage
```

- **This computer** → *Connect* → enter your password once (your desktop's polkit agent);
- **SSH** → host, port, user, password or key, *Connect* (the “via sudo” option suits non-root logins).

The language is chosen in **Settings → Appearance → Language** (FR / EN / ES / DE / PT / IT / UK / RU); initial detection follows `LANG`/`LC_MESSAGES`. The theme follows the system by default, or can be forced to light/dark.

> **GLIBC** — the AppImage **only requires glibc ≥ 2.39** (checked on every packaging): it runs on Debian 13 (glibc 2.41), Ubuntu 24.04 (2.39) and later. The AppImage is built on Debian forky/sid (glibc 2.43): the few symbols re-versioned by that release (`acosf`, `asinf`, `atan2f`, `acoshf`, `coshf`, `sinhf`, `cosh`, `sinh`) are provided locally by `crates/bastion/src/glibc_compat.rs`, otherwise the binary would require `GLIBC_2.43` and fail on Debian 13 with `version 'GLIBC_2.43' not found`. `packaging/build.sh` now rejects a binary that would exceed the `TARGET_GLIBC` target (2.41 by default, overridable: `TARGET_GLIBC=2.39 ./packaging/build.sh`); building on the oldest target distribution remains the best guarantee.

## Building from source

```bash
# Requirements: Rust (rustup), gcc (build-essential package)
cargo build --release            # binary: target/release/bastion
cargo test --offline             # 130 tests: parsers, allow-list, maintenance, protocol, i18n, layout, contrast
cargo check --offline            # no warning expected
# Two tests are ignored by default, including the screenshot harness (below).

# Full AppImage:
./packaging/build.sh             # → dist/Bastion-<version>-x86_64.AppImage
```

The README screenshots are produced by an ignored test that rasterises the interface off-screen (no graphical server required):

```bash
cargo test --offline --bin bastion captures -- --ignored --nocapture
# → /tmp/bastion-snapshots/*.png
```

## Architecture

```
crates/
├── bastion-core/         # No graphical dependency — testable in isolation
│   ├── exec.rs           # CommandSpec + allow-list + shell escaping
│   ├── ufw.rs            # ufw commands + parsers (status verbose/numbered…)
│   ├── fail2ban.rs       # fail2ban-client commands + tolerant parsers
│   ├── clamav.rs         # clamd/freshclam commands + parsers
│   ├── maintenance.rs    # Maintenance: diagnosis, routines, kernel policy
│   ├── local.rs          # Direct root transport
│   ├── helper.rs         # Root helper (UNIX socket server + client)
│   ├── ssh.rs            # russh transport (TOFU, sudo, password/key auth)
│   ├── op.rs             # High-level operations (Op → OpResult)
│   └── model.rs          # Rules, jails, states…
└── bastion/              # egui interface
    ├── app.rs            # State, worker events, pending operations, shortcuts
    ├── worker.rs         # Async thread ↔ UI (journals every command)
    ├── theme.rs          # Light/dark palettes (3 layers), text/space/shape scales
    ├── components.rs     # Design system: cards, buttons, tiles, fields, switch, tables
    ├── modal.rs          # Confirmations, rule creation, host key…
    ├── toast.rs          # Notifications anchored above the status bar
    ├── glibc_compat.rs   # GLIBC shim: the AppImage only requires 2.39
    ├── i18n/             # FR / EN / ES / DE / PT / IT / UK / RU translations, detection
    ├── snapshots.rs      # Screenshot harness (rasteriser + PNG, 26 cases)
    └── ui/               # 7 screens (connection, firewall, fail2ban, antivirus, maintenance, journal, settings)
```

## Known limitations (v1)

- No drag-and-drop reordering of rules (insertion at an available position);
- No form-based editing of `jail.local` (management through the official commands only);
- System logging over SSH assumes `systemd` on the target;
- The AppImage requires glibc ≥ 2.39; on an older distribution (Debian 12, glibc 2.36), rebuild with `packaging/build.sh` on the target.

## License

GPL-3.0 — see [LICENSE](LICENSE). [IBM Plex](https://github.com/IBM/plex) fonts (OFL) and [Material Icons](https://github.com/google/material-design-icons) (Apache 2.0) are embedded with their respective licenses.
