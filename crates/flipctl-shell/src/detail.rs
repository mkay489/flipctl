//! The detail screens on the panel: their rows bound to the window, the 5G Modem
//! page and the QR code drawn, and the keys over them. What the screens hold
//! and show is `flipper_ui::detail`.

#[cfg(feature = "device")]
use crate::dialog::{Dialog, DialogAct};
#[cfg(feature = "device")]
use crate::menu;
#[cfg(feature = "device")]
use crate::panel::Key;
pub use flipper_ui::detail::*;
use flipper_ui::job::Job;
#[cfg(feature = "device")]
use flipper_ui::job::Poll;
#[cfg(feature = "device")]
use flipper_ui::theme::timing;
#[cfg(feature = "device")]
use flipper_ui::ui::Screen;
#[cfg(feature = "device")]
use flipper_ui::FlipperKey;
#[cfg(feature = "device")]
use std::time::{Duration, Instant};

/// The commit this flipctl was built from, which `build.rs` records. In the QR
/// rather than on the page.
pub const COMMIT: &str = env!("FLIPCTL_COMMIT");

/// Rows as detail.slint takes them.
pub fn detail_rows(rows: &[DetailRow]) -> slint::ModelRc<flipper_ui::ui::DetailRow> {
    let rows: Vec<flipper_ui::ui::DetailRow> = rows
        .iter()
        .map(|r| flipper_ui::ui::DetailRow {
            kind: r.kind,
            label: r.label.as_str().into(),
            value: r.value.as_str().into(),
            percent: r.percent,
            dim: r.dim,
        })
        .collect();
    slint::ModelRc::new(slint::VecModel::from(rows))
}

/// Strings as a Slint model.
pub fn strings(list: &[String]) -> slint::ModelRc<slint::SharedString> {
    slint::ModelRc::new(slint::VecModel::from(
        list.iter().map(|s| slint::SharedString::from(s.as_str())).collect::<Vec<_>>(),
    ))
}

/// The Ethernet page's cards as ethernet.slint takes them.
pub fn eth_cards(links: &[EthLink]) -> slint::ModelRc<flipper_ui::ui::EthLink> {
    let links: Vec<flipper_ui::ui::EthLink> = links
        .iter()
        .map(|l| flipper_ui::ui::EthLink {
            name: l.name.as_str().into(),
            connected: l.connected,
            ipv4: l.ipv4.as_str().into(),
            ipv6: l.ipv6.as_str().into(),
            speed: l.speed.as_str().into(),
            rx: l.rx.as_str().into(),
            tx: l.tx.as_str().into(),
            method: l.method.as_str().into(),
        })
        .collect();
    slint::ModelRc::new(slint::VecModel::from(links))
}

/// An interface's dump as ethernet.slint takes it.
pub fn eth_rows(rows: &[EthDetailRow]) -> slint::ModelRc<flipper_ui::ui::EthDetailRow> {
    let rows: Vec<flipper_ui::ui::EthDetailRow> = rows
        .iter()
        .map(|r| flipper_ui::ui::EthDetailRow {
            kind: r.kind,
            top: r.top,
            label: r.label.as_str().into(),
            value: r.value.as_str().into(),
            speed: r.speed.as_str().into(),
            rx: r.rx.as_str().into(),
            tx: r.tx.as_str().into(),
        })
        .collect();
    slint::ModelRc::new(slint::VecModel::from(rows))
}

