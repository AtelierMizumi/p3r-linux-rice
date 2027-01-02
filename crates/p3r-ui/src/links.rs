//! Social Link: joining, leaving and forgetting networks, and what the page says meanwhile.
use crate::camp::{CampCommand, CampEvent, CampOutcome, CampSnapshot, CampState};
use p3r_actions::camp::{wifi_lock, CommuSnapshot, SavedConnection, Secret, Warp, WarpState, WifiAp, WifiJoin, WifiLock, WRONG_PASSWORD};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ask {
    Leave,
    Forget,
}

/// The password being typed.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    ssid: String,
    text: Secret,
    shown: bool,
}

/// How the last command for a connection ended.
#[derive(Debug, Clone)]
struct Ended {
    name: String,
    /// Of the profile, where the command was about one: a name may be there twice.
    uuid: Option<String>,
    error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Links {
    pub(crate) entry: Option<Entry>,
    /// The question that the same key answers when it is pressed again.
    ask: Option<Ask>,
    ended: Option<Ended>,
    /// The owner asked for a search and it is still going on.
    scanning: bool,
    /// Something was pressed that has to wait for a command still running.
    pub(crate) waiting: bool,
    /// Networks that the last readings did not have, and how many of them.
    missed: Vec<(String, u8)>,
}

/// A search often misses a network that is there: its row goes only after this many readings without it.
const MISSES: u8 = 3;

impl Links {
    /// The cursor has gone to another row or page.
    pub(crate) fn left_row(&mut self) {
        self.entry = None;
        self.ask = None;
    }

    pub(crate) fn forget_end(&mut self) {
        self.ended = None;
    }

    fn error_of(&self, name: &str) -> Option<&str> {
        self.ended.as_ref().filter(|e| e.name == name)?.error.as_deref()
    }
}

/// A WPA password has 8 to 63 letters, or 64 when it is the key itself.
fn long_enough(password: &str) -> bool {
    (8..=64).contains(&password.len())
}

fn profile_in(cmd: &CampCommand) -> Option<String> {
    match cmd {
        CampCommand::SetConnectionActive { uuid, .. } | CampCommand::Forget { uuid, .. } => Some(uuid.clone()),
        _ => None,
    }
}

/// Whether a command for the profile `about` is meant by a card for the profile `card`; one of them may not say.
fn same(about: &Option<String>, card: Option<&str>) -> bool {
    about.as_deref().zip(card).is_none_or(|(a, c)| a == c)
}

fn profile_of<'a>(s: &'a CommuSnapshot, ap: &WifiAp) -> Option<&'a SavedConnection> {
    s.connections.iter().find(|c| Some(&c.uuid) == ap.saved.as_ref())
}

/// Keeps the rows where they are: `new` in the order of `old`, what was not there before at the end.
fn in_old_order<T>(old: &[T], new: &mut [T], key: impl Fn(&T) -> &str) {
    new.sort_by_key(|n| old.iter().position(|o| key(o) == key(n)).unwrap_or(usize::MAX));
}

/// The name of the row that switches Cloudflare WARP.
pub(crate) const WARP: &str = "WARP";

/// The last row of the saved ones: what this page cannot do is in the system's own window.
pub(crate) const MORE: &str = "More";

/// Rows above the saved networks: the radio, and WARP where there is one.
pub(crate) fn switches(s: &CommuSnapshot) -> usize {
    1 + s.warp.is_some() as usize
}

/// The usual line on the card of WARP.
pub(crate) fn warp_line(w: &Warp) -> String {
    match w.state {
        WarpState::On => "Connected".into(),
        WarpState::Connecting => "Connecting…".into(),
        WarpState::Stopped => "Its service is not running".into(),
        WarpState::Off if w.reason.is_empty() => "Off".into(),
        WarpState::Off => format!("Off. {}", w.reason),
    }
}

impl CampState {
    fn links_snapshot(&self) -> Option<&CommuSnapshot> {
        match self.snapshot() {
            CampSnapshot::Commu(s) => Some(s),
            _ => None,
        }
    }

    /// A password is being typed: every letter belongs to it.
    pub fn typing(&self) -> bool {
        self.links.entry.is_some()
    }

    /// A question waits for the same key once more.
    pub fn asks_again(&self) -> bool {
        self.links.ask.is_some()
    }

