//! บัตรประชาชน: shows what is on a Thai national ID card, for copying.
//!
//! Built for a phone held in one hand with a USB reader hanging off it, and
//! for a desktop beside a form. The card is drawn at the top to check
//! against the plastic; below it every fact copies three ways: tap the
//! value for all of it, drag across it for any stretch, tap a chip for the
//! one part a form field wants.

mod worker;

use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use budprachachon::{Cid, IdCard, Name, ThaiDate, format_laser_id};
use gpui::{
    Animation, AnimationExt, App, Bounds, ClipboardItem, Context, FontWeight, HighlightStyle, Hsla,
    Image, ImageFormat, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit,
    Pixels, Point, Rgba, SharedString, StyledText, Task, TextLayout, TitlebarOptions, Window,
    WindowAppearance, WindowBounds, WindowOptions, div, img, linear_color_stop, linear_gradient,
    prelude::*, pulsating_between, px, rgb, rgba, size,
};
use worker::Msg;

const APP_ID: &str = "org.ninyawee.budprachachon";

fn main() {
    let demo = std::env::args().any(|arg| arg == "--demo");
    gpui_platform::application().run(move |cx: &mut App| {
        // A phone-sized window on a desktop; a phone's compositor fills the screen.
        let bounds = Bounds::centered(None, size(px(412.), px(892.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("บัตรประชาชน".into()),
                ..Default::default()
            }),
            app_id: Some(APP_ID.into()),
            window_min_size: Some(size(px(320.), px(480.))),
            ..Default::default()
        };
        cx.open_window(options, move |_, cx| cx.new(|cx| CardView::new(demo, cx)))
            .detach_and_log_err(cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
    });
}

enum Service {
    Down,
    Readers(usize),
}

enum Shown {
    Nothing,
    Reading,
    Failed(SharedString),
    /// One of `CardView::cards`.
    Card(usize),
}

struct Loaded {
    card: IdCard,
    photo: Photo,
    laser: Laser,
    /// False once the card has been taken out; what it said stays up.
    in_reader: bool,
}

enum Photo {
    Reading(usize, usize),
    Ready(Arc<Image>),
    Failed,
}

enum Laser {
    Reading,
    Ready(String),
    Failed,
}

/// A stretch of one value picked out by dragging.
struct Selection {
    field: &'static str,
    anchor: usize,
    head: usize,
    dragging: bool,
}

impl Selection {
    fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }
}

/// What the bar at the bottom reports about the last action.
enum Echo {
    Copied(SharedString),
    Saved(SharedString),
    Problem(SharedString),
}

struct CardView {
    service: Service,
    /// Every card read since the window opened, oldest first. Kept in
    /// memory only: closing the window forgets them all.
    cards: Vec<Loaded>,
    /// The one of `cards` still in the reader.
    live: Option<usize>,
    shown: Shown,
    /// Whether the digits of the ID number are unfolded into what they say.
    meaning_open: bool,
    selection: Option<Selection>,
    echo: Option<Echo>,
    /// Runs while the echo is fresh, to draw it brighter.
    echo_fresh: Option<Task<()>>,
    _reader: Task<()>,
}

