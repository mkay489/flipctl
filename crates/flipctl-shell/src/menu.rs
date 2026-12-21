//! The menus on the panel: their view bound to the window, and the screens and
//! questions their rows lead to. What the menus are and what a key does on them is
//! `flipper_ui::menu`.

#[cfg(feature = "device")]
use crate::apps::{app_labels, app_rows, apply_app_list, apply_manager, MANAGER_TITLE};
#[cfg(feature = "device")]
use crate::detail;
#[cfg(feature = "device")]
use crate::dialog::{Dialog, DialogAct};
#[cfg(all(feature = "device", feature = "wayland"))]
use crate::hosted::BROWSER_BUNDLE;
#[cfg(feature = "device")]
use crate::panel::{Turn, EMPTY_BUTTONS};
#[cfg(feature = "device")]
use crate::screens::apply_boot;
pub use flipper_ui::menu::*;
#[cfg(feature = "device")]
use flipper_ui::screen::{Ask, Outcome, Place};
#[cfg(feature = "device")]
use flipper_ui::source::Source;
#[cfg(feature = "device")]
use flipper_ui::ui::Screen;
use flipper_ui::ui::{ListItem, Root};
#[cfg(feature = "device")]
use std::time::{Duration, Instant};

pub fn labels(list: &[&str]) -> slint::ModelRc<slint::SharedString> {
    slint::ModelRc::new(slint::VecModel::from(
        list.iter().map(|s| slint::SharedString::from(*s)).collect::<Vec<_>>(),
    ))
}

/// The one window, holding both screens. Idle is the root: `view` opens the
/// menu and `back` returns.
pub fn build() -> Root {
    let screen = Root::new().expect("create Root");
    apply_menu(&screen, &MAIN, &flipper_ui::net::Net::default());
    screen.set_real_frame(true);
    screen.set_idle_buttons(labels(&IDLE_LABELS));
    screen.set_menu_buttons(labels(&SOFT_LABELS));
    screen
}

/// Whether an app can be hosted at all: a compositor to run it in, and the code
/// to drive one.
pub fn can_host_apps() -> bool {
    #[cfg(feature = "wayland")]
    {
        flipper_ui::sway::available()
    }
    #[cfg(not(feature = "wayland"))]
    {
        false
    }
}

/// The machine the menus read.
pub fn machine() -> System {
    System { apps: can_host_apps() }
}

/// Put a menu's rows, their live statuses and its card head on the window, and
/// its trail too when `trail`: the breadcrumb is every screen's, so it is the
/// menu's only while the menu is showing.
pub fn bind(screen: &Root, view: &MenuView, trail: bool) {
    let items: Vec<ListItem> = view
        .items
        .iter()
        .map(|r| ListItem {
            label: r.label.into(),
            tag: r.tag.as_str().into(),
            status: r.status.as_str().into(),
            icon: r.icon,
            picture: Default::default(),
            frames: r.frames,
            chevrons: r.chevrons,
            value: r.value.as_str().into(),
            at_start: r.at_start,
            at_end: r.at_end,
            dim: false,
            bar: false,
            bar_fill: 0.0,
            bar_text_x: 0.0,
        })
        .collect();
    screen.set_total(items.len() as i32);
    screen.set_items(slint::ModelRc::new(slint::VecModel::from(items)));
    if trail {
        screen.set_breadcrumb(view.trail.as_str().into());
    }
    // Desktop's row heads the main menu as a card, from the design. Its line
    // comes from the loop's HDMI watch and keeps its last value in between.
    screen.set_menu_head_card(view.head_card);
}

/// `menu` on the window, opened from the main menu, as a frame with no loop shows
/// it.
pub fn apply_menu(screen: &Root, menu: &'static Menu, net: &flipper_ui::net::Net) {
    bind(screen, &Nav::at(menu).view(&machine(), net), true);
}

/// The Desktop card's line: the HDMI or DP mode, or that nothing is plugged in.
/// Opens the DRM devices, so it runs on a watch, not on the render loop.
pub fn hdmi_info() -> String {
    #[cfg(feature = "device")]
    if let Some(mode) = flipper_ui::kms::external_mode() {
        return mode;
    }
    "Waiting for connection...".into()
}