    pub fn type_text(&mut self, text: &str) {
        if let Some(e) = &mut self.links.entry {
            e.text.0.extend(text.chars().filter(|c| !c.is_control()));
        }
    }

    pub fn erase(&mut self, all: bool) {
        if let Some(e) = &mut self.links.entry {
            if all {
                e.text.0.clear();
            } else {
                e.text.0.pop();
            }
        }
    }

    /// Shows the password being typed, or hides it again.
    pub fn show_password(&mut self) {
        if let Some(e) = &mut self.links.entry {
            e.shown = !e.shown;
        }
    }

    pub fn set_scanning(&mut self, on: bool) {
        self.links.scanning = on;
    }

    /// A command for a connection has ended. Says whether this page tells how.
    pub fn finish(&mut self, cmd: &CampCommand, result: &Result<(), String>) -> bool {
        let Some(name) = self.link_name(cmd) else { return false };
        let joined = matches!(cmd, CampCommand::ConnectWifi(_) | CampCommand::SetWarp(true) | CampCommand::SetConnectionActive { up: true, .. } | CampCommand::SetBluetooth { connect: true, .. });
        self.links.ended = match result {
            Err(e) => Some(Ended { name, uuid: profile_in(cmd), error: Some(e.clone()) }),
            Ok(()) if joined => Some(Ended { name, uuid: profile_in(cmd), error: None }),
            Ok(()) => None,
        };
        true
    }

    /// What a command is about, by the name on its card.
    pub(crate) fn link_name(&self, cmd: &CampCommand) -> Option<String> {
        let s = self.links_snapshot()?;
        match cmd {
            CampCommand::ConnectWifi(j) => Some(j.ssid.clone()),
            CampCommand::SetConnectionActive { name, .. } | CampCommand::Forget { name, .. } => Some(name.clone()),
            CampCommand::SetBluetooth { mac, .. } => s.bluetooth.iter().find(|b| b.mac == *mac).map(|b| b.name.clone()),
            CampCommand::SetWifi(_) => Some("Wi-Fi".into()),
            CampCommand::SetWarp(_) => Some(WARP.into()),
            _ => None,
        }
    }

    /// A reading made while the page is open. Rows stay where they are, so that nothing slides under the pointer.
    pub fn update_live(&mut self, new: CampSnapshot) {
        let CampSnapshot::Commu(mut new) = new else { return self.update_snapshot(new) };
        let Some(old) = self.links_snapshot().cloned() else { return };
        let missed = std::mem::take(&mut self.links.missed);
        if new.wifi_enabled != Some(false) {
            for ap in &old.wifi_aps {
                if new.wifi_aps.iter().any(|a| a.ssid == ap.ssid) {
                    continue;
                }
                let n = 1 + missed.iter().find(|m| m.0 == ap.ssid).map_or(0, |m| m.1);
                // The one that a password is being typed for stays in any case.
                if n < MISSES || self.links.entry.as_ref().is_some_and(|e| e.ssid == ap.ssid) {
                    let saved = ap.saved.clone().filter(|u| new.connections.iter().any(|c| c.uuid == *u));
                    new.wifi_aps.push(WifiAp { in_use: false, saved, ..ap.clone() });
                    self.links.missed.push((ap.ssid.clone(), n.min(MISSES)));
                }
            }
        }
        in_old_order(&old.wifi_aps, &mut new.wifi_aps, |a| &a.ssid);
        in_old_order(&old.connections, &mut new.connections, |c| &c.uuid);
        in_old_order(&old.bluetooth, &mut new.bluetooth, |b| &b.mac);
        // What is true now counts more than how a command ended.
        if let Some(e) = &self.links.ended {
            let on = is_on(&new, e);
            if on != e.error.is_none() && (on || e.error.is_none()) {
                self.links.ended = None;
            }
        }
        let at = row_key(&old, self.tab(), self.selected());
        let to = at.as_ref().and_then(|k| (0..row_total(&new, self.tab())).find(|i| row_key(&new, self.tab(), *i).as_ref() == Some(k)));
        if to.is_none() {
            self.links.left_row();
            self.shut_detail();
        }
        self.update_snapshot(CampSnapshot::Commu(new));
        if let Some(to) = to {
            self.put_cursor(to);
        }
    }