impl CardView {
    fn new(demo: bool, cx: &mut Context<Self>) -> Self {
        let (tx, rx) = async_channel::unbounded();
        worker::spawn(tx, demo);
        let reader = cx.spawn(async move |this, cx| {
            while let Ok(msg) = rx.recv().await {
                let alive = this.update(cx, |this, cx| {
                    this.apply(msg);
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        Self::idle(reader)
    }

    /// The view with nothing read yet.
    fn idle(reader: Task<()>) -> Self {
        Self {
            service: Service::Readers(0),
            cards: Vec::new(),
            live: None,
            shown: Shown::Nothing,
            meaning_open: false,
            selection: None,
            echo: None,
            echo_fresh: None,
            _reader: reader,
        }
    }

    fn apply(&mut self, msg: Msg) {
        match msg {
            Msg::ServiceDown => self.service = Service::Down,
            Msg::Readers(count) => self.service = Service::Readers(count),
            Msg::Reading => {
                self.put_down();
                self.shown = Shown::Reading;
            }
            Msg::Card(card) => {
                // The same person read again replaces their earlier entry.
                self.cards.retain(|kept| kept.card.cid != card.cid);
                self.cards.push(Loaded {
                    card: *card,
                    photo: Photo::Reading(0, 20),
                    laser: Laser::Reading,
                    in_reader: true,
                });
                let at = self.cards.len() - 1;
                self.live = Some(at);
                self.shown = Shown::Card(at);
            }
            Msg::Failed(why) => self.shown = Shown::Failed(why.into()),
            // A card that was read stays after it is handed back. An
            // unfinished or failed read gives way to the last card read.
            Msg::Removed => {
                if let Some(loaded) = self.live.take().map(|at| &mut self.cards[at]) {
                    loaded.in_reader = false;
                    if matches!(loaded.photo, Photo::Reading(..)) {
                        loaded.photo = Photo::Failed;
                    }
                    if matches!(loaded.laser, Laser::Reading) {
                        loaded.laser = Laser::Failed;
                    }
                }
                if !matches!(self.shown, Shown::Card(_)) {
                    self.show_latest();
                }
            }
            Msg::LaserId(id) => {
                if let Some(at) = self.live {
                    self.cards[at].laser = id.map_or(Laser::Failed, Laser::Ready);
                }
            }
            Msg::PhotoProgress(done, total) => self.set_photo(Photo::Reading(done, total)),
            Msg::Photo(jpeg) => self.set_photo(Photo::Ready(Arc::new(Image::from_bytes(
                ImageFormat::Jpeg,
                jpeg,
            )))),
            Msg::PhotoFailed => self.set_photo(Photo::Failed),
        }
    }

    fn set_photo(&mut self, photo: Photo) {
        if let Some(at) = self.live {
            self.cards[at].photo = photo;
        }
    }

    /// The card on screen, if one is.
    fn loaded(&self) -> Option<&Loaded> {
        match self.shown {
            Shown::Card(at) => self.cards.get(at),
            _ => None,
        }
    }

    /// Drops what belonged to the card that was on screen.
    fn put_down(&mut self) {
        self.meaning_open = false;
        self.selection = None;
        self.echo = None;
        self.echo_fresh = None;
    }

    fn show(&mut self, at: usize) {
        if !matches!(self.shown, Shown::Card(now) if now == at) {
            self.put_down();
            self.shown = Shown::Card(at);
        }
    }

    fn show_latest(&mut self) {
        self.put_down();
        self.shown = match self.cards.len() {
            0 => Shown::Nothing,
            count => Shown::Card(count - 1),
        };
    }

    /// Forgets the card on screen. Only offered once it is out of the reader.
    fn forget(&mut self) {
        if let Shown::Card(at) = self.shown {
            self.cards.remove(at);
            self.live = match self.live {
                Some(live) if live > at => Some(live - 1),
                live => live,
            };
            self.show_latest();
        }
    }

    fn copy(&mut self, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        self.report(Echo::Copied(text.into()), cx);
    }

    fn report(&mut self, echo: Echo, cx: &mut Context<Self>) {
        self.echo = Some(echo);
        self.echo_fresh = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1200))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.echo_fresh = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn copy_everything(&mut self, cx: &mut Context<Self>) {
        let Some(loaded) = self.loaded() else {
            return;
        };
        let card = &loaded.card;
        let mut lines = vec![
            format!("เลขประจำตัวประชาชน: {}", card.cid),
            format!("ชื่อ: {}", card.name_th),
            format!("Name: {}", card.name_en),
            format!("เกิดวันที่: {} ({})", card.birth_date, card.birth_date.iso()),
            format!("เพศ: {}", card.gender.thai()),
            format!("ที่อยู่: {}", card.address),
            format!("วันออกบัตร: {}", card.issue_date),
            format!("วันบัตรหมดอายุ: {}", card.expiry_date),
            format!("สถานที่ออกบัตร: {}", card.issuer),
        ];
        if let Laser::Ready(id) = &loaded.laser {
            lines.push(format!("เลขหลังบัตร: {}", format_laser_id(id)));
        }
        self.copy(lines.join("\n"), cx);
    }

    fn save_photo(&mut self, cx: &mut Context<Self>) {
        let Some(loaded) = self.loaded() else {
            return;
        };
        let Photo::Ready(image) = &loaded.photo else {
            return;
        };
        let dir = pictures_dir();
        let path = dir.join(format!("บัตรประชาชน-{}.jpg", loaded.card.cid));
        let saved =
            std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, image.bytes()));
        let echo = match saved {
            Ok(()) => Echo::Saved(tilde(&path).into()),
            Err(error) => Echo::Problem(format!("บันทึกรูปไม่ได้: {error}").into()),
        };
        self.report(echo, cx);
    }
}

/// The user's pictures folder: `$XDG_PICTURES_DIR`, or `~/Pictures`.
fn pictures_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_PICTURES_DIR").filter(|dir| !dir.is_empty()) {
        return dir.into();
    }
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Pictures")
}

fn tilde(path: &std::path::Path) -> String {
    let shown = path.display().to_string();
    match std::env::var("HOME") {
        Ok(home) if shown.starts_with(&home) => format!("~{}", &shown[home.len()..]),
        _ => shown,
    }
}

fn today() -> ThaiDate {
    // The core keeps no clock; this shell supplies today's date.
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    ThaiDate::from_unix_seconds(now as i64)
}

struct Theme {
    bg: Rgba,
    row: Rgba,
    chip: Rgba,
    pressed: Rgba,
    text: Rgba,
    muted: Rgba,
    good: Rgba,
    bad: Rgba,
    select: Rgba,
}

impl Theme {
    fn of(window: &Window) -> Self {
        match window.appearance() {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self {
                bg: rgb(0x121417),
                row: rgb(0x1c1f24),
                chip: rgb(0x2a2f37),
                pressed: rgb(0x3a414c),
                text: rgb(0xf2f3f5),
                muted: rgb(0x9aa1ad),
                good: rgb(0x6fd08c),
                bad: rgb(0xff7b72),
                select: rgba(0x4c8dffaa),
            },
            _ => Self {
                bg: rgb(0xf4f5f7),
                row: rgb(0xffffff),
                chip: rgb(0xe9ecf1),
                pressed: rgb(0xd3d8e0),
                text: rgb(0x16181d),
                muted: rgb(0x5f6875),
                good: rgb(0x1a7f37),
                bad: rgb(0xc62828),
                select: rgba(0x4c8dff66),
            },
        }
    }
}

