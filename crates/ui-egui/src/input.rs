//! Platform conventions applied to the raw input before a frame.
//!
//! For mice and trackpads without three buttons, everywhere in the app
//! (canvas, rulers, panels, menus), a modifier held with a click stands for
//! another button ([`ClickMap`], Settings › Mouse and trackpad; decided
//! 2026-12-26):
//! - the middle button's modifiers turn a left (and, xfig's way, a right)
//!   press into the middle button: Option/Alt by default;
//! - the right button's modifiers turn a left press into the right button:
//!   on macOS Control (its convention) and Cmd (XQuartz's) by default,
//!   none elsewhere.
//!
//! A modifier on for both buttons gives the middle button. A modifier not
//! mapped keeps its meaning with a click (the Control key is xfig's Ctrl).
//!
//! Linux and Windows: left and right pressed together are the middle button
//! (X11's "emulate 3 buttons"), for when a window manager takes Alt + click.

use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};

/// How close together left and right must go down to count as the middle
/// button (seconds). The first press waits this long before it counts as
/// itself.
pub const CHORD_INTERVAL: f64 = 0.05;

/// Left + right pressed together as the middle button.
#[derive(Debug, Default)]
pub struct Chord {
    /// A left or right press held back while the other may follow.
    pending: Option<(PointerButton, Pos2, Modifiers, f64)>,
    /// Buttons of an active chord still down (the middle release comes when
    /// both are up).
    chord_down: u8,
    /// Where the active chord was pressed.
    chord_pos: Pos2,
}

impl Chord {
    /// Whether a press is held back (the caller repaints so it gets out).
    pub fn waiting(&self) -> bool {
        self.pending.is_some()
    }

    pub fn apply(&mut self, raw: &mut RawInput) {
        let Some(now) = raw.time else {
            // No clock: no chords, nothing held back.
            let mut held = Vec::new();
            self.flush_into(&mut held);
            raw.events.splice(0..0, held);
            return;
        };
        let mut out = Vec::with_capacity(raw.events.len() + 1);
        for ev in std::mem::take(&mut raw.events) {
            match ev {
                Event::PointerButton {
                    pos,
                    button: b @ (PointerButton::Primary | PointerButton::Secondary),
                    pressed,
                    modifiers,
                } => {
                    if self.chord_down > 0 {
                        // Inside a chord: presses are swallowed, the middle
                        // button goes up with the last of the two.
                        if !pressed {
                            self.chord_down -= 1;
                            if self.chord_down == 0 {
                                out.push(Event::PointerButton {
                                    pos,
                                    button: PointerButton::Middle,
                                    pressed: false,
                                    modifiers,
                                });
                            }
                        }
                        continue;
                    }
                    match (self.pending, pressed) {
                        (Some((pb, ppos, pmods, t)), true) if pb != b && now - t <= CHORD_INTERVAL => {
                            self.pending = None;
                            self.chord_down = 2;
                            self.chord_pos = ppos;
                            out.push(Event::PointerButton {
                                pos: ppos,
                                button: PointerButton::Middle,
                                pressed: true,
                                modifiers: pmods,
                            });
                        }
                        (None, true) => self.pending = Some((b, pos, modifiers, now)),
                        _ => {
                            self.flush_into(&mut out);
                            out.push(Event::PointerButton {
                                pos,
                                button: b,
                                pressed,
                                modifiers,
                            });
                        }
                    }
                }
                // The window lost the focus: the buttons' releases may never
                // come. A chord ends with its middle release, a held-back press
                // goes out as itself (and gets its own release or none).
                Event::WindowFocused(false) => {
                    self.flush_into(&mut out);
                    if self.chord_down > 0 {
                        self.chord_down = 0;
                        out.push(Event::PointerButton {
                            pos: self.chord_pos,
                            button: PointerButton::Middle,
                            pressed: false,
                            modifiers: Modifiers::NONE,
                        });
                    }
                    out.push(ev);
                }
                Event::PointerMoved(_) | Event::PointerButton { .. } | Event::PointerGone => {
                    self.flush_into(&mut out);
                    out.push(ev);
                }
                other => out.push(other),
            }
        }
        if self.pending.is_some_and(|(_, _, _, t)| now - t > CHORD_INTERVAL) {
            self.flush_into(&mut out);
        }
        raw.events = out;
    }