    pub(crate) fn apply_link(&mut self, ev: CampEvent) -> CampOutcome {
        let asked = self.links.ask.take();
        let Some(s) = self.links_snapshot() else { return CampOutcome::None };
        // A field with a password in it must not be lost to a command that could not start.
        if self.busy().is_some() {
            self.links.waiting = true;
            return CampOutcome::None;
        }
        let (tab, i) = (self.tab(), self.selected());
        let ap = s.wifi_aps.get(i).filter(|_| tab == 1);
        let con = if tab == 1 { ap.and_then(|a| profile_of(s, a)) } else { i.checked_sub(switches(s)).and_then(|i| s.connections.get(i)) };

        if ev == CampEvent::Delete {
            let Some(c) = con.filter(|c| !c.uuid.is_empty()) else { return CampOutcome::None };
            let cmd = CampCommand::Forget { name: c.name.clone(), uuid: c.uuid.clone() };
            return self.sure(asked, Ask::Forget, cmd);
        }
        if tab == 0 {
            return if i == 0 {
                CampOutcome::Run(s.wifi_enabled.map_or(CampCommand::Refresh { rescan_wifi: true }, |on| CampCommand::SetWifi(!on)))
            } else if let Some(w) = s.warp.as_ref().filter(|_| i == 1) {
                CampOutcome::Run(CampCommand::SetWarp(matches!(w.state, WarpState::Off | WarpState::Stopped)))
            } else if let Some(c) = con {
                CampOutcome::Run(CampCommand::SetConnectionActive { name: c.name.clone(), uuid: c.uuid.clone(), up: !c.active })
            } else if let Some(b) = s.bluetooth.get(i - switches(s) - s.connections.len()) {
                CampOutcome::Run(CampCommand::SetBluetooth { mac: b.mac.clone(), connect: !b.connected })
            } else {
                CampOutcome::Run(CampCommand::OpenNetworkSettings)
            };
        }
        let Some(ap) = ap else { return CampOutcome::None };
        if ap.in_use {
            // Its profile may not say which network it is for; then the Wi-Fi profile in use is the one.
            let Some(c) = con.or_else(|| s.connections.iter().find(|c| c.active && c.conn_type == "802-11-wireless")) else {
                return CampOutcome::Run(CampCommand::Refresh { rescan_wifi: true });
            };
            let cmd = CampCommand::SetConnectionActive { name: c.name.clone(), uuid: c.uuid.clone(), up: false };
            return self.sure(asked, Ask::Leave, cmd);
        }
        let mut join = WifiJoin { ssid: ap.ssid.clone(), security: ap.security.clone(), saved: ap.saved.clone(), password: None };
        let lock = wifi_lock(&ap.security);
        if let Some(e) = &self.links.entry {
            if !long_enough(&e.text.0) {
                return CampOutcome::None;
            }
            join.password = self.links.entry.take().map(|e| e.text);
            return CampOutcome::Run(CampCommand::ConnectWifi(join));
        }
        let wrong = self.links.error_of(&ap.ssid) == Some(WRONG_PASSWORD);
        match lock {
            WifiLock::Password if wrong || join.saved.is_none() => {
                self.links.entry = Some(Entry { ssid: join.ssid, text: Secret(String::new()), shown: false });
                CampOutcome::None
            }
            WifiLock::Other if join.saved.is_none() => CampOutcome::None,
            _ => CampOutcome::Run(CampCommand::ConnectWifi(join)),
        }
    }

    fn sure(&mut self, asked: Option<Ask>, ask: Ask, cmd: CampCommand) -> CampOutcome {
        if asked == Some(ask) {
            return CampOutcome::Run(cmd);
        }
        self.links.ask = Some(ask);
        CampOutcome::None
    }

