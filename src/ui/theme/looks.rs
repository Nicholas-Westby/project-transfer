//! The looks: what each theme shows on screen, worked out from the one
//! list of themes (`ThemeChoice`).

use super::palettes;
use crate::model::ThemeChoice;
use egui::Theme;

/// What a theme looks like on screen: Match system shows Dark or Light.
/// Declared in the order of the choices that show them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    Dark,
    Light,
    HighContrast,
    FutureNeon,
    LegalPad,
    Blueprint,
    GreenScreen,
    Chalkboard,
    Cartoon,
    Whiteboard,
    Anime,
    Denim,
    Nature,
    Bubbles,
}

impl Look {
    /// Every look, in the order of their declaration: one for each choice
    /// but Match system, worked out from the one list of themes. The
    /// palettes are kept in this order (`palettes::of`).
    pub const ALL: [Look; ThemeChoice::ALL.len() - 1] = {
        let mut all = [Look::Dark; ThemeChoice::ALL.len() - 1];
        let (mut i, mut n) = (0, 0);
        while i < ThemeChoice::ALL.len() {
            if let Some(look) = Look::own(ThemeChoice::ALL[i]) {
                assert!(
                    look as usize == n,
                    "a look is declared in its choice's place"
                );
                all[n] = look;
                n += 1;
            }
            i += 1;
        }
        assert!(n == all.len(), "only Match system has no look of its own");
        all
    };

    /// The look `choice` shows whatever the system asks for: all have one
    /// but Match system.
    const fn own(choice: ThemeChoice) -> Option<Look> {
        Some(match choice {
            ThemeChoice::System => return None,
            ThemeChoice::Dark => Look::Dark,
            ThemeChoice::Light => Look::Light,
            ThemeChoice::HighContrast => Look::HighContrast,
            ThemeChoice::FutureNeon => Look::FutureNeon,
            ThemeChoice::LegalPad => Look::LegalPad,
            ThemeChoice::Blueprint => Look::Blueprint,
            ThemeChoice::GreenScreen => Look::GreenScreen,
            ThemeChoice::Chalkboard => Look::Chalkboard,
            ThemeChoice::Cartoon => Look::Cartoon,
            ThemeChoice::Whiteboard => Look::Whiteboard,
            ThemeChoice::Anime => Look::Anime,
            ThemeChoice::Denim => Look::Denim,
            ThemeChoice::Nature => Look::Nature,
            ThemeChoice::Bubbles => Look::Bubbles,
        })
    }

    /// What `choice` shows while the system asks for `system`.
    pub fn of(choice: ThemeChoice, system: Theme) -> Look {
        Look::own(choice).unwrap_or(match system {
            Theme::Dark => Look::Dark,
            Theme::Light => Look::Light,
        })
    }

    /// The egui theme it is drawn from.
    pub fn theme(self) -> Theme {
        match palettes::of(self).dark {
            true => Theme::Dark,
            false => Theme::Light,
        }
    }
}