impl Render for CardView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(window);
        let page = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.bg)
            .text_color(theme.text)
            .font_family("Noto Sans Thai");
        match &self.shown {
            Shown::Card(at) => {
                let loaded = &self.cards[*at];
                let width = window.viewport_size().width;
                page.child(self.status(loaded, &theme, cx))
                    .when(self.cards.len() > 1, |el| {
                        el.child(self.history(*at, &theme, cx))
                    })
                    .child(
                        div()
                            .id("page")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(self.facts(loaded, width, &theme, cx)),
                    )
                    .child(self.bar(loaded, &theme, cx))
            }
            Shown::Reading => page.child(
                notice("กำลังอ่านบัตร", "อย่าเพิ่งถอดบัตร", theme.text, &theme).with_animation(
                    "reading",
                    Animation::new(Duration::from_millis(1200))
                        .repeat()
                        .with_easing(pulsating_between(0.45, 1.0)),
                    |el, delta| el.opacity(delta),
                ),
            ),
            Shown::Failed(why) => page.child(notice(
                "อ่านบัตรไม่ได้",
                &format!("{why}\nถอดบัตรแล้วเสียบใหม่"),
                theme.bad,
                &theme,
            )),
            Shown::Nothing => page.child(match self.service {
                Service::Down => notice(
                    "เครื่องอ่านบัตรยังไม่พร้อม",
                    "บริการ pcscd ไม่ทำงาน เปิดด้วย\nsudo systemctl enable --now pcscd.socket",
                    theme.bad,
                    &theme,
                ),
                Service::Readers(0) => {
                    notice("เสียบเครื่องอ่านบัตร", "ยังไม่พบเครื่องอ่านบัตร", theme.text, &theme)
                }
                Service::Readers(_) => {
                    notice("เสียบบัตรประชาชน", "เครื่องอ่านบัตรพร้อมแล้ว", theme.text, &theme)
                }
            }),
        }
    }
}

/// One statement filling the screen: what to do next, or what went wrong.
fn notice(title: &str, detail: &str, color: Rgba, theme: &Theme) -> gpui::Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .p_6()
        .child(
            div()
                .text_size(px(28.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color)
                .child(title.to_owned()),
        )
        .children(detail.lines().map(|line| {
            div()
                .text_size(px(16.))
                .text_color(theme.muted)
                .child(line.to_owned())
        }))
}

/// One part of a value, offered for copying on its own.
struct Chip {
    caption: &'static str,
    text: String,
}

fn chip(caption: &'static str, text: impl Into<String>) -> Chip {
    Chip {
        caption,
        text: text.into(),
    }
}