/// Put the 5G Modem app's main page on its screen.
pub fn apply_modem(screen: &flipper_ui::ui::Root, m: &ModemScreen) {
    use flipper_ui::modem::Tone;
    use flipper_ui::ui::{ModemItem, ModemRun};
    let v = m.view();
    let selected = m.selected.min(v.items.len().saturating_sub(1));
    let px = |v: i32| v as f32;
    let runs: Vec<ModemRun> = v
        .runs
        .iter()
        .map(|r| ModemRun {
            x: px(r.x),
            y: px(r.y),
            text: r.text.as_str().into(),
            item: r.item as i32,
            dim: r.tone == Tone::Dim,
            right: r.right,
        })
        .collect();
    let items: Vec<ModemItem> =
        v.items.iter().map(|i| ModemItem { y: px(i.y), h: px(i.h) }).collect();
    let dividers: Vec<f32> = v.dividers.iter().map(|&d| px(d)).collect();
    screen.set_modem_runs(slint::ModelRc::new(slint::VecModel::from(runs)));
    screen.set_modem_items(slint::ModelRc::new(slint::VecModel::from(items)));
    screen.set_modem_dividers(slint::ModelRc::new(slint::VecModel::from(dividers)));
    screen.set_modem_selected(selected as i32);
    screen.set_modem_bars_show(v.bars.is_some());
    if let Some(b) = v.bars {
        screen.set_modem_bars_x(px(b.x));
        screen.set_modem_bars_y(px(b.y));
        screen.set_modem_bars_lit(i32::from(b.lit));
        let signal = v.items.iter().position(|i| i.what == flipper_ui::modem::What::Signal);
        screen.set_modem_bars_item(signal.map_or(-1, |i| i as i32));
    }
    screen.set_modem_message(v.message.as_str().into());
    screen.set_modem_buttons(crate::menu::labels(&m.buttons()));
}

/// A page as a QR code of plain text, a pixel a module in the two tokens the panel
/// has, with a square left white in the middle for an icon.
///
/// The icon's square is modules the decoder has to rebuild from error correction,
/// so the code is always the largest the panel holds, where the square is the
/// smallest share of it, and at least level M, which mends about 15% of the
/// codewords against the square's nine or so. The boost takes it higher whenever
/// the text leaves room. When the text is more than that holds, lines come off the
/// end until it fits, so the identity at the top always does.
pub fn qr_image(lines: &[String]) -> Option<slint::Image> {
    use flipper_ui::theme::color::{BLACK, WHITE};
    use qrcodegen::{QrCode, QrCodeEcc, QrSegment, Version};
    let version = Version::new(qr_max_version());
    let code = (1..=lines.len()).rev().find_map(|n| {
        let text = lines[..n].join("\n");
        let segs = [QrSegment::make_bytes(text.as_bytes())];
        QrCode::encode_segments_advanced(&segs, QrCodeEcc::Medium, version, version, None, true)
            .ok()
    })?;
    let n = code.size() as u32;
    let icon = flipper_ui::theme::metric::QR_ICON;
    let from = (code.size() - icon) / 2;
    let hole = from..from + icon;
    let mut buffer = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(n, n);
    for (i, px) in buffer.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = ((i as u32 % n) as i32, (i as u32 / n) as i32);
        let blank = hole.contains(&x) && hole.contains(&y);
        let v = if code.get_module(x, y) && !blank { BLACK.0 } else { WHITE.0 };
        *px = slint::Rgb8Pixel { r: v, g: v, b: v };
    }
    Some(slint::Image::from_rgb8(buffer))
}

/// The detail screen that is open, and where it is scrolled to.
pub(crate) struct Page {
    /// The open detail screen and its poller, or None on a menu. Dropping this is
    /// the equivalent of the prototype's `exit()`: the polling thread stops.
    pub(crate) live: Option<Live>,
    pub(crate) offset: i32,
    /// Whether the detail page is showing as its QR code.
    pub(crate) qr: bool,
    /// System info while Software Revisions is open over it, with where it was
    /// scrolled to. Kept rather than reopened, so its poller stays warm and Back
    /// lands on the same line.
    pub(crate) parked: Option<(Live, i32)>,
    /// The Ethernet page's selected card, and its open dump.
    pub(crate) eth_selected: i32,
    pub(crate) eth_open: bool,
    pub(crate) eth_scroll: f32,
    pub(crate) eth_content_h: f32,
    /// Set when a key moved the scroll, so the rows are rebuilt on the next frame
    /// even though the poller has nothing new.
    pub(crate) dirty: bool,
    pub(crate) applying: Applying,
    pub(crate) apply_job: Option<Job<flipper_ui::update::Progress>>,
}

