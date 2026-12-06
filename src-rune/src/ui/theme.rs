//! The colours and the component kit every screen draws with.

use rune::{Color, oklch};
use rune_kit::{Kit, PaletteFocus, PaletteSeed};

thread_local! {
    static KIT: &'static Kit = Box::leak(Box::new(build()));
}

fn build() -> Kit {
    let mut kit = Kit::from_palette_focus(
        PaletteSeed {
            bg: background(),
            fg: oklch(0.96, 0.01, 255.),
            accent: accent(),
        },
        PaletteFocus::Accent,
    );
    // The primary button wears Qaptar's colour instead of the kit's white.
    kit.c.bg_icon_button_contrast = accent();
    kit.c.submit_fg = Color::WHITE;
    kit.c.submit_hover = oklch(0.67, 0.19, 277.);
    kit.c.submit_highlight = oklch(0.7, 0.18, 277.);
    kit
}

/// The kit, derived once from Qaptar's palette.
pub fn kit() -> &'static Kit {
    KIT.with(|kit| *kit)
}

/// The window behind everything.
pub fn background() -> Color {
    oklch(0.158, 0.025, 258.)
}

/// The top bar, which is the window's titlebar: a shade above the window, as
/// a macOS toolbar is.
pub fn bar() -> Color {
    oklch(0.175, 0.025, 258.)
}

/// Qaptar's colour: the primary action, the chosen option, progress. Green
/// and red are kept for feedback.
pub fn accent() -> Color {
    oklch(0.62, 0.2, 277.)
}

/// Feedback that something went well, or a level that is fine.
pub fn success() -> Color {
    oklch(0.74, 0.17, 155.)
}

/// A capture under way.
pub fn recording() -> Color {
    oklch(0.66, 0.2, 25.)
}

/// A meter's light at `share` of full scale: green, yellow near the top,
/// red where it clips.
pub fn level(share: f32) -> Color {
    if share > 0.92 {
        recording()
    } else if share > 0.75 {
        warning()
    } else {
        success()
    }
}

pub fn warning() -> Color {
    oklch(0.8, 0.15, 80.)
}

pub fn ink() -> Color {
    kit().c.text_base
}

pub fn ink_muted() -> Color {
    kit().c.text_muted
}

pub fn ink_faint() -> Color {
    kit().c.text_faint
}

/// Cards and sections.
pub fn surface() -> Color {
    kit().c.layer_01
}

pub fn hairline() -> Color {
    kit().c.border_base
}