/// What the window was last told about the menu, and the chevron flashing on it.
pub(crate) struct Shown {
    /// The Network menu's `5G Modem` entries as last drawn, so a change in what
    /// ModemManager says redraws the menu only when an entry reads differently: the
    /// signal moving every few seconds is not one.
    pub(crate) modem_entries: Vec<flipper_ui::modem::Entry>,
    /// Which chevron of a selected toggle row is flashing, and until when.
    pub(crate) arrow: Option<(i32, std::time::Instant)>,
    /// The menu's soft key labels as last drawn, which follow the selected row.
    pub(crate) labels_shown: [&'static str; 5],
    /// The Desktop card heads the main menu.
    pub(crate) head_card: bool,
}

#[cfg(feature = "device")]
impl crate::panel::Shell {
    /// Back to the menu a screen was opened from, with that level's own crumb.
    ///
    /// Every screen that is not the menu leaves it the same way, and the trail has
    /// to come back with it: the main menu draws none and a submenu draws its own.
    pub(crate) fn menu_again(&mut self) {
        self.router.show(&self.screen, Screen::Menu);
        self.menu.redraw();
        self.bind_menu();
    }

    /// The menu's rows on the window, if anything they show has changed.
    pub(crate) fn bind_menu(&mut self) {
        if self.menu.take_dirty() {
            let view = self.menu.view(&machine(), &self.net_now);
            bind(&self.screen, &view, self.router.at() == Screen::Menu);
            self.nav.head_card = view.head_card;
        }
    }

    /// What the menu asked for, with the boot menu offering `kernels`.
    fn run_menu(&mut self, outcomes: Vec<Outcome>, kernels: flipper_ui::boot::Kernels) {
        for outcome in outcomes {
            match outcome {
                Outcome::Open(Place::Boot) => self.open_boot(kernels),
                other => self.run(other),
            }
        }
        self.bind_menu();
    }

    /// Go to a screen a menu row leads to.
    pub(crate) fn open(&mut self, place: Place) {
        match place {
            Place::Idle => {
                self.router.show(&self.screen, Screen::Idle);
                eprintln!("screen         idle");
            }
            Place::Detail(which) => self.open_detail(which),
            Place::Wifi => self.open_wifi(),
            Place::Apps => self.open_apps(),
            Place::Manager => self.open_manager(),
            Place::Boot => self.open_boot(flipper_ui::boot::Kernels::default()),
        }
    }

    /// Ask what a row needs to know first.
    pub(crate) fn ask(&mut self, ask: Ask) {
        match ask {
            Ask::ClearAirplane => {
                self.modal.dialog = Some(Dialog {
                    lines: vec![
                        "To use 5G Modem you need".into(),
                        "to turn off Airplane Mode".into(),
                    ],
                    left: "Cancel",
                    right: "Turn Off",
                    act: DialogAct::ClearAirplane,
                });
            }
            Ask::UsbPower => {
                if let Some(port) = flipper_ui::usb_pd::Port::read() {
                    self.ask_usb_power(port);
                }
            }
        }
    }

    /// Open one of the detail screens from the menu row under the cursor.
    pub(crate) fn open_detail(&mut self, which: Detail) {
        // A `5G Modem` entry opens its own modem.
        self.detail_page.live = Some(if which == Detail::Modem {
            detail::Live::modem(self.menu.modem_key(&machine()))
        } else {
            detail::Live::open(which)
        });
        self.detail_page.parked = None;
        self.detail_page.offset = 0;
        self.detail_page.qr = false;
        // Build the rows now rather than waiting for the poller: its first fetch
        // can equal the value the watch started with, in which case it never
        // reports dirty and the previous screen's rows would stay.
        self.detail_page.dirty = true;
        self.detail_page.applying = detail::Applying::No;
        self.detail_page.apply_job = None;
        // Push the crumb so the trail reads "> Settings > Battery info", which is
        // what the prototype's stack-derived breadcrumb gives.
        self.menu.leave();
        let trail = self.menu.crumb(which.title());
        self.screen.set_breadcrumb(trail.as_str().into());
        self.router.show(
            &self.screen,
            match which {
                Detail::Ethernet => Screen::Ethernet,
                Detail::Modem => Screen::Modem,
                _ => Screen::Detail,
            },
        );
        eprintln!("detail         {}", which.title());
    }