#[cfg(feature = "device")]
impl crate::panel::Shell {
    /// A detail screen owns its keys: up and down scroll, esc returns to
    /// the menu that opened it, and Update's run key starts the update.
    pub(crate) fn ethernet_key(&mut self, event: flipper_ui::KeyEvent) -> Key {
        let Some(Live::Ethernet(w)) = self.detail_page.live.as_ref() else {
            return Key::Passed;
        };
        let ifaces = w.get();
        let count = ifaces.len() as i32;
        // The dump owns every key while it is open, and scrolls a row at a
        // time rather than a pixel: landing between rows would clip the
        // text at both ends of the viewport.
        if self.detail_page.eth_open {
            let step = flipper_ui::theme::metric::ETH_MODAL_LINE_H as f32;
            let max = (self.detail_page.eth_content_h
                - (flipper_ui::theme::metric::ETH_MODAL_H
                    - 2 * flipper_ui::theme::metric::ETH_MODAL_PAD_Y) as f32)
                .max(0.0);
            match event.key {
                FlipperKey::Down => {
                    self.detail_page.eth_scroll = (self.detail_page.eth_scroll + step).min(max);
                    self.detail_page.dirty = true;
                }
                FlipperKey::Up => {
                    self.detail_page.eth_scroll = (self.detail_page.eth_scroll - step).max(0.0);
                    self.detail_page.dirty = true;
                }
                FlipperKey::Escape | FlipperKey::Back => {
                    self.detail_page.eth_open = false;
                    self.detail_page.eth_scroll = 0.0;
                    self.detail_page.dirty = true;
                }
                _ => {}
            }
            return Key::Taken;
        }
        match event.key {
            FlipperKey::Down if count > 0 => {
                self.detail_page.eth_selected =
                    (self.detail_page.eth_selected + 1).rem_euclid(count);
                self.detail_page.dirty = true;
            }
            FlipperKey::Up if count > 0 => {
                self.detail_page.eth_selected =
                    (self.detail_page.eth_selected - 1).rem_euclid(count);
                self.detail_page.dirty = true;
            }
            // Only a connected card opens: a disconnected one has nothing
            // to show, which is also why its chevron is suppressed.
            FlipperKey::Ok | FlipperKey::Run => {
                if ifaces.get(self.detail_page.eth_selected as usize).is_some_and(|i| i.connected) {
                    self.detail_page.eth_open = true;
                    self.detail_page.eth_scroll = 0.0;
                    self.detail_page.dirty = true;
                }
            }
            FlipperKey::Escape | FlipperKey::Back => {
                self.press.soft(FlipperKey::Escape, 0, Instant::now() + self.flash);
            }
            _ => {}
        }
        Key::Taken
    }

