//! The detail screens on the panel: their rows bound to the window, the 5G Modem
//! page and the QR code drawn, and the outcomes only the shell can carry out.
//! What the screens hold, show and do with a key is `flipper_vmodel::detail`.

#[cfg(feature = "device")]
use crate::menu;
#[cfg(feature = "device")]
use crate::panel::Key;
#[cfg(feature = "device")]
use flipper_ui::ui::Screen;
pub use flipper_vmodel::detail::*;
#[cfg(feature = "device")]
use flipper_vmodel::menu::Detail;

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
    use flipper_ui::ui::{ModemItem, ModemRun};
    use flipper_vmodel::modem::Tone;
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
        let signal = v.items.iter().position(|i| i.what == flipper_vmodel::modem::What::Signal);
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

#[cfg(feature = "device")]
impl crate::panel::Shell {
    /// Open one of the detail screens from the menu row under the cursor.
    pub(crate) fn open_detail(&mut self, which: Detail) {
        // A `5G Modem` entry opens its own modem.
        self.detail_page.open(if which == Detail::Modem {
            Live::modem(self.menu.modem_key(&menu::machine()))
        } else {
            Live::open(which)
        });
        self.menu.leave();
        self.show_detail();
        eprintln!("detail         {}", which.title());
    }

    /// The open detail screen on its own face, under its trail: "> Settings >
    /// Battery Info", the prototype's stack-derived breadcrumb.
    pub(crate) fn show_detail(&mut self) {
        let Some(face) = self.detail_page.face() else { return };
        let trail = self.menu.crumb(&self.detail_page.leaf());
        self.screen.set_breadcrumb(trail.as_str().into());
        self.router.show(
            &self.screen,
            match face {
                Face::Ethernet => Screen::Ethernet,
                Face::Modem => Screen::Modem,
                Face::Rows => Screen::Detail,
            },
        );
    }

    /// The Ethernet page's keys.
    pub(crate) fn ethernet_key(&mut self, event: flipper_ui::KeyEvent) -> Key {
        match self.detail_page.ethernet_key(event) {
            Some(out) => {
                self.run_all(out);
                Key::Taken
            }
            None => Key::Passed,
        }
    }

    /// A detail screen's keys.
    pub(crate) fn detail_key(&mut self, event: flipper_ui::KeyEvent) -> Key {
        match self.detail_page.key(event) {
            Some(out) => {
                self.run_all(out);
                Key::Taken
            }
            None => Key::Passed,
        }
    }

    /// A press on the modem page, once it has flashed.
    pub(crate) fn modem_act(&mut self, key: flipper_ui::FlipperKey) {
        let out = self.detail_page.modem_act(key);
        self.run_all(out);
    }

    /// A press on a detail or Ethernet page, once it has flashed.
    pub(crate) fn detail_act(&mut self, key: flipper_ui::FlipperKey) {
        let out = self.detail_page.act(key);
        self.run_all(out);
    }

    /// The M.2 slot's radio, off or back on. Back on, the modem searches for a
    /// network afresh.
    pub(crate) fn modem_radio(&mut self, block: bool) {
        let Some(Live::Modem(m)) = self.detail_page.live.as_ref() else { return };
        let switched = if self.effects.allow(format!("modem radio blocked {block}")) {
            flipper_sys::modem_manager::set_m2_blocked(block)
        } else {
            Ok(())
        };
        match switched {
            Ok(()) => {
                eprintln!("modem          radio {}", if block { "off" } else { "on" });
                if let Some(dev) = (!block).then(|| m.physdev()).flatten() {
                    m.switched();
                    if self.effects.allow("modem reset") {
                        flipper_sys::modem_manager::reset_after(
                            &dev,
                            flipper_sys::modem_manager::RADIO_SETTLE,
                        );
                    }
                }
            }
            Err(e) => eprintln!("modem          radio switch: {e}"),
        }
        self.detail_page.dirty = true;
    }

    /// An open detail page: repainted when its poller has something new or a key
    /// moved its scroll, and an update's progress.
    pub(crate) fn detail_tick(&mut self) {
        match self.detail_page.frame(COMMIT) {
            Some(DetailView::Ethernet { links, selected, rows, total, scroll }) => {
                self.screen.set_eth_links(eth_cards(&links));
                self.screen.set_eth_selected(selected);
                self.screen.set_eth_detail_content_h(total);
                self.screen.set_eth_detail_offset(scroll);
                self.screen.set_eth_detail_rows(eth_rows(&rows));
            }
            Some(DetailView::Modem(m)) => apply_modem(&self.screen, m),
            Some(DetailView::Rows {
                rows,
                qr,
                selected,
                asides,
                offset,
                buttons,
                at_start,
                at_end,
            }) => {
                self.screen
                    .set_detail_qr(qr.flatten().and_then(|l| qr_image(&l)).unwrap_or_default());
                self.screen.set_detail_rows(detail_rows(&rows));
                self.screen.set_detail_selected(selected);
                self.screen.set_detail_asides(strings(&asides));
                self.screen.set_detail_offset(offset);
                self.screen.set_detail_buttons(menu::labels(&buttons));
                self.screen.set_detail_at_start(at_start);
                self.screen.set_detail_at_end(at_end);
            }
            None => {}
        }
        self.detail_page.tick();
    }
}
