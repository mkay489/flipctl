//! No two pieces of text on a screen run into each other.
//!
//! Each screen is filled with the longest text it is likely to be given and every
//! visible `Text` is read back from the element tree, its box where Slint laid it
//! out. An empty string lays out zero wide and is passed over. Two boxes that cross
//! are two strings drawn over each other: a long label
//! running into its value is the case that got through, on Update Flipper OS.

#![cfg(feature = "screens")]

use flipper_sys::profile_update::parse_list;
use flipper_sys::sysinfo;
use flipper_ui::slint_render::FlipperSlintPlatform;
use flipper_ui::ui::{DetailRow, ListItem, Root, Screen};
use flipper_vmodel::detail;
use flipper_vmodel::menu::Detail;
use i_slint_backend_testing::ElementQuery;
use slint::ComponentHandle;

/// A visible string's box, x, y, right and bottom, and its element's name when
/// it has one. The search API does not hand out the string itself.
struct Placed {
    name: String,
    at: (f32, f32, f32, f32),
}

fn texts(screen: &Root) -> Vec<Placed> {
    ElementQuery::from_root(screen)
        .match_type_name("Text")
        .find_all()
        .into_iter()
        .filter_map(|e| {
            let (p, s) = (e.absolute_position(), e.size());
            let name =
                e.id().filter(|id| !id.is_empty()).map_or("Text".into(), |id| id.to_string());
            (s.width > 0.0 && s.height > 0.0)
                .then_some(Placed { name, at: (p.x, p.y, p.x + s.width, p.y + s.height) })
        })
        .collect()
}

/// The pairs whose boxes cross. Slint measures a string a pixel wider than its
/// ink, so boxes that share only that column are let be. A box is the face's
/// whole line, taller than the 12px rows are apart, so rows above and below one
/// another always share a few pixels: only boxes that share half their height,
/// strings on one line, count.
fn crossings(screen: &Root) -> Vec<String> {
    let placed = texts(screen);
    let mut out = Vec::new();
    for (i, a) in placed.iter().enumerate() {
        for b in &placed[i + 1..] {
            let across = a.at.2.min(b.at.2) - a.at.0.max(b.at.0);
            let down = a.at.3.min(b.at.3) - a.at.1.max(b.at.1);
            let shorter = (a.at.3 - a.at.1).min(b.at.3 - b.at.1);
            if across > 1.0 && down >= shorter / 2.0 {
                out.push(format!("{} at {:?} crosses {} at {:?}", a.name, a.at, b.name, b.at));
            }
        }
    }
    out
}

fn show(screen: &Root, what: &str, failures: &mut Vec<String>) {
    screen.show().expect("show");
    slint::platform::update_timers_and_animations();
    failures.extend(crossings(screen).into_iter().map(|c| format!("{what}: {c}")));
}

/// A view model's rows, scrolled through, since a row below the fold is not laid out.
fn show_detail(screen: &Root, what: &str, rows: &[detail::DetailRow], failures: &mut Vec<String>) {
    let rows: Vec<DetailRow> = rows
        .iter()
        .map(|r| DetailRow {
            kind: r.kind,
            label: r.label.as_str().into(),
            value: r.value.as_str().into(),
            percent: r.percent,
            dim: r.dim,
        })
        .collect();
    screen.set_screen(Screen::Detail);
    screen.set_breadcrumb(format!("> {what}").into());
    let total = rows.len() as i32;
    screen.set_detail_rows(slint::ModelRc::new(slint::VecModel::from(rows)));
    for offset in 0..total.max(1) {
        screen.set_detail_offset(offset);
        show(screen, &format!("{what}, from row {offset}"), failures);
    }
}

fn detail(kind: i32, label: &str, value: &str) -> DetailRow {
    DetailRow { kind, label: label.into(), value: value.into(), percent: 50, dim: false }
}

fn menu_item(label: &str, status: &str) -> ListItem {
    ListItem {
        label: label.into(),
        status: status.into(),
        value: status.into(),
        icon: 1,
        frames: 1,
        ..Default::default()
    }
}

/// The finder itself: two strings set on top of each other are found.
fn the_finder_sees_a_crossing(screen: &Root) {
    screen.set_screen(Screen::Detail);
    screen.set_breadcrumb("> Check".into());
    let rows = vec![detail(0, "A label long enough to reach", "the value column")];
    screen.set_detail_rows(slint::ModelRc::new(slint::VecModel::from(rows)));
    let mut failures = Vec::new();
    show(screen, "finder", &mut failures);
    assert!(!failures.is_empty(), "a label over its value was not found");
}