    /// A detail screen's keys: the modem's main page, Update's unlock taps, and the
    /// rows of any page.
    pub(crate) fn detail_key(&mut self, event: flipper_ui::KeyEvent) -> Key {
        // The 5G Modem app's main page: a cursor over its four items, Ok to open
        // or throw the one it is on, and its own soft keys. Its pages are rows on
        // the detail screen and take the keys below like any other.
        if let Some(Live::Modem(m)) =
            self.detail_page.live.as_mut().filter(|l| l.modem_main().is_some())
        {
            let count = m.items().len();
            let buttons = m.buttons();
            match event.key {
                FlipperKey::Down if count > 0 => {
                    m.selected = (m.selected + 1) % count;
                    self.detail_page.dirty = true;
                }
                FlipperKey::Up if count > 0 => {
                    m.selected = (m.selected + count - 1) % count;
                    self.detail_page.dirty = true;
                }
                FlipperKey::Ok if count > 0 => {
                    self.press.row(FlipperKey::Ok, Instant::now() + self.flash)
                }
                FlipperKey::Escape | FlipperKey::Back => {
                    self.press.soft(FlipperKey::Escape, 0, Instant::now() + self.flash)
                }
                FlipperKey::View if !buttons[1].is_empty() => {
                    self.press.soft(FlipperKey::View, 1, Instant::now() + self.flash)
                }
                FlipperKey::Edit if !buttons[3].is_empty() => {
                    self.press.soft(FlipperKey::Edit, 3, Instant::now() + self.flash)
                }
                _ => {}
            }
            return Key::Taken;
        }

        // Five PTT taps on Reinstall add the build server's dev builds.
        if let Some(Live::Update(u)) =
            self.detail_page.live.as_mut().filter(|_| !self.detail_page.qr)
        {
            if event.key != FlipperKey::Ptt {
                u.reset_taps();
            } else if event.down
                && self.detail_page.applying == Applying::No
                && u.ptt(Instant::now())
            {
                eprintln!("action         reinstall unlocked for build server builds");
                self.detail_page.dirty = true;
            }
        }
        if let Some(open) = self.detail_page.live.as_ref() {
            // The code covers the page, so only the key that closes it does
            // anything while it is up.
            if self.detail_page.qr {
                if matches!(event.key, FlipperKey::Escape | FlipperKey::Back) {
                    self.press.soft(FlipperKey::Escape, 0, Instant::now() + self.flash);
                }
                return Key::Taken;
            }
            let total = open.rows(&self.detail_page.applying).len() as i32;
            let max = (total - flipper_ui::theme::count::DETAIL_VISIBLE_ROWS).max(0);
            if let Live::Profile(p) = open {
                if event.key != FlipperKey::Ptt {
                    p.reset_taps();
                } else if event.down && p.ptt(Instant::now()) {
                    eprintln!("action         profile update unlocked for --force");
                    self.detail_page.dirty = true;
                }
            }
            match event.key {
                FlipperKey::Down => {
                    self.detail_page.offset = (self.detail_page.offset + 1).min(max);
                    self.detail_page.dirty = true;
                }
                FlipperKey::Up => {
                    self.detail_page.offset = (self.detail_page.offset - 1).max(0);
                    self.detail_page.dirty = true;
                }
                // A page's action row, while it is on screen: the SIM switch.
                FlipperKey::Ok
                    if open.selected_row() >= 0
                        && self.detail_page.offset <= open.selected_row() =>
                {
                    self.press.row(FlipperKey::Ok, Instant::now() + self.flash);
                }
                FlipperKey::Run | FlipperKey::Ok
                    if !open.buttons(&self.detail_page.applying, self.detail_page.offset)[4]
                        .is_empty() =>
                {
                    self.press.soft(FlipperKey::Run, 4, Instant::now() + self.flash);
                }
                FlipperKey::Escape | FlipperKey::Back => {
                    self.press.soft(FlipperKey::Escape, 0, Instant::now() + self.flash);
                }
                // An adjustable row, acted on here rather than after a flash:
                // nothing is being opened, so the chevron blinks and the value
                // moves at once, as the Wi-Fi page's toggle does. A detail
                // screen has no cursor, so these reach the one row that takes
                // them wherever they are pressed.
                FlipperKey::View
                    if !open.buttons(&self.detail_page.applying, self.detail_page.offset)[1]
                        .is_empty() =>
                {
                    self.press.soft(FlipperKey::View, 1, Instant::now() + self.flash);
                }
                FlipperKey::Edit
                    if !open.buttons(&self.detail_page.applying, self.detail_page.offset)[3]
                        .is_empty() =>
                {
                    self.press.soft(FlipperKey::Edit, 3, Instant::now() + self.flash);
                }
                FlipperKey::Left | FlipperKey::Right => {
                    let forward = event.key == FlipperKey::Right;
                    if self.detail_page.live.as_mut().is_some_and(|l| l.step_version(forward)) {
                        self.nav.arrow = Some((
                            if forward { 2 } else { 1 },
                            Instant::now() + Duration::from_millis(timing::CHEVRON_FLASH_MS as u64),
                        ));
                        self.detail_page.dirty = true;
                    }
                }
                _ => {}
            }
            return Key::Taken;
        }
        Key::Passed
    }