    /// The Wi-Fi page, with its two pollers. They start here and stop when the
    /// page is left, which is what wifi.js's enter() and exit() do: a scan list and
    /// the saved profiles are several nmcli processes a minute between them, and
    /// nothing else on the device wants either.
    fn open_wifi(&mut self) {
        self.wifi_page.open();
        self.menu.leave();
        let trail = self.menu.crumb("Wi-Fi");
        self.screen.set_breadcrumb(trail.as_str().into());
        self.router.show(&self.screen, Screen::Wifi);
        // `pressed` is shared, so a flash still running here would land on
        // whichever row is selected on arrival.
        self.press.cancel();
        eprintln!("screen         wi-fi");
    }

    fn open_apps(&mut self) {
        // Read the folder again: a bundle copied onto the device between two
        // visits belongs in this list.
        let scan = Instant::now();
        self.app_list.apps = flipper_ui::bundle::discover_all(&self.app_roots);
        self.app_list.dirty = true;
        eprintln!(
            "apps           {} found in {:.1}ms",
            self.app_list.apps.len(),
            scan.elapsed().as_secs_f32() * 1000.0
        );
        // Opened at the top, whatever folder was last looked in: the list is
        // entered from the menu, and arriving deep inside it with no sign of where
        // would read as a bug.
        self.app_list.path.clear();
        self.app_list.selected = 0;
        self.app_list.scroll = 0;
        let rows = app_rows(&self.app_list.apps, &self.app_list.path);
        apply_app_list(
            &self.screen,
            &app_labels(&self.app_list.apps, &rows, &self.app_list.path),
            self.app_list.selected,
            &EMPTY_BUTTONS,
            self.app_list.scroll,
            &self.app_list.path,
        );
        self.router.show(&self.screen, Screen::Apps);
        // `pressed` is shared by both lists, so a flash still running here would
        // land on whichever app row is selected on arrival.
        self.press.cancel();
        eprintln!("screen         apps");
    }

    fn open_manager(&mut self) {
        // A place a person settles into and comes back to, which is what earns a
        // card. It stays in the stack until Close or Kill, the same as a tracked
        // submenu.
        self.deck.recents.open(MANAGER_TITLE, flipper_ui::switcher::Kind::Screen);
        self.app_list.apps = flipper_ui::bundle::discover_all(&self.app_roots);
        self.app_list.dirty = true;
        self.mgr.install = false;
        self.mgr.selected = 0;
        self.mgr.scroll = 0;
        self.mgr.info = None;
        apply_manager(
            &self.screen,
            &self.app_list.apps,
            &self.mgr.offers,
            self.mgr.pickable,
            self.mgr.install,
            self.mgr.selected,
            self.mgr.scroll,
        );
        self.router.show(&self.screen, Screen::Manager);
        self.press.cancel();
        eprintln!("screen         app manager");
    }

    /// The boot menu, which arms and boots on threads of its own, so a test never
    /// opens it.
    ///
    /// No auto-start: this menu was opened by somebody already using the machine,
    /// so there is nothing for a timer to rescue and the only thing it could do is
    /// take the session away from whoever opened it. The standalone boot menu keeps
    /// it.
    fn open_boot(&mut self, kernels: flipper_ui::boot::Kernels) {
        if !self.effects.allow("boot menu") {
            return;
        }
        let menu = flipper_ui::boot_menu::BootMenu::open(
            flipper_ui::theme::count::BOOT_VISIBLE_ROWS,
            flipper_ui::boot_menu::AutoStart::Off,
            kernels,
        );
        apply_boot(&self.screen, &menu);
        self.boot_screen.menu = Some(menu);
        self.screen.set_breadcrumb("".into());
        self.router.show(&self.screen, Screen::Boot);
        eprintln!("screen         boot menu");
    }