    /// What is going on right now, or `None` when nothing is. The second value is true for a failure.
    pub(crate) fn link_line(&self) -> (String, bool) {
        let Some(s) = self.links_snapshot() else { return Default::default() };
        let l = &self.links;
        if l.waiting && self.busy().is_some_and(|c| self.link_name(c).is_none()) {
            return ("One moment, something else is still running…".into(), false);
        }
        if let Some((cmd, name)) = self.busy().and_then(|c| Some((c, self.link_name(c)?))) {
            let line = match cmd {
                CampCommand::SetWifi(on) => format!("Turning Wi-Fi {}…", if *on { "on" } else { "off" }),
                CampCommand::SetWarp(false) | CampCommand::SetConnectionActive { up: false, .. } | CampCommand::SetBluetooth { connect: false, .. } => format!("Disconnecting from {name}…"),
                CampCommand::Forget { .. } => format!("Forgetting {name}…"),
                _ => format!("Connecting to {name}…"),
            };
            return (line, false);
        }
        if let Some(e) = &l.entry {
            return (format!("Password for {}, at least 8 characters", e.ssid), false);
        }
        if l.scanning {
            return ("Looking for networks…".into(), false);
        }
        let used = s.wifi_aps.iter().find(|a| a.in_use);
        let place = s.address.as_ref().map(|a| format!(", {a}")).unwrap_or_default();
        match &l.ended {
            Some(Ended { name, error: Some(e), .. }) => return (format!("{name}: {e}"), true),
            Some(Ended { name, error: None, .. }) => {
                let wifi = used.is_some_and(|a| a.ssid == *name || profile_of(s, a).is_some_and(|c| c.name == *name));
                return (format!("Connected to {name}{}", if wifi { &place } else { "" }), false);
            }
            None => {}
        }
        let line = if let Some(a) = used {
            format!("{}{place}", a.ssid)
        } else if let Some(c) = s.connections.iter().find(|c| c.active && matches!(c.conn_type.as_str(), "802-3-ethernet" | "802-11-wireless")) {
            c.name.clone()
        } else if s.wifi_enabled == Some(false) {
            "Wi-Fi is off".into()
        } else {
            "Not connected".into()
        };
        let warp = match s.warp.as_ref().map(|w| w.state) {
            Some(WarpState::On) => ", WARP on",
            Some(WarpState::Connecting) => ", WARP is connecting",
            _ => "",
        };
        (line + warp, false)
    }

    /// What the card called `name` says instead of its usual line.
    pub(crate) fn card_event(&self, name: &str, uuid: Option<&str>, selected: bool) -> Option<String> {
        if let Some(cmd) = self.busy().filter(|c| self.link_name(c).as_deref() == Some(name) && same(&profile_in(c), uuid)) {
            return Some(
                match cmd {
                    CampCommand::SetWifi(on) => if *on { "Turning on…" } else { "Turning off…" },
                    CampCommand::SetWarp(false) | CampCommand::SetConnectionActive { up: false, .. } | CampCommand::SetBluetooth { connect: false, .. } => "Disconnecting…",
                    CampCommand::Forget { .. } => "Forgetting…",
                    _ => "Connecting…",
                }
                .into(),
            );
        }
        match (&self.links.entry, self.links.ask) {
            (Some(e), _) if selected => {
                return Some(match e.text.0.chars().count() {
                    0 => "Type the password".into(),
                    n if e.shown => e.text.0.chars().skip(n.saturating_sub(28)).collect(),
                    n => "•".repeat(n.min(28)),
                })
            }
            (_, Some(Ask::Leave)) if selected => return Some("Enter again disconnects".into()),
            (_, Some(Ask::Forget)) if selected => return Some("Del again forgets it".into()),
            _ => {}
        }
        self.links.ended.as_ref().filter(|e| e.name == name && same(&e.uuid, uuid))?.error.clone()
    }

    /// The usual line on the card of a network in reach.
    pub(crate) fn wifi_line(&self, ap: &WifiAp) -> String {
        let portal = self.links_snapshot().is_some_and(|s| s.portal);
        match (ap.in_use, &ap.saved, wifi_lock(&ap.security)) {
            (true, ..) if portal => "Connected, sign in with the browser".into(),
            (true, ..) => format!("Connected, {}", ap.band().unwrap_or(&ap.security)),
            (_, Some(_), _) => format!("Saved, {}", ap.security),
            (_, _, WifiLock::Open) => "Open, no password".into(),
            (_, _, WifiLock::Password) => format!("{}, needs a password", ap.security),
            (_, _, WifiLock::Other) => "Needs a login this menu cannot give".into(),
        }
    }