    /// Let a held-back press out as itself.
    fn flush_into(&mut self, out: &mut Vec<Event>) {
        if let Some((button, pos, modifiers, _)) = self.pending.take() {
            out.push(Event::PointerButton {
                pos,
                button,
                pressed: true,
                modifiers,
            });
        }
    }
}

/// Which modifier keys are held or chosen: Alt (macOS Option), Ctrl (macOS
/// Control) and Cmd (macOS only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModKeys {
    pub alt: bool,
    pub ctrl: bool,
    pub cmd: bool,
}

impl ModKeys {
    pub const NONE: ModKeys = ModKeys {
        alt: false,
        ctrl: false,
        cmd: false,
    };

    /// Whether any of these keys is held in `m`.
    pub fn held_in(self, m: &Modifiers) -> bool {
        (self.alt && m.alt) || (self.ctrl && m.ctrl) || (self.cmd && m.mac_cmd)
    }

    /// The keys both sets have.
    pub fn and(self, other: ModKeys) -> ModKeys {
        ModKeys {
            alt: self.alt && other.alt,
            ctrl: self.ctrl && other.ctrl,
            cmd: self.cmd && other.cmd,
        }
    }

    pub fn is_empty(self) -> bool {
        self == ModKeys::NONE
    }

    /// The names as the settings file keeps them (`alt`, `ctrl`, `cmd`).
    pub fn names(self) -> Vec<String> {
        [("alt", self.alt), ("ctrl", self.ctrl), ("cmd", self.cmd)]
            .into_iter()
            .filter(|(_, on)| *on)
            .map(|(n, _)| n.to_string())
            .collect()
    }

    /// From the settings file's names; an unknown name is an error.
    pub fn from_names<S: AsRef<str>>(names: &[S]) -> Result<ModKeys, String> {
        let mut k = ModKeys::NONE;
        for n in names {
            match n.as_ref().trim().to_ascii_lowercase().as_str() {
                "alt" | "option" => k.alt = true,
                "ctrl" | "control" => k.ctrl = true,
                "cmd" | "command" => k.cmd = true,
                other => return Err(format!("unknown modifier {other:?} (alt, ctrl or cmd)")),
            }
        }
        Ok(k)
    }

    /// `m` without these keys.
    fn strip(self, m: &mut Modifiers) {
        let (command_was_cmd, command_was_ctrl) = (m.command && m.mac_cmd, m.command && !m.mac_cmd);
        if self.alt {
            m.alt = false;
        }
        if self.ctrl {
            m.ctrl = false;
        }
        if self.cmd {
            m.mac_cmd = false;
        }
        // `command` is Cmd on macOS and Ctrl elsewhere.
        m.command = (command_was_cmd && m.mac_cmd) || (command_was_ctrl && m.ctrl);
    }
}

/// Which modifier + click gives the middle and the right button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClickMap {
    pub middle: ModKeys,
    pub right: ModKeys,
}

impl Default for ClickMap {
    fn default() -> Self {
        ClickMap::platform(crate::platform::is_mac())
    }
}

impl ClickMap {
    /// The defaults (decided 2026-12-26): Option/Alt is the middle button;
    /// on macOS Control and Cmd are the right one.
    pub fn platform(mac: bool) -> ClickMap {
        ClickMap {
            middle: ModKeys {
                alt: true,
                ..ModKeys::NONE
            },
            right: ModKeys {
                ctrl: mac,
                cmd: mac,
                alt: false,
            },
        }
    }