    /// Turn Debug Mode, which adds or drops rows above its own and in the main menu, so
    /// each level of the stack, the open one included, is pointed back at the row it
    /// had selected. The Debug Mode row and the System Update page both come here.
    pub(crate) fn set_debug(&mut self, on: bool) {
        let m = machine();
        let held = self.menu.hold(&m);
        if self.effects.allow(format!("save debug mode {on}")) {
            flipper_ui::settings::set_debug_mode(on);
        } else {
            flipper_ui::settings::hold_debug_mode(on);
        }
        eprintln!("settings       debug mode {}", if on { "on" } else { "off" });
        self.menu.restore(&m, held);
        self.bind_menu();
    }

    /// The menu's keys, and the soft keys of whatever screen is left: the last
    /// stop for a key nothing above took.
    pub(crate) fn menu_key(
        &mut self,
        event: flipper_ui::KeyEvent,
        on_menu_now: bool,
        slot: Option<usize>,
        labelled_soft: bool,
    ) {
        if on_menu_now {
            if let Some(out) = self.menu.key(event, &machine(), &self.net_now) {
                self.run_menu(out, flipper_ui::boot::Kernels::default());
                return;
            }
        }
        match event.key {
            flipper_ui::FlipperKey::Ok => {
                self.press.row(flipper_ui::FlipperKey::Ok, Instant::now() + self.flash)
            }
            // A labelled soft key inverts first and acts when the flash ends.
            _ if labelled_soft => match slot {
                Some(i) => self.press.soft(event.key, i, Instant::now() + self.flash),
                None => self.press.row(event.key, Instant::now() + self.flash),
            },
            _ => {}
        }
    }

    /// Run on a light pattern's row, once it has flashed: show it on the LEDs.
    pub(crate) fn preview_act(&mut self) {
        let out = self.menu.preview(&machine());
        self.run_all(out);
    }

    /// Ok on a menu row, once it has flashed: do what the row says.
    pub(crate) fn menu_act(&mut self, kernels: flipper_ui::boot::Kernels) -> Turn {
        let Some(out) = self.menu.act(&machine(), &self.net_now) else {
            return Turn::Next;
        };
        self.run_menu(out, kernels);
        Turn::Carry
    }

    /// The Network menu's modem rows, when a modem came, went or changed.
    pub(crate) fn modem_rows_tick(&mut self) {
        if std::ptr::eq(self.menu.menu(), &NETWORK) && self.router.at() == Screen::Menu {
            let fresh = machine().modems();
            if fresh != self.nav.modem_entries {
                self.nav.modem_entries = fresh;
                self.menu.redraw();
            }
        }
    }

    /// Radio state moved: the rows that read it, and a captive portal's sign-in.
    pub(crate) fn net_tick(&mut self) {
        if self.net.take_dirty() {
            #[cfg(feature = "wayland")]
            let was = self.net_now.portal;
            self.net_now = self.net.get();
            // Behind a captive portal: the Browser opens on the page that brings the
            // portal's sign-in up. Once each time a network turns out to be one, not on
            // every reading after, so closing it is not undone by the next recheck.
            // Nothing when it is not installed: there is no network to install it
            // over.
            #[cfg(feature = "wayland")]
            if self.net_now.portal && !was {
                self.app_list.apps = flipper_ui::bundle::discover_all(&self.app_roots);
                self.app_list.dirty = true;
                let browser = self
                    .app_list
                    .apps
                    .iter()
                    .position(|a| a.bundle.file_name().is_some_and(|f| f == BROWSER_BUNDLE));
                match browser {
                    Some(at) if can_host_apps() => {
                        let page = flipper_ui::net::portal_page();
                        eprintln!("net            behind a captive portal, opening {page}");
                        self.hosting.launch_args =
                            Some((self.app_list.apps[at].name.clone(), vec![page]));
                        let _ = self.open_app(at, "for a captive portal");
                    }
                    _ => {
                        eprintln!("net            behind a captive portal, and no Browser to open")
                    }
                }
            }
            self.menu.redraw();
            // The settings modal puts Disconnect at the top only for the live
            // connection, and which one that is may be what just changed.
            self.wifi_page.net_changed(&self.net_now);
        }
    }

