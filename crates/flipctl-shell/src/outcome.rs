//! Carrying out what a screen's view model asks for.
//!
//! A view model changes only its own state. Everything else it wants, the flash, a
//! dialog, the keyboard, a screen change or something the machine has to do, comes
//! back as an `Outcome`, and this is the one place they are done.

use std::time::{Duration, Instant};

use flipper_ui::screen::{Effect, Outcome};
use flipper_ui::theme::timing;
use flipper_ui::ui::Screen;

use crate::dialog::{Dialog, DialogAct, KbFor, DIALOG_MAX_LINES, DIALOG_TEXT_W, KB_WARNING_W};
use crate::panel::Shell;

impl Shell {
    pub(crate) fn run_all(&mut self, outcomes: Vec<Outcome>) {
        for outcome in outcomes {
            self.run(outcome);
        }
    }

    pub(crate) fn run(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Back => self.menu_again(),
            Outcome::Flash(key) => self.press.row(key, Instant::now() + self.flash),
            Outcome::Chevron(side) => {
                self.nav.arrow = Some((
                    side,
                    Instant::now() + Duration::from_millis(timing::CHEVRON_FLASH_MS as u64),
                ));
            }
            Outcome::Notice { lines, icon } => {
                self.modal.dialog =
                    Some(Dialog { lines, left: "", right: "", act: DialogAct::Notice(icon) });
            }
            Outcome::Passphrase { ssid, error, whole } => {
                self.keyboard.input =
                    Some(flipper_ui::keyboard::TextInput::new(&format!("Password for {ssid}"), ""));
                self.keyboard.purpose = KbFor::Passphrase { ssid, error };
                // More than the keyboard's two lines can hold is read in full
                // first, over it.
                if flipper_ui::font::wrap(&whole, KB_WARNING_W, usize::MAX).len() > 2 {
                    self.modal.dialog = Some(Dialog {
                        lines: flipper_ui::font::wrap(&whole, DIALOG_TEXT_W, DIALOG_MAX_LINES),
                        left: "Back",
                        right: "",
                        act: DialogAct::None,
                    });
                }
                self.keyboard.dirty = true;
                self.router.show(&self.screen, Screen::TextInput);
            }
            Outcome::Do(effect) => self.perform(effect),
        }
    }

    /// Something the machine has to do, if the shell's effects allow it.
    fn perform(&mut self, effect: Effect) {
        if let Some(what) = effect.what() {
            if !self.effects.allow(what) {
                return;
            }
        }
        match effect {
            Effect::WifiRadio(on) => self.net.set_wifi_enabled(on),
            Effect::WifiAutojoin { name, on } => flipper_ui::wifi::set_autoconnect(&name, on),
            Effect::Wifi(write) => self.wifi_page.run(write),
        }
    }
}