    /// A press on the modem page, once it has flashed.
    pub(crate) fn modem_act(&mut self, key: flipper_ui::FlipperKey) {
        use flipper_ui::modem::{Page, What};
        let (what, config, open) = match self.detail_page.live.as_ref() {
            Some(Live::Modem(m)) => {
                let items = m.items();
                (items.get(m.selected).copied(), !items.is_empty(), true)
            }
            _ => (None, false, false),
        };
        let next = match (key, what) {
            (FlipperKey::Escape, _) => None,
            (FlipperKey::Ok | FlipperKey::View, Some(What::Sim)) => Some(Page::Sim),
            (FlipperKey::View, Some(What::Radio)) => Some(Page::Device),
            (FlipperKey::Ok, Some(What::Signal)) => Some(Page::Signal),
            (FlipperKey::Ok, Some(What::Network)) => Some(Page::Network),
            // Only with a modem on screen, as buttons() shows it.
            (FlipperKey::Edit, _) if config => Some(Page::Config),
            // The radio switch: the M.2 slot's rfkill line, where there is
            // one. The screen follows from sysfs on the redraw.
            (FlipperKey::Ok, Some(What::Radio)) => {
                if let Some(Live::Modem(m)) = self.detail_page.live.as_ref() {
                    if m.has_switch() {
                        let block = !flipper_ui::modem_manager::m2_blocked();
                        let switched = if self.effects.allow(format!("modem radio blocked {block}"))
                        {
                            flipper_ui::modem_manager::set_m2_blocked(block)
                        } else {
                            Ok(())
                        };
                        match switched {
                            Ok(()) => {
                                eprintln!(
                                    "modem          radio {}",
                                    if block { "off" } else { "on" }
                                );
                                // Back on, it searches for a network afresh.
                                if let Some(dev) = (!block).then(|| m.physdev()).flatten() {
                                    m.switched();
                                    if self.effects.allow("modem reset") {
                                        flipper_ui::modem_manager::reset_after(
                                            &dev,
                                            flipper_ui::modem_manager::RADIO_SETTLE,
                                        );
                                    }
                                }
                            }
                            Err(e) => eprintln!("modem          radio switch: {e}"),
                        }
                        self.detail_page.dirty = true;
                    }
                }
                Some(Page::Main)
            }
            _ => Some(Page::Main),
        };
        match next {
            None => {
                self.detail_page.live = None;
                self.menu_again();
            }
            Some(Page::Main) => {}
            Some(page) if open => {
                if let Some(Live::Modem(m)) = self.detail_page.live.as_mut() {
                    m.page = page;
                }
                self.detail_page.offset = 0;
                let trail = self.menu.crumb(&format!("5G Modem > {}", page.title()));
                self.screen.set_breadcrumb(trail.as_str().into());
                self.router.show(&self.screen, Screen::Detail);
                self.detail_page.dirty = true;
                eprintln!("modem          page {}", page.title());
            }
            Some(_) => {}
        }
    }