fn name_chips(name: &Name, captions: [&'static str; 4]) -> Vec<Chip> {
    [&name.prefix, &name.first, &name.middle, &name.last]
        .into_iter()
        .zip(captions)
        .filter(|(part, _)| !part.is_empty())
        .map(|(part, caption)| chip(caption, part.clone()))
        .collect()
}

/// The forms a date is asked for in.
fn date_chips(date: ThaiDate) -> Vec<Chip> {
    if date.is_lifetime() {
        Vec::new()
    } else if date.is_complete() {
        vec![
            chip("พ.ศ.", date.dmy_be()),
            chip("ค.ศ.", date.dmy_ce()),
            chip("ISO", date.iso()),
        ]
    } else {
        vec![
            chip("พ.ศ.", date.year_be.to_string()),
            chip("ค.ศ.", date.year_ce().to_string()),
        ]
    }
}

impl CardView {
    /// Where the read stands, in one line that is always in view.
    fn status(
        &self,
        loaded: &Loaded,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (color, text) = if !loaded.in_reader {
            (theme.muted, "ถอดบัตรแล้ว · ข้อมูลยังอยู่จนกว่าจะปิดแอป".to_owned())
        } else if let Photo::Reading(done, total) = loaded.photo {
            (
                theme.text,
                format!("กำลังอ่านรูป {done}/{total} · อย่าเพิ่งถอดบัตร"),
            )
        } else {
            (theme.good, "อ่านครบแล้ว · ถอดบัตรได้".to_owned())
        };
        let pressed = theme.pressed;
        div()
            .h(px(44.))
            .flex_shrink_0()
            .px_4()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().size(px(8.)).rounded_full().bg(color))
                    .child(div().text_size(px(13.)).text_color(color).child(text)),
            )
            .when(!loaded.in_reader, |el| {
                el.child(
                    div()
                        .id("clear")
                        .debug_selector(|| "clear".to_owned())
                        .h(px(32.))
                        .px_3()
                        .rounded_lg()
                        .bg(theme.chip)
                        .active(move |style| style.bg(pressed))
                        .flex()
                        .items_center()
                        .text_size(px(13.))
                        .child("ลบใบนี้")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.forget();
                            cx.notify();
                        })),
                )
            })
    }

    /// Everyone read since the window opened, newest first; tap to go back
    /// to one.
    fn history(
        &self,
        shown: usize,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let pressed = theme.pressed;
        div()
            .id("history")
            .flex_shrink_0()
            .px_4()
            .pb_2()
            .flex()
            .gap_2()
            .overflow_x_scroll()
            .children(self.cards.iter().enumerate().rev().map(|(at, loaded)| {
                let name = &loaded.card.name_th;
                let cid = loaded.card.cid.as_str().to_owned();
                let current = at == shown;
                div()
                    .id(("history", at))
                    .debug_selector(move || format!("history:{cid}"))
                    .h(px(44.))
                    .flex_shrink_0()
                    .pl_1()
                    .pr_3()
                    .rounded_xl()
                    .bg(if current { theme.chip } else { theme.row })
                    .when(!current, |el| {
                        el.cursor_pointer()
                            .text_color(theme.muted)
                            .active(move |style| style.bg(pressed))
                    })
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(14.))
                    .child(div().rounded_md().overflow_hidden().child(photo_frame(
                        &loaded.photo,
                        px(28.),
                        px(36.),
                        px(0.),
                    )))
                    .child(format!("{} {}", name.first, name.last))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.show(at);
                        cx.notify();
                    }))
            }))
    }

    fn facts(
        &self,
        loaded: &Loaded,
        width: Pixels,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let card = &loaded.card;
        let today = today();
        let age = card.age(today).to_string();

        let mut born = date_chips(card.birth_date);
        born.push(chip("อายุ", age));

        let address = card
            .address
            .fields()
            .into_iter()
            .map(|field| chip(field.label, field.bare))
            .collect();

        let (laser, laser_chips, laser_color) = match &loaded.laser {
            Laser::Ready(id) => (
                format_laser_id(id),
                vec![chip("ไม่มีขีด", id.clone())],
                theme.text,
            ),
            Laser::Reading => ("กำลังอ่าน".to_owned(), Vec::new(), theme.muted),
            Laser::Failed => ("อ่านไม่ได้".to_owned(), Vec::new(), theme.muted),
        };

        let (expiry_note, expiry_color) = if card.expiry_date.is_lifetime() {
            (None, theme.text)
        } else if card.is_expired(today) {
            (Some(("หมดอายุแล้ว", theme.bad)), theme.bad)
        } else {
            (Some(("ยังไม่หมดอายุ", theme.good)), theme.text)
        };

        div()
            .flex()
            .flex_col()
            .gap_2()
            .px_4()
            .pb_4()
            .child(id_card(loaded, width, today))
            .child(self.fact(
                "เลขประจำตัวประชาชน",
                card.cid.formatted(),
                px(26.),
                theme.text,
                None,
                vec![chip("ตัวเลขล้วน", card.cid.to_string())],
                theme,
                cx,
            ))
            .child(self.meaning_toggle(theme, cx))
            .when(self.meaning_open, |el| {
                el.child(self.meaning(&card.cid, theme, cx))
            })
            .child(self.fact(
                "ชื่อตัวและชื่อสกุล",
                card.name_th.to_string(),
                px(20.),
                theme.text,
                None,
                name_chips(&card.name_th, ["คำนำหน้า", "ชื่อ", "ชื่อกลาง", "นามสกุล"]),
                theme,
                cx,
            ))
            .child(self.fact(
                "Name",
                card.name_en.to_string(),
                px(20.),
                theme.text,
                None,
                name_chips(&card.name_en, ["Title", "First", "Middle", "Last"]),
                theme,
                cx,
            ))
            .child(self.fact(
                "เกิดวันที่",
                card.birth_date.to_string(),
                px(18.),
                theme.text,
                None,
                born,
                theme,
                cx,
            ))
            .child(self.fact(
                "ที่อยู่",
                card.address.to_string(),
                px(18.),
                theme.text,
                None,
                address,
                theme,
                cx,
            ))
            .child(self.fact(
                "เลขหลังบัตร (Laser ID)",
                laser,
                px(18.),
                laser_color,
                None,
                laser_chips,
                theme,
                cx,
            ))
            .child(self.fact(
                "วันออกบัตร",
                card.issue_date.to_string(),
                px(18.),
                theme.text,
                None,
                date_chips(card.issue_date),
                theme,
                cx,
            ))
            .child(self.fact(
                "วันบัตรหมดอายุ",
                card.expiry_date.to_string(),
                px(18.),
                expiry_color,
                expiry_note,
                date_chips(card.expiry_date),
                theme,
                cx,
            ))
            .child(self.fact(
                "สถานที่ออกบัตร",
                // gpui wraps Thai only at spaces, and the issuer is written without any.
                card.issuer.replace('/', " / "),
                px(18.),
                theme.text,
                None,
                Vec::new(),
                theme,
                cx,
            ))
            .child(self.fact(
                "เพศ",
                card.gender.thai().to_owned(),
                px(18.),
                theme.text,
                None,
                vec![chip("EN", card.gender.english())],
                theme,
                cx,
            ))
    }

    /// Folds and unfolds what the digits of the ID number say.
    fn meaning_toggle(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let pressed = theme.pressed;
        div()
            .id("meaning")
            .debug_selector(|| "meaning".to_owned())
            .min_h(px(44.))
            .px_4()
            .rounded_xl()
            .bg(theme.row)
            .active(move |style| style.bg(pressed))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(15.))
            .child("เลขแต่ละหลักบอกอะไร")
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.muted)
                    .child(if self.meaning_open {
                        "ซ่อน"
                    } else {
                        "แสดง"
                    }),
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.meaning_open = !this.meaning_open;
                this.selection = None;
                cx.notify();
            }))
    }

    /// What each group of digits in the ID number says, one fact a group.
    fn meaning(&self, cid: &Cid, theme: &Theme, cx: &mut Context<Self>) -> gpui::Div {
        let meaning = cid.meaning();
        let group = |label, value: String, note: Option<&'static str>, chips, cx: &mut _| {
            let note = note.map(|text| (text, theme.muted));
            self.fact(label, value, px(16.), theme.text, note, chips, theme, cx)
        };
        let unknown = || "ไม่ทราบ".to_owned();
        let digits = cid.as_str();
        let kind = meaning
            .kind
            .map_or_else(unknown, |kind| kind.thai().to_owned());

        let rows = div().flex().flex_col().gap_2().child(group(
            "หลักที่ 1 · ได้เลขมาอย่างไร",
            kind,
            None,
            vec![chip("เลข", &digits[..1])],
            cx,
        ));
        let rows = if let (Some(office), Some(serial)) = (meaning.office, meaning.serial) {
            let bangkok = meaning.province.is_some_and(|p| p.code == "10");
            let (district_label, province_label) = if bangkok {
                ("เขต", "")
            } else {
                ("อำเภอ", "จังหวัด")
            };
            let mut place = Vec::new();
            let mut chips = vec![chip("รหัส", office)];
            if let Some(d) = meaning.district {
                place.push(format!("{district_label}{}", d.name_th));
                chips.push(chip(district_label, d.name_th));
            }
            if let Some(p) = meaning.province {
                place.push(format!("{province_label}{}", p.name_th));
                chips.push(chip("จังหวัด", p.name_th));
            }
            let note = match meaning.district {
                Some(d) if d.old => Some("รหัสเก่า"),
                None if bangkok => Some("ไม่ใช่รหัสเขต"),
                None if !place.is_empty() => Some("ไม่ใช่รหัสอำเภอ"),
                _ => None,
            };
            let place = if place.is_empty() {
                unknown()
            } else {
                place.join(" ")
            };
            rows.child(group(
                "หลักที่ 2-5 · สำนักทะเบียนที่ออกเลข",
                place,
                note,
                chips,
                cx,
            ))
            .child(group(
                "หลักที่ 6-12 · ลำดับที่สำนักทะเบียนกำหนด",
                serial,
                None,
                Vec::new(),
                cx,
            ))
        } else {
            rows.child(group(
                "หลักที่ 2-12",
                digits[1..12].to_owned(),
                Some("เลขที่ขึ้นต้นด้วย 00 แบ่งหลักต่างออกไป"),
                Vec::new(),
                cx,
            ))
        };
        rows.child(group(
            "หลักที่ 13 · เลขตรวจสอบว่าพิมพ์ถูก",
            meaning.check_digit.to_string(),
            None,
            Vec::new(),
            cx,
        ))
        .child(
            div()
                .px_4()
                .pb_1()
                .text_size(px(13.))
                .text_color(theme.muted)
                .child("เลขนี้ไม่ใช่หลักฐานสัญชาติ")
                .child("ที่เกิด หรือที่อยู่"),
        )
    }

    /// One fact from the card: its value, then its parts as chips.
    #[allow(clippy::too_many_arguments)]
    fn fact(
        &self,
        label: &'static str,
        value: String,
        text_size: Pixels,
        color: Rgba,
        note: Option<(&'static str, Rgba)>,
        chips: Vec<Chip>,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let pressed = theme.pressed;
        div()
            .px_4()
            .py_2()
            .rounded_xl()
            .bg(theme.row)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(px(13.))
                    .text_color(theme.muted)
                    .child(label)
                    .when_some(note, |el, (text, color)| {
                        el.child(div().text_color(color).child(text))
                    }),
            )
            .child(self.value(label, value, text_size, color, theme, cx))
            .when(!chips.is_empty(), |el| {
                el.child(div().flex().flex_wrap().gap_2().pt_1().children(
                    chips.into_iter().enumerate().map(|(index, chip)| {
                        let copies = chip.text.clone();
                        div()
                            .id((label, index))
                            .debug_selector(|| format!("chip:{label}:{}", chip.text))
                            .min_h(px(40.))
                            .px_3()
                            .rounded_lg()
                            .bg(theme.chip)
                            .active(move |style| style.bg(pressed))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(theme.muted)
                                    .child(chip.caption),
                            )
                            .child(div().text_size(px(16.)).child(chip.text))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.selection = None;
                                this.copy(copies.clone(), cx)
                            }))
                    }),
                ))
            })
    }

    /// A value's text. A tap copies all of it; a drag copies the stretch
    /// dragged over, which stays marked until the next press.
    fn value(
        &self,
        field: &'static str,
        text: String,
        text_size: Pixels,
        color: Rgba,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let marked = self
            .selection
            .as_ref()
            .filter(|selection| selection.field == field)
            .map(Selection::range)
            .filter(|range| !range.is_empty() && range.end <= text.len());
        let mut styled = StyledText::new(text.clone());
        if let Some(range) = marked {
            let mark = HighlightStyle {
                background_color: Some(Hsla::from(theme.select)),
                ..Default::default()
            };
            styled = styled.with_highlights([(range, mark)]);
        }
        let layout = styled.layout().clone();
        let at = move |layout: &TextLayout, text: &str, position: Point<Pixels>| {
            let mut index = match layout.index_for_position(position) {
                Ok(index) | Err(index) => index.min(text.len()),
            };
            while !text.is_char_boundary(index) {
                index -= 1;
            }
            index
        };
        div()
            .id(field)
            .debug_selector(|| format!("value:{field}"))
            .w_full()
            .cursor_text()
            .text_size(text_size)
            .line_height(text_size * 1.5)
            .text_color(color)
            .on_mouse_down(MouseButton::Left, {
                let (layout, text) = (layout.clone(), text.clone());
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    let index = at(&layout, &text, event.position);
                    this.selection = Some(Selection {
                        field,
                        anchor: index,
                        head: index,
                        dragging: true,
                    });
                    cx.notify();
                })
            })
            .on_mouse_move({
                let (layout, text) = (layout.clone(), text.clone());
                cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                    if event.pressed_button != Some(MouseButton::Left) {
                        return;
                    }
                    if let Some(selection) = &mut this.selection
                        && selection.field == field
                        && selection.dragging
                    {
                        selection.head = at(&layout, &text, event.position);
                        cx.notify();
                    }
                })
            })
            .on_mouse_up(MouseButton::Left, {
                let text = text.clone();
                cx.listener(move |this, _: &MouseUpEvent, _, cx| this.finish(field, &text, cx))
            })
            .on_mouse_up_out(MouseButton::Left, {
                let text = text.clone();
                cx.listener(move |this, _: &MouseUpEvent, _, cx| this.finish(field, &text, cx))
            })
            .child(styled)
    }

    /// Ends a press on a value: copies the stretch dragged over, or all of
    /// the value when there was no drag.
    fn finish(&mut self, field: &'static str, text: &str, cx: &mut Context<Self>) {
        let Some(selection) = &mut self.selection else {
            return;
        };
        if selection.field != field || !selection.dragging {
            return;
        }
        selection.dragging = false;
        let range = selection.range();
        match text.get(range) {
            Some(part) if !part.trim().is_empty() => self.copy(part.to_owned(), cx),
            _ => {
                self.selection = None;
                self.copy(text.to_owned(), cx);
            }
        }
    }

    /// What is on the clipboard now, and the two actions on the whole card.
    fn bar(
        &self,
        loaded: &Loaded,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let fresh = self.echo_fresh.is_some();
        let (echo_label, echo_text, echo_color) = match &self.echo {
            Some(Echo::Copied(text)) => ("คัดลอกแล้ว", text.replace('\n', " · "), theme.good),
            Some(Echo::Saved(path)) => ("บันทึกรูปแล้ว", path.to_string(), theme.good),
            Some(Echo::Problem(why)) => ("ไม่สำเร็จ", why.to_string(), theme.bad),
            None => ("", "แตะเพื่อคัดลอก · ลากเพื่อเลือกบางส่วน".to_owned(), theme.muted),
        };
        let photo_ready = matches!(loaded.photo, Photo::Ready(_));
        let photo_label = match loaded.photo {
            Photo::Ready(_) => "บันทึกรูป",
            Photo::Reading(..) => "รูปยังอ่านไม่ครบ",
            Photo::Failed => "ไม่มีรูป",
        };
        let pressed = theme.pressed;
        let button = |id: &'static str, label: &'static str, enabled: bool| {
            div()
                .id(id)
                .debug_selector(|| id.to_owned())
                .flex_1()
                .h(px(48.))
                .rounded_xl()
                .bg(theme.chip)
                .when(enabled, |el| {
                    el.cursor_pointer().active(move |style| style.bg(pressed))
                })
                .when(!enabled, |el| el.text_color(theme.muted))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(15.))
                .child(label)
        };
        div()
            .flex_shrink_0()
            .px_4()
            .pt_2()
            .pb_3()
            .bg(theme.row)
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(13.))
                    .when(!echo_label.is_empty(), |el| {
                        el.child(
                            div()
                                .flex_shrink_0()
                                .text_color(echo_color)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(echo_label),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(if fresh { theme.text } else { theme.muted })
                            .child(echo_text),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        button("copy-all", "คัดลอกทั้งหมด", true)
                            .on_click(cx.listener(|this, _, _, cx| this.copy_everything(cx))),
                    )
                    .child(
                        button("save-photo", photo_label, photo_ready)
                            .on_click(cx.listener(|this, _, _, cx| this.save_photo(cx))),
                    ),
            )
    }
}

