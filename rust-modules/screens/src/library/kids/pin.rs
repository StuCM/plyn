//! The Kids page's PIN panel: four digits from the remote's number buttons, over the page.
use super::*;
use plx_ui::theme;
use plx_ui::Painter;
use std::ffi::CStr;

/// What the right PIN does.
#[derive(Clone)]
pub(super) enum Then {
    /// Go where the press was going.
    Leave(LibraryReq),
    TurnOff,
    /// There is no PIN yet: these digits are to be it, once typed again.
    Choose,
    Confirm(String),
}

pub(super) struct Pad {
    then: Then,
    typed: String,
    /// What the last four digits got wrong.
    wrong: Option<&'static CStr>,
}

const W: f32 = 820.0;
const H: f32 = 380.0;
const DOT: f32 = 30.0;
const DOT_GAP: f32 = 34.0;

impl Pad {
    pub(super) fn new(then: Then) -> Self {
        Self { then, typed: String::new(), wrong: None }
    }

    /// One digit. Answers what was asked for once it is done, the lock already moved.
    pub(super) fn typed(&mut self, digit: char) -> Option<Then> {
        self.wrong = None;
        self.typed.push(digit);
        if self.typed.len() < lock::LEN { return None; }
        let pin = std::mem::take(&mut self.typed);
        match &self.then {
            Then::Choose => { self.then = Then::Confirm(pin); return None; }
            Then::Confirm(first) if *first == pin => lock::set(&pin),
            Then::Confirm(_) => { *self = Self { wrong: Some(msg::reflex_kids_pin_differ_c()), ..Self::new(Then::Choose) }; return None; }
            _ if !lock::opens(&pin) => { self.wrong = Some(msg::reflex_kids_pin_wrong_c()); return None; }
            Then::Leave(_) => lock::leave(),
            Then::TurnOff => lock::clear(),
        }
        Some(self.then.clone())
    }

    /// How many digits are in, never which.
    pub(super) fn write(&self, c: &mut Canon) {
        let then = match self.then { Then::Leave(_) => 1, Then::TurnOff => 2, Then::Choose => 3, Then::Confirm(_) => 4 };
        c.u32(then).u32(self.typed.len() as u32);
    }

    pub(super) fn draw(&self, p: Painter) {
        let title = match self.then {
            Then::Leave(_) => msg::reflex_kids_pin_leave_c(),
            Then::TurnOff => msg::reflex_kids_pin_off_c(),
            Then::Choose => msg::reflex_kids_pin_new_c(),
            Then::Confirm(_) => msg::reflex_kids_pin_again_c(),
        };
        let dim = theme::scrim_black(0.6);
        p.rect(Rect::FULL, 0.0, dim, dim, 0.0);
        let r = Rect::new((SCR_W - W) * 0.5, (SCR_H - H) * 0.5, W, H);
        p.rect(r, theme::ALERT_PANEL_RAD, theme::SURFACE_PANEL, theme::SURFACE_PANEL, 0.0);
        let mid = SCR_W * 0.5;
        p.text(title.as_ptr(), mid, r.y + 48.0, theme::size::TITLE, theme::TEXT_PRIMARY, 1, 1);
        let dots = lock::LEN as f32 * (DOT + DOT_GAP) - DOT_GAP;
        for i in 0..lock::LEN {
            let ink = theme::with_a(SUN, if i < self.typed.len() { 1.0 } else { 0.28 });
            p.rect(Rect::new(mid - dots * 0.5 + i as f32 * (DOT + DOT_GAP), r.y + 152.0, DOT, DOT), DOT * 0.5, ink, ink, 0.0);
        }
        p.text(self.wrong.unwrap_or(msg::reflex_kids_pin_keys_c()).as_ptr(), mid, r.y + 226.0, theme::size::BODY, theme::TEXT_PRIMARY, 1, 0);
        p.text(msg::reflex_kids_pin_back_c().as_ptr(), mid, r.y + 292.0, theme::size::BODY, theme::TEXT_SECONDARY, 1, 0);
    }
}