    /// A press on a detail or Ethernet page, once it has flashed.
    pub(crate) fn detail_act(&mut self, key: flipper_ui::FlipperKey) {
        match key {
            // Not while a profile update runs: it cannot be stopped, and
            // the screen is the only place its progress is shown.
            FlipperKey::Escape if matches!(&self.detail_page.live, Some(Live::Profile(p)) if p.busy()) =>
                {}
            // Back to the menu that opened this screen. Dropping the
            // watch stops its poller.
            FlipperKey::Escape if self.detail_page.qr => {
                self.detail_page.qr = false;
                self.detail_page.dirty = true;
            }
            // The switch, the 5G Modem app's SIM page's first line: asks
            // first, since the modem restarts and is gone for about a minute.
            FlipperKey::Ok
                if matches!(&self.detail_page.live, Some(Live::Modem(m))
                    if m.page == flipper_ui::modem::Page::Sim && !m.switching()) =>
            {
                if let Some(card) = match &self.detail_page.live {
                    Some(Live::Modem(m)) => m.card(),
                    _ => None,
                } {
                    self.modal.dialog = Some(Dialog {
                        lines: vec![
                            format!("Switch to {}?", card.other().name()),
                            "The modem restarts".into(),
                        ],
                        left: "Cancel",
                        right: "Switch",
                        act: DialogAct::SimSwitch,
                    });
                }
            }
            // A page of the 5G Modem app goes back to its main page.
            FlipperKey::Escape
                if matches!(&self.detail_page.live, Some(Live::Modem(m))
                    if m.page != flipper_ui::modem::Page::Main) =>
            {
                if let Some(Live::Modem(m)) = self.detail_page.live.as_mut() {
                    m.page = flipper_ui::modem::Page::Main;
                }
                let trail = self.menu.crumb(menu::Detail::Modem.title());
                self.screen.set_breadcrumb(trail.as_str().into());
                self.router.show(&self.screen, Screen::Modem);
                self.detail_page.dirty = true;
            }
            FlipperKey::Escape if self.detail_page.parked.is_some() => {
                if let Some((system, offset)) = self.detail_page.parked.take() {
                    self.detail_page.live = Some(system);
                    self.detail_page.offset = offset;
                }
                let trail = self.menu.crumb(menu::Detail::System.title());
                self.screen.set_breadcrumb(trail.as_str().into());
                self.detail_page.dirty = true;
            }
            FlipperKey::Escape => {
                self.detail_page.live = None;
                self.detail_page.eth_open = false;
                self.detail_page.eth_scroll = 0.0;
                self.menu_again();
            }
            FlipperKey::Edit
                if matches!(self.detail_page.live, Some(Live::System(_) | Live::Revisions(_))) =>
            {
                self.detail_page.qr = true;
                self.detail_page.dirty = true;
            }
            // Software Revisions, over System info, when there is a record
            // to show: the key is blank otherwise.
            FlipperKey::View
                if !self.detail_page.qr
                    && self.detail_page.live.as_ref().is_some_and(|l| {
                        l.buttons(&self.detail_page.applying, self.detail_page.offset)[1]
                            == "Revisions"
                    }) =>
            {
                // The record System info already read, rather than
                // asking for it again on this thread.
                let install = match &self.detail_page.live {
                    Some(Live::System(w)) => w.get().install,
                    _ => Default::default(),
                };
                if let Some(system) = self.detail_page.live.take() {
                    self.detail_page.parked = Some((system, self.detail_page.offset));
                }
                self.detail_page.live = Some(Live::Revisions(install));
                self.detail_page.offset = 0;
                let trail = self.menu.crumb(&format!(
                    "{} > {}",
                    menu::Detail::System.title(),
                    menu::Detail::Revisions.title()
                ));
                self.screen.set_breadcrumb(trail.as_str().into());
                self.detail_page.dirty = true;
            }
            FlipperKey::Run
                if matches!(self.detail_page.live, Some(Live::System(_) | Live::Revisions(_))) =>
            {
                if let Some((at, _)) = self
                    .detail_page
                    .live
                    .as_ref()
                    .and_then(|l| l.next_stop(self.detail_page.offset))
                {
                    self.detail_page.offset = at;
                    self.detail_page.dirty = true;
                }
            }
            // Update, or once one has finished, Reboot into it.
            FlipperKey::Run if matches!(self.detail_page.live, Some(Live::Profile(_))) => {
                if let Some(Live::Profile(p)) = self.detail_page.live.as_ref() {
                    if matches!(p.finished(), Some(flipper_ui::profile_update::Step::Done(_))) {
                        eprintln!("action         reboot after profile update");
                        if self.effects.allow("reboot") {
                            flipper_ui::system::reboot();
                        }
                    } else if p.forced() {
                        if let Some(n) = p.chosen_number() {
                            self.modal.dialog =
                                Some(Dialog {
                                    lines: std::iter::once(format!("Force update to build {n}?"))
                                        .chain(p.modified().then(|| {
                                            "Package and system changes are dropped".into()
                                        }))
                                        .collect(),
                                    left: "Back",
                                    right: "Update",
                                    act: DialogAct::ForceUpdate,
                                });
                        }
                    } else if self.effects.allow("profile update") && p.start_update() {
                        eprintln!("action         profile update starting");
                        self.detail_page.dirty = true;
                    }
                }
            }
            // Rollback deletes the newer build, so it asks first.
            FlipperKey::Edit
                if self.detail_page.live.as_ref().is_some_and(|l| {
                    l.buttons(&self.detail_page.applying, self.detail_page.offset)[3] == "Rollback"
                }) =>
            {
                if let Some(kept) = match &self.detail_page.live {
                    Some(Live::Profile(p)) => p.kept(),
                    _ => None,
                } {
                    self.modal.dialog = Some(Dialog {
                        lines: vec![
                            format!("Go back to build {kept}?"),
                            "The current profile version will be deleted".into(),
                        ],
                        left: "Back",
                        right: "Rollback",
                        act: DialogAct::Rollback,
                    });
                }
            }
            FlipperKey::Run => {
                if let Some(job) = self
                    .detail_page
                    .live
                    .as_ref()
                    .filter(|_| self.effects.allow("component update"))
                    .and_then(|l| l.start_update())
                {
                    self.detail_page.applying = Applying::Fetching(0, 0);
                    self.detail_page.apply_job = Some(job);
                    eprintln!("action         update starting");
                }
            }
            // The channel, on the soft key its label sits over.
            FlipperKey::View
                if self.detail_page.live.as_mut().is_some_and(|l| l.step_channel()) =>
            {
                self.detail_page.dirty = true;
            }
            _ => {}
        }
    }