/// The card drawn as it lies on the table, to check against the plastic.
/// A stand-in for the layout, not a copy of the artwork.
fn id_card(loaded: &Loaded, width: Pixels, today: ThaiDate) -> impl IntoElement + use<> {
    let card = &loaded.card;
    let w = (f32::from(width) - 32.).clamp(288., 430.);
    let k = w / 328.;
    let s = |n: f32| px(n * k);
    let ink = rgb(0x14273d);
    let faint = rgb(0x4a6480);
    let spaced_cid = card.cid.formatted().replace('-', " ");
    let line = |label: &'static str, value: String, size: f32| {
        div()
            .flex()
            .items_baseline()
            .gap(s(5.))
            .child(
                div()
                    .text_size(s(7.5))
                    .text_color(faint)
                    .flex_shrink_0()
                    .child(label),
            )
            .child(div().text_size(s(size)).child(value))
    };
    let expired = card.is_expired(today);
    div()
        .w(px(w))
        .h(px(w / 1.586))
        .mx_auto()
        .flex_shrink_0()
        .rounded(s(12.))
        .overflow_hidden()
        .bg(linear_gradient(
            160.,
            linear_color_stop(rgb(0xcfe2f1), 0.),
            linear_color_stop(rgb(0xf4f8fb), 1.),
        ))
        .text_color(ink)
        .p(s(12.))
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .justify_between()
                .items_baseline()
                .child(
                    div()
                        .text_size(s(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("บัตรประจำตัวประชาชน"),
                )
                .child(
                    div()
                        .text_size(s(8.))
                        .text_color(faint)
                        .child("Thai National ID Card"),
                ),
        )
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(s(6.))
                .child(
                    div()
                        .text_size(s(7.5))
                        .text_color(faint)
                        .child("เลขประจำตัวประชาชน"),
                )
                .child(
                    div()
                        .text_size(s(15.))
                        .font_weight(FontWeight::BOLD)
                        .child(spaced_cid),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(s(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(s(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(card.name_th.to_string()),
                        )
                        .child(line(
                            "Name",
                            format!("{} {}", card.name_en.prefix, card.name_en.first),
                            10.,
                        ))
                        .child(line("Last name", card.name_en.last.clone(), 10.))
                        .child(line("เกิดวันที่", card.birth_date.to_string(), 10.))
                        .child(line("Date of Birth", card.birth_date.english(), 9.))
                        .child(
                            div()
                                .pt(s(2.))
                                .text_size(s(8.))
                                .line_height(s(12.))
                                .line_clamp(2)
                                .child(format!("ที่อยู่ {}", card.address)),
                        ),
                )
                .child(div().flex().flex_col().justify_end().child(photo_frame(
                    &loaded.photo,
                    s(72.),
                    s(86.),
                    s(8.),
                ))),
        )
        .child(
            div()
                .pt(s(3.))
                .flex()
                .justify_between()
                .child(line("วันออกบัตร", card.issue_date.to_string(), 8.5))
                .child(
                    line("วันบัตรหมดอายุ", card.expiry_date.to_string(), 8.5)
                        .when(expired, |el| el.text_color(rgb(0xb3261e))),
                ),
        )
}

/// The photo, or the truth about it while it is still coming off the card.
fn photo_frame(photo: &Photo, w: Pixels, h: Pixels, font: Pixels) -> impl IntoElement + use<> {
    let frame = div()
        .w(w)
        .h(h)
        .flex_shrink_0()
        .rounded(font * 0.5)
        .overflow_hidden()
        .bg(rgba(0x14273d22))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .text_size(font)
        .text_color(rgb(0x4a6480));
    match photo {
        Photo::Ready(image) => frame
            .child(img(image.clone()).size_full().object_fit(ObjectFit::Cover))
            .into_any_element(),
        Photo::Failed => frame.child("ไม่มีรูป").into_any_element(),
        Photo::Reading(done, total) => frame
            .child("กำลังอ่านรูป")
            .child(format!("{done}/{total}"))
            .with_animation(
                "photo",
                Animation::new(Duration::from_millis(1200))
                    .repeat()
                    .with_easing(pulsating_between(0.45, 1.0)),
                |el, delta| el.opacity(delta),
            )
            .into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use budprachachon::Reader;
    use budprachachon::mock::MockCard;
    use gpui::{Modifiers, TestAppContext, VisualTestContext};

    use super::*;

    /// A window showing the sample card, fully read.
    fn sample(cx: &mut TestAppContext) -> (gpui::Entity<CardView>, &mut VisualTestContext) {
        let (view, cx) = cx.add_window_view(|_, _| CardView::idle(Task::ready(())));
        let mut reader = Reader::new(MockCard::sample()).unwrap();
        let card = reader.read().unwrap();
        let laser = reader.read_laser_id().unwrap();
        let photo = reader.read_photo(|_, _| {}).unwrap();
        view.update(cx, |view, cx| {
            view.apply(Msg::Reading);
            view.apply(Msg::Card(Box::new(card)));
            view.apply(Msg::LaserId(Some(laser)));
            view.apply(Msg::Photo(photo));
            cx.notify();
        });
        cx.simulate_resize(size(px(412.), px(3000.)));
        cx.run_until_parked();
        (view, cx)
    }

    fn clipboard(cx: &VisualTestContext) -> String {
        cx.read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default()
    }

    fn tap(cx: &mut VisualTestContext, selector: &'static str) {
        let bounds = cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("no {selector} on screen"));
        cx.simulate_click(bounds.center(), Modifiers::default());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn tapping_a_value_copies_all_of_it(cx: &mut TestAppContext) {
        let (_, cx) = sample(cx);
        tap(cx, "value:เลขประจำตัวประชาชน");
        assert_eq!(clipboard(cx), "1-2345-67890-12-1");
        tap(cx, "value:ที่อยู่");
        assert_eq!(
            clipboard(cx),
            "99/1 หมู่ที่ 4 ซอยสุขใจ ถนนเจริญกรุง แขวงสีลม เขตบางรัก กรุงเทพมหานคร"
        );
    }

    #[gpui::test]
    fn tapping_a_chip_copies_that_part(cx: &mut TestAppContext) {
        let (_, cx) = sample(cx);
        tap(cx, "chip:เลขประจำตัวประชาชน:1234567890121");
        assert_eq!(clipboard(cx), "1234567890121");
        tap(cx, "chip:ชื่อตัวและชื่อสกุล:สมชาย");
        assert_eq!(clipboard(cx), "สมชาย");
        tap(cx, "chip:ที่อยู่:สีลม");
        assert_eq!(clipboard(cx), "สีลม");
        tap(cx, "chip:เกิดวันที่:15/01/2538");
        assert_eq!(clipboard(cx), "15/01/2538");
        tap(cx, "chip:เลขหลังบัตร (Laser ID):ME0123456789");
        assert_eq!(clipboard(cx), "ME0123456789");
    }

    /// Reads another card in place of the one on screen.
    fn swap_card(view: &gpui::Entity<CardView>, cx: &mut VisualTestContext, cid: &str) {
        let mut reader = Reader::new(MockCard::sample().with_cid(cid)).unwrap();
        let card = reader.read().unwrap();
        view.update(cx, |view, cx| {
            view.apply(Msg::Removed);
            view.apply(Msg::Reading);
            view.apply(Msg::Card(Box::new(card)));
            cx.notify();
        });
        cx.run_until_parked();
    }

    const KIND: &str = "value:หลักที่ 1 · ได้เลขมาอย่างไร";
    const OFFICE: &str = "value:หลักที่ 2-5 · สำนักทะเบียนที่ออกเลข";

    #[gpui::test]
    fn the_digits_unfold_and_copy(cx: &mut TestAppContext) {
        let (view, cx) = sample(cx);
        swap_card(&view, cx, "3100900123455");
        assert!(cx.debug_bounds(KIND).is_none());
        tap(cx, "meaning");
        tap(cx, KIND);
        assert_eq!(
            clipboard(cx),
            "ตอนเริ่มให้เลข มีชื่อในทะเบียนบ้านอยู่แล้ว (ถึง 31 พ.ค. 2527)"
        );
        tap(cx, OFFICE);
        assert_eq!(clipboard(cx), "เขตพระโขนง กรุงเทพมหานคร");
        tap(cx, "chip:หลักที่ 2-5 · สำนักทะเบียนที่ออกเลข:1009");
        assert_eq!(clipboard(cx), "1009");
        tap(cx, "value:หลักที่ 6-12 · ลำดับที่สำนักทะเบียนกำหนด");
        assert_eq!(clipboard(cx), "0012345");
        tap(cx, "value:หลักที่ 13 · เลขตรวจสอบว่าพิมพ์ถูก");
        assert_eq!(clipboard(cx), "5");
        tap(cx, "meaning");
        assert!(cx.debug_bounds(KIND).is_none());
    }

    #[gpui::test]
    fn another_card_starts_folded(cx: &mut TestAppContext) {
        let (view, cx) = sample(cx);
        tap(cx, "meaning");
        // 2345 is no district's code, so only the province is named.
        tap(cx, OFFICE);
        assert_eq!(clipboard(cx), "จังหวัดตราด");
        swap_card(&view, cx, "0010040000001");
        assert!(cx.debug_bounds(KIND).is_none());
        tap(cx, "meaning");
        assert!(cx.debug_bounds(OFFICE).is_none());
        tap(cx, "value:หลักที่ 2-12");
        assert_eq!(clipboard(cx), "01004000000");
    }

    #[gpui::test]
    fn dragging_across_a_value_copies_that_stretch(cx: &mut TestAppContext) {
        let (view, cx) = sample(cx);
        let bounds = cx.debug_bounds("value:Name").unwrap();
        let y = bounds.center().y;
        let from = gpui::point(bounds.left() + px(1.), y);
        let to = gpui::point(bounds.left() + bounds.size.width * 0.5, y);
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        let copied = clipboard(cx);
        let whole = "Mr. Somchai Jaidee";
        assert!(
            !copied.is_empty() && copied.len() < whole.len() && whole.starts_with(&copied),
            "copied {copied:?}"
        );
        // The stretch stays marked so the person sees what was taken.
        view.read_with(cx, |view, _| {
            assert_eq!(view.selection.as_ref().unwrap().range(), 0..copied.len());
        });
    }

    #[gpui::test]
    fn copy_everything_and_the_echo(cx: &mut TestAppContext) {
        let (view, cx) = sample(cx);
        tap(cx, "copy-all");
        let all = clipboard(cx);
        assert!(all.starts_with("เลขประจำตัวประชาชน: 1234567890121\nชื่อ: นายสมชาย ใจดี\n"));
        assert!(all.ends_with("เลขหลังบัตร: ME0-1234567-89"));
        view.read_with(cx, |view, _| {
            assert!(matches!(&view.echo, Some(Echo::Copied(text)) if text.as_ref() == all));
        });
    }

    #[gpui::test]
    fn a_card_handed_back_stays_until_cleared(cx: &mut TestAppContext) {
        let (view, cx) = sample(cx);
        assert!(cx.debug_bounds("clear").is_none());
        view.update(cx, |view, cx| {
            view.apply(Msg::Removed);
            cx.notify();
        });
        cx.run_until_parked();
        tap(cx, "chip:Name:Jaidee");
        assert_eq!(clipboard(cx), "Jaidee");
        tap(cx, "clear");
        view.read_with(cx, |view, _| {
            assert!(matches!(view.shown, Shown::Nothing));
            assert!(view.cards.is_empty());
        });
    }

    #[gpui::test]
    fn earlier_cards_stay_to_go_back_to(cx: &mut TestAppContext) {
        let (view, cx) = sample(cx);
        let mut reader = Reader::new(
            MockCard::sample()
                .with_cid("3100900123455")
                .with_name_th("นางสาว#มาลี##รักไทย"),
        )
        .unwrap();
        let second = reader.read().unwrap();
        view.update(cx, |view, cx| {
            view.apply(Msg::Removed);
            view.apply(Msg::Reading);
            view.apply(Msg::Card(Box::new(second.clone())));
            cx.notify();
        });
        cx.run_until_parked();
        tap(cx, "value:เลขประจำตัวประชาชน");
        assert_eq!(clipboard(cx), "3-1009-00123-45-5");

        // Going back while the second card's photo is still coming in.
        tap(cx, "history:1234567890121");
        tap(cx, "value:เลขประจำตัวประชาชน");
        assert_eq!(clipboard(cx), "1-2345-67890-12-1");
        view.update(cx, |view, cx| {
            view.apply(Msg::PhotoFailed);
            view.apply(Msg::Removed);
            cx.notify();
        });
        view.read_with(cx, |view, _| {
            assert!(matches!(view.cards[0].photo, Photo::Ready(_)));
            assert!(matches!(view.cards[1].photo, Photo::Failed));
            assert!(matches!(view.shown, Shown::Card(0)));
        });

        // The same person again takes the place of their earlier read.
        view.update(cx, |view, cx| {
            view.apply(Msg::Reading);
            view.apply(Msg::Card(Box::new(second)));
            view.apply(Msg::Removed);
            cx.notify();
        });
        cx.run_until_parked();
        view.read_with(cx, |view, _| assert_eq!(view.cards.len(), 2));

        // Removing one leaves the other.
        tap(cx, "clear");
        tap(cx, "value:เลขประจำตัวประชาชน");
        assert_eq!(clipboard(cx), "1-2345-67890-12-1");
        assert!(cx.debug_bounds("history:1234567890121").is_none());
    }

    #[gpui::test]
    fn pulling_the_card_mid_read_drops_it(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| CardView::idle(Task::ready(())));
        view.update(cx, |view, _| {
            view.apply(Msg::Reading);
            view.apply(Msg::Removed);
        });
        view.read_with(cx, |view, _| assert!(matches!(view.shown, Shown::Nothing)));
    }
}
