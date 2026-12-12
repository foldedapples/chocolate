//! What the menu does to a pad's reading before the title gets it: the
//! two-button shortcut that opens and closes the menu ([`Chord`]), and
//! what stays at rest after the menu closes until it is let go
//! ([`Held`]). Both are given the time, and keep nothing of their own
//! but one pad's state.

use std::time::{Duration, Instant};

/// The second button of the shortcut is waited for this long after the
/// first. A press of one of the two reaches the title this much later
/// (and by up to one poll of the input, 8 ms); no other button waits.
pub const WINDOW: Duration = Duration::from_millis(60);
/// A tap of one of the two that ended inside [`WINDOW`] is shown to the
/// title for this long, from its release: longer than a frame at 15 a
/// second, so that a read of the pad sees it.
pub const TAP: Duration = Duration::from_millis(80);
/// The shortcut does not toggle the menu again within this of the last
/// time: one press of a pad that the host lists twice (its own interface
/// and a virtual XInput copy, the copy late) is one press.
pub const AGAIN: Duration = Duration::from_millis(250);
/// A trigger or a stick is off its rest past this.
pub const REST: f32 = 0.25;

/// A pad as the menu reads it: GameInput's button bits, triggers 0 to 1,
/// sticks -1 to 1 (up positive).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pad {
    pub buttons: u32,
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub left_x: f32,
    pub left_y: f32,
    pub right_x: f32,
    pub right_y: f32,
}

impl Pad {
    /// With `buttons` alone held.
    #[cfg(test)]
    pub fn of(buttons: u32) -> Pad {
        Pad { buttons, ..Pad::default() }
    }

    /// The host's pads as one: every button held on any, each trigger as
    /// far as on the pad that holds it furthest, each stick from the pad
    /// where it is furthest off its rest.
    pub fn merged(pads: &[Option<Pad>]) -> Pad {
        let mut one = Pad::default();
        for p in pads.iter().flatten() {
            one.buttons |= p.buttons;
            one.left_trigger = one.left_trigger.max(p.left_trigger);
            one.right_trigger = one.right_trigger.max(p.right_trigger);
            if p.left_x.hypot(p.left_y) > one.left_x.hypot(one.left_y) {
                (one.left_x, one.left_y) = (p.left_x, p.left_y);
            }
            if p.right_x.hypot(p.right_y) > one.right_x.hypot(one.right_y) {
                (one.right_x, one.right_y) = (p.right_x, p.right_y);
            }
        }
        one
    }
}

/// Where one pad is in the shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum At {
    /// Neither button is down.
    #[default]
    Idle,
    /// One is down and kept from the title while the other may follow.
    Pending { bit: u32, since: Instant },
    /// One was tapped inside the window: the title is shown it until then.
    Tap { bit: u32, until: Instant },
    /// One was down alone for the whole window: both are the title's
    /// until both are up.
    Passing,
    /// Both came down together: neither is the title's until both are up.
    Fired,
}

/// The shortcut on one pad.
#[derive(Debug, Clone, Copy, Default)]
pub struct Chord {
    at: At,
}

impl Chord {
    /// A poll of the pad: `buttons` held, the shortcut's `pair` of bits
    /// (`None` when it is off). The buttons the title, and the menu, are
    /// to see, and whether the shortcut was pressed just now.
    pub fn step(&mut self, pair: Option<(u32, u32)>, buttons: u32, now: Instant) -> (u32, bool) {
        let Some((first, second)) = pair.filter(|(a, b)| a != b && *a != 0 && *b != 0) else {
            self.at = At::Idle;
            return (buttons, false);
        };
        let both = first | second;
        let down = buttons & both;
        match self.at {
            At::Idle if down == both => {
                self.at = At::Fired;
                (buttons & !both, true)
            }
            At::Idle if down != 0 => {
                self.at = At::Pending { bit: down, since: now };
                (buttons & !both, false)
            }
            At::Idle => (buttons, false),
            At::Pending { since, .. } if down == both && now.duration_since(since) <= WINDOW => {
                self.at = At::Fired;
                (buttons & !both, true)
            }
            At::Pending { bit, .. } if down & bit == 0 => {
                // Let go inside the window: the tap is the title's, late.
                self.at = At::Tap { bit, until: now + TAP };
                (buttons | bit, false)
            }
            At::Pending { since, .. } if now.duration_since(since) >= WINDOW => {
                self.at = At::Passing;
                (buttons, false)
            }
            At::Pending { .. } => (buttons & !both, false),
            At::Tap { bit, until } if now < until => (buttons | bit, false),
            At::Tap { .. } | At::Passing => {
                self.at = if down == 0 { At::Idle } else { At::Passing };
                (buttons, false)
            }
            At::Fired => {
                if down == 0 {
                    self.at = At::Idle;
                }
                (buttons & !both, false)
            }
        }
    }