    /// The menu's rows, scroll, selection and soft-key labels.
    pub(crate) fn menu_view_tick(&mut self) {
        let m = machine();
        self.menu.clamp(&m);
        self.bind_menu();
        self.screen.set_selected(self.menu.selected);
        self.screen.set_scroll(self.menu.scroll);
        let want_labels = menu_labels(self.menu.row(&m));
        if want_labels != self.nav.labels_shown {
            self.screen.set_menu_buttons(labels(&want_labels));
            self.nav.labels_shown = want_labels;
        }
    }

    /// The Desktop card's HDMI line, while the card is up.
    pub(crate) fn hdmi_tick(&mut self) {
        match self.router.at() {
            Screen::Menu if self.nav.head_card => {
                let w = self.home.hdmi_live.get_or_insert_with(|| {
                    flipper_ui::watch::Watch::spawn(
                        "watch-hdmi",
                        Duration::from_secs(1),
                        String::new(),
                        hdmi_info,
                    )
                });
                if w.take_dirty() {
                    self.screen.set_menu_head_info(w.get().as_str().into());
                }
            }
            Screen::Switcher => {}
            _ => self.home.hdmi_live = None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    /// Every menu, walked from the main one.
    fn all_menus() -> Vec<&'static Menu> {
        let mut out = vec![&MAIN];
        let mut at = 0;
        while at < out.len() {
            for row in out[at].rows {
                if let Act::Sub(next) = row.act {
                    if !out.iter().any(|m| std::ptr::eq(*m, next)) {
                        out.push(next);
                    }
                }
            }
            at += 1;
        }
        out
    }

    fn all_rows() -> impl Iterator<Item = &'static Row> {
        all_menus().into_iter().flat_map(|m| m.rows.iter())
    }

    /// list.slint's icon table: index to file.
    fn icon_table() -> std::collections::HashMap<i32, PathBuf> {
        let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("../flipper-ui/ui");
        let src = std::fs::read_to_string(ui.join("list.slint")).expect("list.slint");
        src.lines()
            .filter_map(|line| {
                let (_, rest) = line.split_once("i == ")?;
                let (n, rest) = rest.split_once(' ')?;
                let (_, rest) = rest.split_once("@image-url(\"")?;
                let (file, _) = rest.split_once('"')?;
                Some((n.parse().ok()?, ui.join(file)))
            })
            .collect()
    }

    fn png_size(path: &Path) -> (u32, u32) {
        let b = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let be = |at: usize| u32::from_be_bytes(b[at..at + 4].try_into().unwrap());
        (be(16), be(20))
    }

    /// Title Case, as the menus write it: every word capitalised but the short ones
    /// inside a label.
    fn title_case(label: &str) -> bool {
        const SMALL: [&str; 9] = ["a", "an", "and", "the", "of", "to", "in", "on", "for"];
        label.split(' ').enumerate().all(|(i, word)| match word.chars().next() {
            Some(c) if c.is_ascii_lowercase() => i > 0 && SMALL.contains(&word),
            _ => true,
        })
    }

    #[test]
    fn every_icon_is_in_the_table_and_its_frames_are_its_strip() {
        let table = icon_table();
        assert!(table.len() > 10, "list.slint's icon table did not parse");
        for row in all_rows().filter(|r| r.icon != 0) {
            let file = table
                .get(&row.icon)
                .unwrap_or_else(|| panic!("{}: icon {} is not in list.slint", row.label, row.icon));
            let (w, h) = png_size(file);
            assert_eq!(h % w, 0, "{} is not a strip of square frames", file.display());
            let strip = (h / w) as i32;
            assert!(
                row.frames == 1 || row.frames == strip,
                "{}: {} frames, the strip has {strip}",
                row.label,
                row.frames
            );
        }
    }