    /// The keys that do something for the selected row.
    pub(crate) fn link_keys(&self) -> Vec<(&'static str, &'static str)> {
        if let Some(e) = &self.links.entry {
            return vec![("Tab", if e.shown { "Hide" } else { "Show" }), ("Enter", "Connect"), ("Esc", "Close")];
        }
        let Some(s) = self.links_snapshot() else { return Vec::new() };
        let i = self.selected();
        let (does, saved) = if self.tab() == 1 {
            let ap = s.wifi_aps.get(i);
            (if ap.is_some_and(|a| a.in_use) { "Disconnect" } else { "Connect" }, ap.is_some_and(|a| a.saved.is_some()))
        } else {
            (if i + 1 == row_total(s, 0) { "Open" } else { "Switch" }, (switches(s)..switches(s) + s.connections.len()).contains(&i))
        };
        let open = self.detail().is_open();
        let mut keys = if open { vec![("\u{2190} \u{2192}", "Turn over"), ("Enter", does)] } else { vec![("Tab", "Page"), ("Enter", does)] };
        if !open && self.has_detail(i) {
            keys.push(("Space", "Look closer"));
        }
        if saved {
            keys.push(("Del", "Forget"));
        }
        keys.extend([("R", "Scan"), ("Esc", if open { "List" } else { "Back" })]);
        keys
    }
}