    /// Both buttons came down together and one is still held.
    pub fn fired(&self) -> bool {
        self.at == At::Fired
    }
}

/// What of a pad was held when the menu closed: kept at rest for the
/// title, each button until it is let go, each trigger and stick until it
/// is back at rest. Anything else pressed is the title's at once.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Held {
    buttons: u32,
    left_trigger: bool,
    right_trigger: bool,
    left_stick: bool,
    right_stick: bool,
}

fn off_rest(x: f32, y: f32) -> bool {
    x.abs() > REST || y.abs() > REST
}

impl Held {
    /// What `pad` holds now.
    pub fn of(pad: &Pad) -> Held {
        Held {
            buttons: pad.buttons,
            left_trigger: pad.left_trigger > REST,
            right_trigger: pad.right_trigger > REST,
            left_stick: off_rest(pad.left_x, pad.left_y),
            right_stick: off_rest(pad.right_x, pad.right_y),
        }
    }

    /// A poll of the pad: what was let go is no longer kept, what is
    /// still held is put at rest in `pad`.
    pub fn apply(&mut self, pad: &mut Pad) {
        self.buttons &= pad.buttons;
        pad.buttons &= !self.buttons;
        self.left_trigger &= pad.left_trigger > REST;
        self.right_trigger &= pad.right_trigger > REST;
        self.left_stick &= off_rest(pad.left_x, pad.left_y);
        self.right_stick &= off_rest(pad.right_x, pad.right_y);
        if self.left_trigger {
            pad.left_trigger = 0.0;
        }
        if self.right_trigger {
            pad.right_trigger = 0.0;
        }
        if self.left_stick {
            (pad.left_x, pad.left_y) = (0.0, 0.0);
        }
        if self.right_stick {
            (pad.right_x, pad.right_y) = (0.0, 0.0);
        }
    }