    /// The modifiers on for both buttons (shown as a conflict; the middle
    /// button wins).
    pub fn conflicts(self) -> ModKeys {
        self.middle.and(self.right)
    }

    /// The button a press of `b` with `m` held stands for, and the keys that
    /// made it so (none: `b` itself).
    pub fn button(self, b: PointerButton, m: &Modifiers) -> (PointerButton, ModKeys) {
        match b {
            PointerButton::Primary | PointerButton::Secondary if self.middle.held_in(m) => {
                (PointerButton::Middle, self.middle)
            }
            PointerButton::Primary if self.right.held_in(m) => (PointerButton::Secondary, self.right),
            other => (other, ModKeys::NONE),
        }
    }
}

/// The map as the settings keep it: a button without an entry follows the
/// system's default (which the web build learns only from the browser).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClickPrefs {
    pub middle: Option<ModKeys>,
    pub right: Option<ModKeys>,
}

impl ClickPrefs {
    /// The map in effect now.
    pub fn map(self) -> ClickMap {
        let d = ClickMap::default();
        ClickMap {
            middle: self.middle.unwrap_or(d.middle),
            right: self.right.unwrap_or(d.right),
        }
    }

    /// Set the map; a button at the default gets no entry.
    pub fn set(&mut self, map: ClickMap) {
        let d = ClickMap::default();
        self.middle = (map.middle != d.middle).then_some(map.middle);
        self.right = (map.right != d.right).then_some(map.right);
    }
}

/// Applies a [`ClickMap`] to the raw input; the release follows its press
/// even if the modifier was let go in between.
#[derive(Debug, Default)]
pub struct CtrlClick {
    /// Per button pressed (left, right): what it was turned into.
    down: [Option<PointerButton>; 2],
}