/// One row of Social Link with all there is to tell about it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Link {
    pub name: String,
    /// From 0, the Fool.
    pub arcana: usize,
    pub kind: String,
    /// 1 to 10, and of what.
    pub rank: Option<(usize, &'static str)>,
    /// Said in place of a rank.
    pub word: &'static str,
    pub on: bool,
    pub facts: Vec<(&'static str, String)>,
    /// What it is, and what Enter does to it.
    pub about: String,
    pub does: String,
}

/// The first sentence, and the rest.
fn told(all: &str) -> (String, String) {
    all.split_once(". ").map_or((all.into(), String::new()), |(a, b)| (format!("{a}."), b.into()))
}

/// The arcana a row stands under. After the last one they begin again.
pub(crate) fn arcana_of(row: usize) -> usize {
    row % 21
}

fn tenths(pct: u8) -> usize {
    (pct as usize).div_ceil(10).clamp(1, 10)
}

impl CampState {
    pub(crate) fn link(&self, row: usize) -> Option<Link> {
        let s = self.links_snapshot()?;
        let arcana = arcana_of(row);
        let word = |on: bool| if on { "ON" } else { "OFF" };
        let yes = |b: bool| if b { "Yes" } else { "No" }.to_string();
        if self.tab() == 1 {
            let a = s.wifi_aps.get(row)?;
            let mut facts = vec![("Signal", format!("{}%", a.signal)), ("Security", if a.security.is_empty() || a.security == "--" { "None".into() } else { a.security.clone() })];
            facts.extend(a.band().map(|b| ("Band", b.to_string())));
            facts.push(("Saved", yes(a.saved.is_some())));
            facts.extend(s.address.clone().filter(|_| a.in_use).map(|ip| ("Address", ip)));
            let about = match (a.in_use, &a.saved, wifi_lock(&a.security)) {
                (true, ..) if s.portal => "This is the network in use, but it wants you to sign in with the browser first.",
                (true, ..) => "This is the network in use. Enter disconnects it.",
                (_, _, WifiLock::Other) if a.saved.is_none() => "It asks for a name and a password, which this menu cannot give. Use the network settings.",
                (_, Some(_), _) => "You have been here before, so the password is known. Enter connects.",
                (_, _, WifiLock::Open) => "An open network: anyone can join. Enter connects, but others near can listen.",
                _ => "You have not been here before. Enter asks for the password and connects.",
            };
            return Some(Link { name: a.ssid.clone(), arcana, kind: "Wi-Fi in reach".into(), rank: Some((tenths(a.signal), "SIGNAL")), word: word(a.in_use), on: a.in_use, facts, about: told(about).0, does: told(about).1 });
        }
        if row == 0 {
            let on = s.wifi_enabled == Some(true);
            let mut facts = vec![("In reach", s.wifi_aps.len().to_string())];
            facts.extend(s.wifi_aps.iter().find(|a| a.in_use).map(|a| ("In use", a.ssid.clone())));
            let about = if on { "The radio of this computer. Enter turns it off." } else { "The radio is off, so no network can be found. Enter turns it on." };
            return Some(Link { name: "Wi-Fi".into(), arcana, kind: "Switch".into(), rank: None, word: word(on), on, facts, about: told(about).0, does: told(about).1 });
        }
        if let Some(w) = s.warp.as_ref().filter(|_| row == 1) {
            let on = w.state == WarpState::On;
            let about = if on { "Traffic leaves this computer through Cloudflare. Enter turns it off." } else { "A tunnel of Cloudflare for all traffic. Enter turns it on." };
            return Some(Link { name: WARP.into(), arcana, kind: "Tunnel".into(), rank: None, word: word(on), on, facts: vec![("State", warp_line(w))], about: told(about).0, does: told(about).1 });
        }
        let i = row.checked_sub(switches(s))?;
        if let Some(c) = s.connections.get(i) {
            let ap = s.wifi_aps.iter().find(|a| a.saved.as_deref() == Some(c.uuid.as_str()));
            let mut facts = vec![("Kind", crate::camp_art::connection_type(&c.conn_type))];
            facts.extend((!c.device.is_empty()).then(|| ("Device", c.device.clone())));
            facts.extend(ap.map(|a| ("Security", a.security.clone())));
            facts.extend(ap.and_then(|a| a.band()).map(|b| ("Band", b.to_string())));
            facts.extend(s.address.clone().filter(|_| c.active && ap.is_some()).map(|ip| ("Address", ip)));
            let wifi = matches!(c.conn_type.as_str(), "802-11-wireless" | "wifi");
            let about = match (c.active, wifi && ap.is_none()) {
                (true, _) => "It is connected now. Enter disconnects it, Del forgets it.",
                (_, true) => "It is saved. At the moment it is not in reach.",
                _ => "It is saved. Enter connects, Del forgets it.",
            };
            return Some(Link { name: c.name.clone(), arcana, kind: "Saved connection".into(), rank: ap.map(|a| (tenths(a.signal), "SIGNAL")), word: word(c.active), on: c.active, facts, about: told(about).0, does: told(about).1 });
        }
        let b = s.bluetooth.get(i - s.connections.len())?;
        let mut facts = vec![("Connected", yes(b.connected)), ("Paired", yes(b.paired))];
        facts.extend(b.battery.map(|p| ("Battery", format!("{p}%"))));
        let about = if b.connected { "It is connected now. Enter disconnects it." } else { "It is paired with this computer. Enter connects when it is switched on and near." };
        Some(Link { name: b.name.clone(), arcana, kind: "Bluetooth device".into(), rank: b.battery.map(|p| (tenths(p), "BATTERY")), word: word(b.connected), on: b.connected, facts, about: told(about).0, does: told(about).1 })
    }

    /// The arcana whose face stands for this row, when there is more to tell about it.
    pub fn link_arcana(&self, row: usize) -> Option<usize> {
        (self.kind() == crate::camp::CampScreenKind::Commu && self.has_detail(row)).then(|| arcana_of(row))
    }

    /// What is going on with this row, and whether it has failed.
    pub(crate) fn card_line(&self, row: usize) -> Option<(String, bool)> {
        let l = self.link(row)?;
        let s = self.links_snapshot()?;
        let uuid = if self.tab() == 1 { s.wifi_aps.get(row).and_then(|a| a.saved.clone()) } else { row.checked_sub(switches(s)).and_then(|i| s.connections.get(i)).map(|c| c.uuid.clone()) };
        let line = self.card_event(&l.name, uuid.as_deref(), true)?;
        let failed = self.links.ended.as_ref().is_some_and(|e| e.error.as_ref() == Some(&line));
        Some((line, failed))
    }
}

fn is_on(s: &CommuSnapshot, ended: &Ended) -> bool {
    if let Some(uuid) = &ended.uuid {
        return s.connections.iter().any(|c| c.active && c.uuid == *uuid);
    }
    let name = ended.name.as_str();
    if name == WARP {
        return s.warp.as_ref().is_some_and(|w| w.state == WarpState::On);
    }
    s.wifi_aps.iter().any(|a| a.in_use && a.ssid == name) || s.connections.iter().any(|c| c.active && c.name == name) || s.bluetooth.iter().any(|b| b.connected && b.name == name)
}

pub(crate) fn row_total(s: &CommuSnapshot, tab: usize) -> usize {
    if tab == 1 { s.wifi_aps.len() } else { switches(s) + s.connections.len() + s.bluetooth.len() + 1 }
}

fn row_key(s: &CommuSnapshot, tab: usize, i: usize) -> Option<String> {
    if tab == 1 {
        return s.wifi_aps.get(i).map(|a| a.ssid.clone());
    }
    let Some(i) = i.checked_sub(switches(s)) else { return Some(["", WARP][i].into()) };
    let i = match s.connections.get(i) {
        Some(c) => return Some(c.uuid.clone()),
        None => i - s.connections.len(),
    };
    s.bluetooth.get(i).map(|b| b.mac.clone()).or_else(|| (i == s.bluetooth.len()).then(|| MORE.into()))
}
