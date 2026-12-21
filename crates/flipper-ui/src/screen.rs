//! What a screen's view model hands back to the shell.
//!
//! A view model owns a screen's state and turns keys and news into a new state
//! and a `View` of it. What it cannot do itself, because it belongs to the shell or
//! to the machine, it asks for: an `Outcome`. The shell carries each one out, so a
//! test can hand a view model keys and read back what it asked for, with no window
//! and nothing reaching the machine.

use crate::key::FlipperKey;

/// Something a view model asks the shell to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Leave the screen for the one it was opened from.
    Back,
    /// Show the press on the selected row, and call the view model's `act` once it
    /// has been drawn.
    Flash(FlipperKey),
    /// Flash a chevron: 1 the left one, 2 the right.
    Chevron(i32),
    /// A notice over the screen, under this menu icon.
    Notice { lines: Vec<String>, icon: i32 },
    /// Ask for a Wi-Fi passphrase, with `error` on the keyboard. `whole` is the
    /// full reason it is asked again, read over the keyboard first when it is
    /// longer than the keyboard's warning holds.
    Passphrase { ssid: String, error: String, whole: String },
    /// Something the machine has to do.
    Do(Effect),
}

/// Something the machine has to do, for whoever asked.
#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    /// The Wi-Fi radio on or off.
    WifiRadio(bool),
    /// A profile's Auto Join.
    WifiAutojoin { name: String, on: bool },
    /// A write whose answer the Wi-Fi page waits on. Handed back to it to run
    /// once the shell allows it.
    Wifi(crate::wifi_page::Write),
}

impl Effect {
    /// What it is called where the shell keeps a record of what was asked for.
    /// `None` for an effect that changes only what flipctl shows.
    pub fn what(&self) -> Option<String> {
        use crate::wifi_page::Write;
        match self {
            Effect::WifiRadio(_) => None,
            Effect::WifiAutojoin { name, .. } => Some(format!("wifi autojoin {name}")),
            Effect::Wifi(Write::Join { name, .. }) => Some(format!("wifi join {name}")),
            Effect::Wifi(Write::Disconnect(name)) => Some(format!("wifi disconnect {name}")),
            Effect::Wifi(Write::Forget(name)) => Some(format!("wifi forget {name}")),
        }
    }
}