/// One test, since Slint's platform is global and installed once per process.
#[test]
fn no_text_runs_into_other_text() {
    FlipperSlintPlatform::install();
    let screen = Root::new().expect("create Root");
    the_finder_sees_a_crossing(&screen);

    let mut failures = Vec::new();

    screen.set_screen(Screen::Menu);
    screen.set_breadcrumb("> Network".into());
    let items = vec![
        menu_item("Airplane Mode", "OFF"),
        menu_item("Wi-Fi", "Not connected"),
        menu_item("Ethernet", "Connected"),
        menu_item("5G Modem", "No modem"),
    ];
    screen.set_total(items.len() as i32);
    screen.set_items(slint::ModelRc::new(slint::VecModel::from(items)));
    show(&screen, "Network", &mut failures);

    // The detail screens as their view models build them, given long readings.
    let sys = sysinfo::System {
        model: "Flipper One F0B1C2 with a long model string".into(),
        hostname: "flipperone-45d248-with-a-long-name".into(),
        soc: "Rockchip RK3576".into(),
        cpu: "4x Cortex-A72 @ 2.2 GHz + 4x Cortex-A53 @ 1.8 GHz".into(),
        serial: "45d24845d24845d2".into(),
        mem_used: 3_456_789_012,
        mem_total: 8_589_934_592,
        os: "Flipper OS 1.0 (Debian GNU/Linux 13 trixie)".into(),
        profile: "@Desktop-Computer__Work-and-Play__".into(),
        build: "1634".into(),
        installed: "2026-12-22 10:11".into(),
        kernel: "Linux 6.19.0-rc5-flipper-mainline-00042-gdeadbeef".into(),
        radios: vec![("Wi-Fi".into(), "MediaTek mt7921u on USB 2 port 4".into())],
        macs: vec![("Ethernet end0".into(), "e2:ae:90:31:ac:d9".into())],
        uptime: "12 days, 3 hours, 45 minutes".into(),
        ..Default::default()
    };
    let routes = vec![
        sysinfo::Route {
            family: "IPv4",
            gateway: "192.168.100.254".into(),
            dev: "wlxb06b11673c1a".into(),
            metric: Some(20600),
        },
        sysinfo::Route {
            family: "IPv6",
            gateway: "fe80::1234:5678:9abc:def0".into(),
            dev: "enx001122334455".into(),
            metric: Some(1024),
        },
    ];
    let battery = sysinfo::Battery {
        available: true,
        status: "Not charging".into(),
        capacity: Some(100),
        voltage: Some(16.789),
        current: Some(-12.345),
        power: Some(-123.456),
        charge_now: Some(10.123),
        charge_full: Some(10.456),
        time_to_empty: Some(359_999),
        time_to_full: Some(359_999),
        temp: Some(-123),
    };
    let disk = |device: &str| sysinfo::Disk {
        device: device.into(),
        mounted: true,
        used_gb: 1234.5,
        total_gb: 2048.0,
    };
    let disks = detail::Disks {
        internal: disk("/dev/sda1"),
        internal_kind: "eMMC",
        sd: disk("/dev/mmcblk1p1"),
    };
    for (what, open, reading) in [
        ("System", Detail::System, detail::Reading::System(Box::new(sys))),
        ("Routing Info", Detail::Routing, detail::Reading::Routing(routes)),
        ("Battery Info", Detail::Battery, detail::Reading::Battery(battery)),
        ("Disk Info", Detail::Disk, detail::Reading::Disk(disks)),
    ] {
        let mut page = detail::Page::default();
        page.open(detail::Live::open(open));
        page.feed(reading);
        let rows = page.live.as_ref().expect("opened").rows(&detail::Applying::No);
        show_detail(&screen, what, &rows, &mut failures);
    }

    // Update Flipper OS as its view model builds it, with a profile whose name and
    // state are too long for one row together.
    let mut page = detail::Page::default();
    page.open(detail::Live::open(Detail::Profile));
    let listing = parse_list(
        "profile @Desktop-Computer desktop 1634 system\nprofile @Basic basic 1634 pristine\n",
    );
    page.feed(detail::Reading::ProfileList(listing));
    page.feed(detail::Reading::ProfileChannels(Vec::new()));
    let rows = page.live.as_ref().expect("opened").rows(&detail::Applying::No);
    show_detail(&screen, "Update Flipper OS", &rows, &mut failures);

    assert!(failures.is_empty(), "text drawn over text:\n{}", failures.join("\n"));
}