    /// An open detail page: repainted when its poller has something new or a key
    /// moved its scroll, and an update's progress.
    pub(crate) fn detail_tick(&mut self) {
        if let Some(Live::Ethernet(w)) = self.detail_page.live.as_ref() {
            if w.take_dirty() || self.detail_page.dirty {
                self.detail_page.dirty = false;
                let ifaces = w.get();
                self.detail_page.eth_selected =
                    self.detail_page.eth_selected.clamp(0, (ifaces.len() as i32 - 1).max(0));
                self.screen.set_eth_links(eth_cards(&eth_links(&ifaces)));
                self.screen.set_eth_selected(self.detail_page.eth_selected);
                // The dump reads the page's own poll, so it stays live while open.
                let (rows, total) = match ifaces.get(self.detail_page.eth_selected as usize) {
                    Some(iface) if self.detail_page.eth_open => eth_detail(iface),
                    _ => (Vec::new(), 0.0),
                };
                self.detail_page.eth_content_h = total;
                self.screen.set_eth_detail_content_h(total);
                self.screen.set_eth_detail_offset(self.detail_page.eth_scroll);
                self.screen.set_eth_detail_rows(eth_rows(&rows));
            }
        } else if let Some(m) = self.detail_page.live.as_ref().and_then(Live::modem_main) {
            if m.take_dirty() || self.detail_page.dirty {
                self.detail_page.dirty = false;
                apply_modem(&self.screen, m);
            }
        } else if let Some(open) = self.detail_page.live.as_ref() {
            if open.take_dirty() || self.detail_page.dirty {
                self.detail_page.dirty = false;
                let rows = open.rows(&self.detail_page.applying);
                let max =
                    (rows.len() as i32 - flipper_ui::theme::count::DETAIL_VISIBLE_ROWS).max(0);
                self.detail_page.offset = self.detail_page.offset.clamp(0, max);
                self.screen.set_detail_qr(if self.detail_page.qr {
                    open.qr_lines(COMMIT).and_then(|l| qr_image(&l)).unwrap_or_default()
                } else {
                    slint::Image::default()
                });
                self.screen.set_detail_rows(detail_rows(&rows));
                self.screen.set_detail_selected(open.selected_row());
                self.screen.set_detail_asides(strings(&open.asides()));
                self.screen.set_detail_offset(self.detail_page.offset);
                self.screen.set_detail_buttons(menu::labels(&if self.detail_page.qr {
                    ["", "", "", "", ""]
                } else {
                    open.buttons(&self.detail_page.applying, self.detail_page.offset)
                }));
                let (at_start, at_end) = open.chevron_ends();
                self.screen.set_detail_at_start(at_start);
                self.screen.set_detail_at_end(at_end);
            }
            if let Some(job) = self.detail_page.apply_job.as_ref() {
                // Every report the fetch thread has made since the last frame, so a
                // download that outruns the panel shows its newest number rather
                // than working through a queue one frame at a time.
                loop {
                    match job.poll() {
                        Poll::Ready(flipper_ui::update::Progress::Fetching(so_far, total)) => {
                            self.detail_page.applying = Applying::Fetching(so_far, total);
                            self.detail_page.dirty = true;
                        }
                        // On disk. What follows is the kexec, which does not return.
                        Poll::Ready(flipper_ui::update::Progress::Ready(path)) => {
                            eprintln!("action         update fetched to {}", path.display());
                            self.detail_page.applying = Applying::Booting;
                            self.detail_page.dirty = true;
                        }
                        Poll::Ready(flipper_ui::update::Progress::Failed(e)) => {
                            eprintln!("action         update failed: {e}");
                            self.detail_page.applying = Applying::Failed(e);
                            self.detail_page.apply_job = None;
                            self.detail_page.dirty = true;
                            break;
                        }
                        Poll::Pending => break,
                        // The thread is gone. On a real update this is the kexec
                        // having happened, and nothing after it runs.
                        Poll::Lost => {
                            self.detail_page.apply_job = None;
                            break;
                        }
                    }
                }
            }
        }
    }
}