    /// Something is still kept from the title.
    #[cfg(test)]
    pub fn any(&self) -> bool {
        *self != Held::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LS: u32 = 0x1000;
    const RS: u32 = 0x2000;
    const A: u32 = 0x4;
    const B: u32 = 0x8;
    const PAIR: Option<(u32, u32)> = Some((LS, RS));

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn one_button_alone_keeps_its_own_use_held_or_tapped() {
        let t = Instant::now();
        // Held: the title has it once the window is over, and until let go.
        let mut c = Chord::default();
        assert_eq!(c.step(PAIR, LS | A, t), (A, false), "the other buttons are never late");
        assert_eq!(c.step(PAIR, LS | A, t + WINDOW / 2), (A, false));
        assert_eq!(c.step(PAIR, LS | A, t + WINDOW), (LS | A, false));
        assert_eq!(c.step(PAIR, LS, t + ms(900)), (LS, false));
        assert_eq!(c.step(PAIR, 0, t + ms(908)), (0, false));
        // Tapped inside the window: shown for TAP from its release, then up.
        let mut c = Chord::default();
        assert_eq!(c.step(PAIR, RS, t), (0, false));
        assert_eq!(c.step(PAIR, 0, t + ms(24)), (RS, false));
        assert_eq!(c.step(PAIR, 0, t + ms(24) + TAP / 2), (RS, false));
        assert_eq!(c.step(PAIR, 0, t + ms(24) + TAP), (0, false));
        assert_eq!(c.step(PAIR, 0, t + ms(24) + TAP * 2), (0, false));
        // Held past the window, then the other: both are the title's, no
        // shortcut (the game's own use of the two together).
        let mut c = Chord::default();
        c.step(PAIR, LS, t);
        assert_eq!(c.step(PAIR, LS, t + WINDOW), (LS, false));
        assert_eq!(c.step(PAIR, LS | RS, t + WINDOW + ms(8)), (LS | RS, false));
        assert_eq!(c.step(PAIR, RS, t + ms(300)), (RS, false));
        assert_eq!(c.step(PAIR, 0, t + ms(308)), (0, false));
    }

    #[test]
    fn the_two_in_either_order_fire_once_and_are_never_the_titles() {
        let t = Instant::now();
        for (one, other) in [(LS, RS), (RS, LS)] {
            let mut c = Chord::default();
            assert_eq!(c.step(PAIR, one | B, t), (B, false));
            assert_eq!(c.step(PAIR, one | other | B, t + ms(40)), (B, true));
            assert!(c.fired());
            // Held: no second firing, and still hidden.
            assert_eq!(c.step(PAIR, one | other, t + ms(500)), (0, false));
            // One let go and pressed again while the other is held: nothing.
            assert_eq!(c.step(PAIR, other, t + ms(600)), (0, false));
            assert_eq!(c.step(PAIR, one | other, t + ms(700)), (0, false));
            assert_eq!(c.step(PAIR, one, t + ms(800)), (0, false));
            // Both up: it can fire again.
            assert_eq!(c.step(PAIR, 0, t + ms(900)), (0, false));
            assert!(!c.fired());
            assert_eq!(c.step(PAIR, one | other, t + ms(1000)), (0, true), "both in one poll");
        }
    }

    #[test]
    fn a_shortcut_that_is_off_or_not_two_buttons_changes_nothing() {
        let t = Instant::now();
        for pair in [None, Some((LS, LS)), Some((0, RS))] {
            let mut c = Chord::default();
            assert_eq!(c.step(pair, LS | RS, t), (LS | RS, false));
            assert_eq!(c.step(pair, LS, t + ms(8)), (LS, false));
        }
        // Turned off while one waits: it is the title's at once.
        let mut c = Chord::default();
        assert_eq!(c.step(PAIR, LS, t), (0, false));
        assert_eq!(c.step(None, LS, t + ms(8)), (LS, false));
    }

    #[test]
    fn what_was_held_at_the_close_stays_at_rest_until_let_go() {
        let closing = Pad { buttons: B, right_trigger: 1.0, left_x: 0.8, left_y: -0.4, ..Pad::default() };
        let mut held = Held::of(&closing);
        // Still held: at rest. A fresh A, and the right stick, go through.
        let mut pad = Pad { buttons: A | B, right_x: 0.9, ..closing };
        held.apply(&mut pad);
        assert_eq!(pad, Pad { buttons: A, right_x: 0.9, ..Pad::default() });
        // B let go and pressed again: the new press is the title's; the
        // trigger eased but not at rest is still kept.
        let mut pad = Pad { right_trigger: 0.5, left_x: 0.8, ..Pad::default() };
        held.apply(&mut pad);
        assert_eq!(pad, Pad::default());
        let mut pad = Pad { buttons: B, right_trigger: 0.5, left_x: 0.1, ..Pad::default() };
        held.apply(&mut pad);
        assert_eq!(pad, Pad { buttons: B, left_x: 0.1, ..Pad::default() }, "the stick came back to rest");
        // The trigger let go, then squeezed again.
        let mut pad = Pad { right_trigger: 0.1, ..Pad::default() };
        held.apply(&mut pad);
        assert!(!held.any());
        let mut pad = Pad { right_trigger: 1.0, left_x: 1.0, ..Pad::default() };
        held.apply(&mut pad);
        assert_eq!(pad, Pad { right_trigger: 1.0, left_x: 1.0, ..Pad::default() });
    }
}
