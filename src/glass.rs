//! Keeps the blur behind the open notch and the taskbar cards in the glass themes.
use super::*;
use crate::win::frost::{Frost, Painter, Shape};

/// The notch's and the card's. Only made once a glass theme needs them. A thread can have only one painter, so that stays.
#[derive(Default)]
pub struct Glass {
    painter: Option<Painter>,
    /// It was tried, and this PC can't.
    unable: bool,
    sheets: [Option<Frost>; 2],
}

/// How much of the blur is laid over what is behind the open notch. Windows only has one strength, and all of it hides too
/// much there. The cards keep it whole (owner).
const SOFT: f32 = 0.5;

pub const NOTCH: usize = 0;
pub const CARD: usize = 1;

impl Nova {
    /// Has the blur drawn along with everything that window draws.
    pub(super) fn glaze(&self, which: usize, window: &slint::Window) {
        let _ = window.set_rendering_notifier(move |state, _| if matches!(state, slint::RenderingState::AfterRendering) && let Some(n) = nova() {
            n.draw_glass(which);
        });
    }

    /// Draws the blur where the glass is now. Runs with every picture that is drawn of the window.
    pub(super) fn draw_glass(&self, which: usize) {
        let Ok(mut glass) = self.glass.try_borrow_mut() else { return };
        let Some(sheet) = &mut glass.sheets[which] else { return };
        let shape = if which == NOTCH {
            let n = &self.notch;
            Shape { left: n.get_frost_left(), top: n.get_frost_top(), wide: n.get_frost_wide(), tall: n.get_frost_tall(), high: n.get_frost_high(), low: n.get_frost_low(), part: n.get_frost() }
        } else {
            let Some(card) = self.card() else { return };
            let size = card.window().size().to_logical(card.window().scale_factor());
            Shape { left: 0.0, top: card.get_frost_top(), wide: size.width, tall: size.height - 10.0, high: 22.0, low: 22.0, part: card.get_frost() }
        };
        let scale = if which == NOTCH { self.notch.window().scale_factor() } else { self.card().map_or(1.0, |c| c.window().scale_factor()) };
        // A hair inside the edge, so that it never shows around the glass.
        let (edge, s) = (0.5, shape);
        sheet.draw(Shape { left: s.left * scale + edge, top: s.top * scale + edge, wide: (s.wide * scale - 2.0 * edge).max(0.0), tall: (s.tall * scale - 2.0 * edge).max(0.0), high: s.high * scale, low: s.low * scale, part: s.part * if which == NOTCH { SOFT } else { 1.0 } });
    }

    /// Puts the blur right behind its window, or takes it away when nothing needs it.
    pub(super) fn tend_glass(&self) {
        let themed = self.s.borrow().data.theme >= GLASS;
        if !themed && self.glass.borrow().painter.is_none() {
            return;
        }
        let windows = [
            overlay::handle(self.notch.window()).filter(|_| !self.app().get_playing_game() && (themed && self.app().get_view() != "rest" || self.notch.get_frost() > 0.0)),
            self.card().filter(|c| themed && c.get_open() || c.get_frost() > 0.0).and_then(|c| overlay::handle(c.window())).filter(|h| overlay::shown(*h)),
        ];
        let mut fresh = Vec::new();
        {
            let Ok(mut glass) = self.glass.try_borrow_mut() else { return };
            let glass = &mut *glass;
            for (i, window) in windows.into_iter().enumerate() {
                let Some(window) = window else {
                    if !themed {
                        glass.sheets[i] = None;
                    } else if let Some(sheet) = &glass.sheets[i] {
                        sheet.hide();
                    }
                    continue;
                };
                if glass.sheets[i].is_none() && !glass.unable {
                    if glass.painter.is_none() {
                        glass.painter = Painter::new();
                    }
                    glass.sheets[i] = glass.painter.as_ref().and_then(|p| Frost::new(p).ok());
                    glass.unable = glass.sheets[i].is_none();
                    fresh.push(i);
                }
                if let Some(sheet) = &glass.sheets[i] {
                    sheet.under(window);
                    if i == NOTCH {
                        self.notch.global::<Theme>().set_frosted(true);
                    }
                }
            }
        }
        fresh.into_iter().for_each(|i| self.draw_glass(i));
    }
}