    #[test]
    fn labels_are_printable_ascii_in_title_case() {
        let titles = all_menus().into_iter().map(|m| m.title);
        let details = [
            Detail::System,
            Detail::Ethernet,
            Detail::Routing,
            Detail::Disk,
            Detail::Battery,
            Detail::Modem,
            Detail::Update,
            Detail::Profile,
            Detail::Revisions,
        ]
        .map(Detail::title);
        for label in all_rows().map(|r| r.label).chain(titles).chain(details) {
            assert!(label.bytes().all(|b| (32..127).contains(&b)), "{label:?} is not ASCII");
            assert!(title_case(label), "{label:?} is not Title Case");
        }
    }

    #[test]
    fn a_row_is_named_as_the_screen_it_opens() {
        for row in all_rows() {
            match row.act {
                Act::Sub(menu) => assert_eq!(row.label, menu.title),
                Act::Detail(detail) => assert_eq!(row.label, detail.title()),
                _ => {}
            }
        }
    }

    #[test]
    fn trails_walk_down_from_the_main_menu() {
        assert_eq!(menu_trail(&MAIN), "");
        assert_eq!(menu_trail(&NETWORK), "> Network");
        assert_eq!(menu_trail(&LEDS), "> Settings > Haptics & LEDs > LED Brightness");
        for menu in all_menus().into_iter().skip(1) {
            let trail = menu_trail(menu);
            assert!(trail.starts_with("> ") && trail.ends_with(menu.title), "{trail}");
        }
        let stack = [(&MAIN, 0, 0), (&SETTINGS, 5, 0), (&SYSTEM, 0, 0)];
        assert_eq!(crumb(&stack, "Disk Info"), "> Settings > System > Disk Info");
    }

    #[test]
    fn chevrons_follow_the_brackets() {
        assert_eq!(chevrons_of("< ON >"), (1, "ON".into()));
        assert_eq!(chevrons_of("< OFF >"), (1, "OFF".into()));
        assert_eq!(chevrons_of("< 50% >"), (2, "50%".into()));
        assert_eq!(chevrons_of("<>"), (0, "<>".into()));
        assert_eq!(chevrons_of("< >"), (0, "< >".into()));
        assert_eq!(chevrons_of("Connected"), (0, "Connected".into()));
    }

    #[test]
    fn only_an_animation_timing_offers_play() {
        let fade_in = LEDS.rows.iter().find(|r| matches!(r.act, Act::Anim(_))).unwrap();
        let link = LEDS.rows.iter().find(|r| matches!(r.act, Act::Led(_))).unwrap();
        assert_eq!(menu_labels(Some(fade_in))[4], "Play");
        assert_eq!(menu_labels(Some(link)), SOFT_LABELS);
        assert_eq!(menu_labels(None), SOFT_LABELS);
    }

    #[test]
    fn card_menus_are_found_by_their_titles() {
        for menu in [&NETWORK, &SETTINGS] {
            assert!(is_card_menu(menu));
            assert!(std::ptr::eq(card_menu(menu.title).unwrap(), menu));
        }
        assert!(!is_card_menu(&POWER));
        assert!(card_menu(POWER.title).is_none());
    }

    #[test]
    fn radio_rows_read_the_radio_state() {
        let net = |airplane, wifi_enabled, wifi_connected, ssid: &str| flipper_ui::net::Net {
            airplane,
            wifi_enabled,
            wifi_connected,
            ssid: ssid.into(),
            ..Default::default()
        };
        let m = machine();
        let row_status = |stat: &Stat, net: &flipper_ui::net::Net| row_status(stat, net, &m);
        assert_eq!(row_status(&Stat::None, &net(false, true, true, "x")), "");
        assert_eq!(row_status(&Stat::Airplane, &net(true, false, false, "")), "< ON >");
        assert_eq!(row_status(&Stat::Airplane, &net(false, true, false, "")), "< OFF >");
        assert_eq!(row_status(&Stat::Wifi, &net(false, false, false, "")), "OFF");
        assert_eq!(row_status(&Stat::Wifi, &net(false, true, false, "")), "Not connected");
        assert_eq!(row_status(&Stat::Wifi, &net(false, true, true, "")), "Connected");
        assert_eq!(row_status(&Stat::Wifi, &net(false, true, true, "Home")), "Home");
    }
}
