use super::*;

#[test]
fn every_number_is_an_outline_that_keeps_to_its_box() {
    let (w, h) = (W as usize, H as usize);
    for (at, figure) in FIGURES.iter().enumerate() {
        let px = plx_gfx::svg::rasterize(&picture(figure), w as i32, h as i32).expect("draws");
        let ink = |x: usize, y: usize| px[(y * w + x) * 4 + 3];
        let inked = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| ink(x, y) > 128).count();
        assert!(inked > 1_500 && inked < w * h / 5, "{}: {inked} px: a line, not a solid figure", at + 1);
        assert!((0..h).all(|y| ink(0, y) == 0 && ink(w - 1, y) == 0) && (0..w).all(|x| ink(x, 0) == 0 && ink(x, h - 1) == 0), "{} is cut", at + 1);
    }
}