impl CtrlClick {
    pub fn apply(&mut self, raw: &mut RawInput, map: ClickMap) {
        for ev in &mut raw.events {
            if let Event::PointerButton {
                button,
                pressed,
                modifiers,
                ..
            } = ev
            {
                let slot = match *button {
                    PointerButton::Primary => 0,
                    PointerButton::Secondary => 1,
                    _ => continue,
                };
                let Some(down) = self.down.get_mut(slot) else { continue };
                let as_button = if *pressed {
                    let (b, keys) = map.button(*button, modifiers);
                    *down = (!keys.is_empty()).then_some(b);
                    if !keys.is_empty() {
                        keys.strip(modifiers);
                    }
                    *down
                } else {
                    let b = down.take();
                    if b.is_some() {
                        map.middle.strip(modifiers);
                        map.right.strip(modifiers);
                    }
                    b
                };
                if let Some(b) = as_button {
                    *button = b;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, Modifiers};

    fn button(pressed: bool, cmd: bool) -> Event {
        let mut modifiers = Modifiers::NONE;
        modifiers.mac_cmd = cmd;
        modifiers.command = cmd;
        Event::PointerButton {
            pos: pos2(1.0, 1.0),
            button: PointerButton::Primary,
            pressed,
            modifiers,
        }
    }

    fn modifier(pressed: bool, ctrl: bool, alt: bool) -> Event {
        let mut modifiers = Modifiers::NONE;
        modifiers.ctrl = ctrl;
        modifiers.alt = alt;
        Event::PointerButton {
            pos: pos2(1.0, 1.0),
            button: PointerButton::Primary,
            pressed,
            modifiers,
        }
    }

    fn buttons(raw: &RawInput) -> Vec<PointerButton> {
        raw.events
            .iter()
            .filter_map(|e| match e {
                Event::PointerButton { button, .. } => Some(*button),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn alt_with_left_or_right_is_the_middle_button() {
        for b in [PointerButton::Primary, PointerButton::Secondary] {
            let mut c = CtrlClick::default();
            let mut alt = Modifiers::NONE;
            alt.alt = true;
            let ev = |pressed, modifiers| Event::PointerButton {
                pos: pos2(1.0, 1.0),
                button: b,
                pressed,
                modifiers,
            };
            let mut raw = RawInput {
                events: vec![ev(true, alt), ev(false, Modifiers::NONE)],
                ..RawInput::default()
            };
            c.apply(&mut raw, ClickMap::platform(false));
            assert_eq!(buttons(&raw), [PointerButton::Middle, PointerButton::Middle], "{b:?}");
        }
    }

    #[test]
    fn cmd_click_becomes_a_right_click_and_its_release_follows() {
        let mut c = CtrlClick::default();
        let mut raw = RawInput {
            events: vec![button(true, true)],
            ..RawInput::default()
        };
        c.apply(&mut raw, ClickMap::platform(true));
        // Cmd let go before the button.
        let mut up = RawInput {
            events: vec![button(false, false)],
            ..RawInput::default()
        };
        c.apply(&mut up, ClickMap::platform(true));
        assert_eq!(buttons(&raw), [PointerButton::Secondary]);
        assert_eq!(buttons(&up), [PointerButton::Secondary]);
        let mut plain = RawInput {
            events: vec![button(true, false), button(false, false)],
            ..RawInput::default()
        };
        c.apply(&mut plain, ClickMap::platform(true));
        assert_eq!(buttons(&plain), [PointerButton::Primary, PointerButton::Primary]);
        // Control + click is the right button on macOS (its convention), a
        // left click with xfig's Ctrl elsewhere; off macOS Cmd does nothing.
        let ctrl_click = || RawInput {
            events: vec![modifier(true, true, false), modifier(false, true, false)],
            ..RawInput::default()
        };
        let mut mac = ctrl_click();
        c.apply(&mut mac, ClickMap::platform(true));
        assert_eq!(buttons(&mac), [PointerButton::Secondary, PointerButton::Secondary]);
        let mut pc = ctrl_click();
        c.apply(&mut pc, ClickMap::platform(false));
        assert_eq!(buttons(&pc), [PointerButton::Primary, PointerButton::Primary]);
        let mut other = RawInput {
            events: vec![button(true, true), button(false, true)],
            ..RawInput::default()
        };
        c.apply(&mut other, ClickMap::platform(false));
        assert_eq!(buttons(&other), [PointerButton::Primary, PointerButton::Primary]);
    }

    /// Settings › Mouse and trackpad: the check boxes decide; a modifier on
    /// for both buttons gives the middle one; none on leaves every click
    /// itself; the modifier that made the button is taken off the event.
    #[test]
    fn the_click_map_follows_the_check_boxes() {
        let ctrl = ModKeys {
            ctrl: true,
            ..ModKeys::NONE
        };
        let mut m = Modifiers::NONE;
        m.ctrl = true;
        m.command = true;
        m.shift = true;
        let none = ClickMap {
            middle: ModKeys::NONE,
            right: ModKeys::NONE,
        };
        assert_eq!(none.button(PointerButton::Primary, &m).0, PointerButton::Primary);
        let both = ClickMap {
            middle: ctrl,
            right: ctrl,
        };
        assert_eq!(both.conflicts(), ctrl);
        assert_eq!(both.button(PointerButton::Primary, &m).0, PointerButton::Middle);
        let right = ClickMap {
            middle: ModKeys::NONE,
            right: ctrl,
        };
        let mut raw = RawInput {
            events: vec![Event::PointerButton {
                pos: pos2(1.0, 1.0),
                button: PointerButton::Primary,
                pressed: true,
                modifiers: m,
            }],
            ..RawInput::default()
        };
        CtrlClick::default().apply(&mut raw, right);
        let Some(Event::PointerButton { button, modifiers, .. }) = raw.events.first() else {
            panic!("no press");
        };
        assert_eq!(*button, PointerButton::Secondary);
        assert!(!modifiers.ctrl && !modifiers.command && modifiers.shift);
        assert_eq!(ModKeys::from_names(&ctrl.names()), Ok(ctrl));
        assert!(ModKeys::from_names(&["hyper"]).is_err());
    }

    fn at(time: f64, events: Vec<Event>) -> RawInput {
        RawInput {
            time: Some(time),
            events,
            ..RawInput::default()
        }
    }

    fn press(b: PointerButton, pressed: bool) -> Event {
        Event::PointerButton {
            pos: pos2(1.0, 1.0),
            button: b,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    fn pressed(raw: &RawInput) -> Vec<(PointerButton, bool)> {
        raw.events
            .iter()
            .filter_map(|e| match e {
                Event::PointerButton { button, pressed, .. } => Some((*button, *pressed)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn left_and_right_together_are_the_middle_button() {
        use PointerButton::{Middle, Primary, Secondary};
        for (first, second) in [(Primary, Secondary), (Secondary, Primary)] {
            let mut c = Chord::default();
            let a = at(1.0, vec![press(first, true)]);
            let mut a = a;
            c.apply(&mut a);
            assert!(pressed(&a).is_empty() && c.waiting());
            let mut b = at(1.02, vec![press(second, true)]);
            c.apply(&mut b);
            assert_eq!(pressed(&b), [(Middle, true)]);
            let mut up1 = at(1.2, vec![press(first, false)]);
            c.apply(&mut up1);
            assert!(pressed(&up1).is_empty());
            let mut up2 = at(1.25, vec![press(second, false)]);
            c.apply(&mut up2);
            assert_eq!(pressed(&up2), [(Middle, false)]);
        }
    }

    /// RV6: the window loses the focus inside a chord (the releases go
    /// elsewhere): the middle button is released at once, and the next left
    /// click is itself again (the chord swallowed it before).
    #[test]
    fn a_chord_ends_when_the_focus_goes() {
        use PointerButton::{Middle, Primary, Secondary};
        let mut c = Chord::default();
        let mut a = at(1.0, vec![press(Primary, true)]);
        c.apply(&mut a);
        let mut b = at(1.02, vec![press(Secondary, true)]);
        c.apply(&mut b);
        assert_eq!(pressed(&b), [(Middle, true)]);
        let mut gone = at(1.1, vec![Event::WindowFocused(false)]);
        c.apply(&mut gone);
        assert_eq!(pressed(&gone), [(Middle, false)]);
        let mut click = at(3.0, vec![press(Primary, true), press(Primary, false)]);
        c.apply(&mut click);
        assert_eq!(pressed(&click), [(Primary, true), (Primary, false)]);
    }

    #[test]
    fn a_single_click_stays_itself() {
        use PointerButton::Primary;
        let mut c = Chord::default();
        // Press and release in one frame: out together, in order.
        let mut quick = at(1.0, vec![press(Primary, true), press(Primary, false)]);
        c.apply(&mut quick);
        assert_eq!(pressed(&quick), [(Primary, true), (Primary, false)]);
        // A held press comes out once the interval has passed.
        let mut a = at(2.0, vec![press(Primary, true)]);
        c.apply(&mut a);
        assert!(pressed(&a).is_empty());
        let mut later = at(2.0 + CHORD_INTERVAL + 0.01, vec![]);
        c.apply(&mut later);
        assert_eq!(pressed(&later), [(Primary, true)]);
        assert!(!c.waiting());
        // Without a clock nothing is held back.
        let mut no_clock = RawInput {
            events: vec![press(Primary, true)],
            ..RawInput::default()
        };
        c.apply(&mut no_clock);
        assert_eq!(pressed(&no_clock).len(), 1);
    }

    #[test]
    fn alt_click_is_the_middle_button() {
        let mut c = CtrlClick::default();
        let mut raw = RawInput {
            events: vec![modifier(true, false, true), modifier(false, false, false)],
            ..RawInput::default()
        };
        c.apply(&mut raw, ClickMap::platform(false));
        assert_eq!(buttons(&raw), [PointerButton::Middle, PointerButton::Middle]);
    }
}
