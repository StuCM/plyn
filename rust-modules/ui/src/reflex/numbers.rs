//! **Reflex: the big outlined numbers of a Top 10 row**, 1 to 10. Each is one line drawing, made into a
//! texture the first time it is drawn and kept, as an icon is (`icons`, which stops at 112 px).
use crate::{Painter, Rect};
use std::cell::RefCell;

/// A number's box, its figure standing at the left edge. The "10" is set narrow to keep to it.
pub const W: f32 = 212.0;
pub const H: f32 = 256.0;
const INK: [f32; 4] = [1.0, 1.0, 1.0, 0.7];

/// The outlines of Inter Display Light's figures (SIL Open Font License).
const FIGURES: [&str; 10] = [
    "M83 6H61L4 44V66L61 28H62V246H83Z",
    "M4 246H158V226H34V226L104 160C140 126 156 103 156 73C156 32 125 2 81 2C35 2 5 34 5 79H25C25 45 47 22 81 22C114 22 135 43 135 74C135 99 122 116 89 147L4 227Z",
    "M86 250C133 250 167 220 167 180C167 151 146 128 114 122V122C142 114 159 93 159 68C159 30 128 2 85 2C41 2 9 31 9 73H31C31 41 52 22 85 22C117 22 138 40 138 69C138 96 114 113 80 113H66V133H80C119 133 146 152 146 180C146 210 121 230 86 230C50 230 26 209 26 176H4C4 219 38 250 86 250Z",
    "M4 185H127V246H148V185H186V165H148V6H121L4 167ZM127 165H29V165L127 31H127Z",
    "M82 249C129 249 162 216 162 169C162 122 131 89 87 89C62 89 43 98 30 113H29L36 26H151V6H17L8 140H28C36 120 58 108 84 108C117 108 140 134 140 169C140 204 117 230 82 230C50 230 28 209 26 180H4C5 220 38 249 82 249Z",
    "M86 249C132 249 164 216 164 171C164 126 131 93 88 93C60 93 35 108 25 130H25C24 63 47 22 90 22C117 22 135 39 139 64H161C156 27 129 3 89 3C29 3 4 61 4 136C4 210 35 249 86 249ZM86 230C56 230 32 206 29 172C26 140 53 112 86 112C118 112 143 138 143 171C143 203 118 230 86 230Z",
    "M24 246H47L157 27V6H4V26H135V26Z",
    "M83 249C129 249 163 221 163 183C163 151 140 126 110 121C137 115 154 93 154 66C154 30 123 3 83 3C43 3 13 30 13 66C13 93 30 115 57 121C27 125 4 151 4 183C4 221 38 249 83 249ZM83 230C49 230 25 210 25 182C25 153 50 132 83 132C117 132 141 153 141 182C141 210 118 230 83 230ZM83 113C55 113 34 93 34 67C34 41 55 22 83 22C112 22 133 41 133 67C133 94 112 113 83 113Z",
    "M78 249C139 249 164 191 164 116C164 42 132 3 82 3C36 3 4 36 4 81C4 126 37 158 79 158C108 158 133 144 142 122H142C143 189 120 230 77 230C50 230 32 213 28 188H6C11 225 39 249 78 249ZM82 139C50 139 25 114 25 81C25 48 50 22 82 22C112 22 136 45 139 79C141 112 115 139 82 139Z",
    "M67 6H49L4 44V66L50 28H50V246H67ZM142 249C181 249 206 201 206 126C206 51 181 3 142 3C103 3 77 51 77 126C77 201 103 249 142 249ZM142 230C112 230 93 189 93 126C93 63 112 22 142 22C171 22 190 63 190 126C190 189 171 230 142 230Z",
];

thread_local!(static MADE: RefCell<[Option<u32>; 10]> = const { RefCell::new([None; 10]) });

fn picture(figure: &str) -> String {
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 -3 {W} {H}"><path d="{figure}" fill="none" stroke="#ffffff" stroke-width="4" stroke-linejoin="round"/></svg>"##)
}

/// Where `number`'s box starts from the left edge of its tile, which covers the end of it.
pub fn before_tile(number: usize) -> f32 {
    if number == 10 { -178.0 } else { -150.0 }
}

/// Draw `number` with its box's top left at `(x, y)`. Nothing for a number past ten.
pub fn draw(p: Painter, number: usize, x: f32, y: f32) {
    let Some(at) = number.checked_sub(1).filter(|at| *at < FIGURES.len()) else { return };
    if p.is_recording() { return; }
    let made = MADE.with_borrow(|made| made[at]).unwrap_or_else(|| {
        let scale = plx_base::surface::render_scale();
        let (w, h) = (W as i32 * scale, H as i32 * scale);
        let tex = plx_gfx::svg::rasterize(&picture(FIGURES[at]), w, h).map_or(0, |px| plx_gfx::gfx::upload_rgba(0, w, h, px.as_ptr()));
        MADE.with_borrow_mut(|made| made[at] = Some(tex));
        tex
    });
    if made != 0 {
        let (x, y) = (plx_gfx::gfx::snap(x + p.dx) - p.dx, plx_gfx::gfx::snap(y + p.dy) - p.dy);
        p.tex(made, Rect::new(x, y, W, H), 0.0, INK);
    }
}

#[cfg(test)]
#[path = "numbers_tests.rs"]
mod tests;
