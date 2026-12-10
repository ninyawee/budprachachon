//! บัตรประชาชน: shows what is on a Thai national ID card.
//!
//! Built for a phone held in one hand with a USB reader hanging off it:
//! one column, large rows, tap a row to copy it.

mod worker;

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use budprachachon::{IdCard, ThaiDate};
use gpui::{
    Animation, AnimationExt, App, Bounds, ClipboardItem, Context, FontWeight, Image, ImageFormat,
    ObjectFit, Rgba, SharedString, Task, TitlebarOptions, Window, WindowAppearance, WindowBounds,
    WindowOptions, div, img, prelude::*, pulsating_between, px, rgb, size,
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
    Card(Box<IdCard>, Photo),
}

enum Photo {
    Reading(usize, usize),
    Ready(Arc<Image>),
    Failed,
}

struct CardView {
    service: Service,
    shown: Shown,
    /// The row just copied, by label, until its mark fades.
    copied: Option<(&'static str, Task<()>)>,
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
        Self {
            service: Service::Readers(0),
            shown: Shown::Nothing,
            copied: None,
            _reader: reader,
        }
    }

    fn apply(&mut self, msg: Msg) {
        match msg {
            Msg::ServiceDown => {
                self.service = Service::Down;
                self.shown = Shown::Nothing;
            }
            Msg::Readers(count) => self.service = Service::Readers(count),
            Msg::Reading => self.shown = Shown::Reading,
            Msg::Card(card) => self.shown = Shown::Card(card, Photo::Reading(0, 20)),
            Msg::Failed(why) => self.shown = Shown::Failed(why.into()),
            Msg::Removed => {
                self.shown = Shown::Nothing;
                self.copied = None;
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
        if let Shown::Card(_, slot) = &mut self.shown {
            *slot = photo;
        }
    }

    fn copy(&mut self, label: &'static str, value: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(value));
        let fade = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1600))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.copied = None;
                cx.notify();
            });
        });
        self.copied = Some((label, fade));
        cx.notify();
    }
}

struct Theme {
    bg: Rgba,
    row: Rgba,
    pressed: Rgba,
    text: Rgba,
    muted: Rgba,
    good: Rgba,
    bad: Rgba,
}

impl Theme {
    fn of(window: &Window) -> Self {
        match window.appearance() {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self {
                bg: rgb(0x121417),
                row: rgb(0x1c1f24),
                pressed: rgb(0x2a2f37),
                text: rgb(0xf2f3f5),
                muted: rgb(0x9aa1ad),
                good: rgb(0x6fd08c),
                bad: rgb(0xff7b72),
            },
            _ => Self {
                bg: rgb(0xf4f5f7),
                row: rgb(0xffffff),
                pressed: rgb(0xe3e6eb),
                text: rgb(0x16181d),
                muted: rgb(0x5f6875),
                good: rgb(0x1a7f37),
                bad: rgb(0xc62828),
            },
        }
    }
}

impl Render for CardView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(window);
        let body = match &self.shown {
            Shown::Card(card, photo) => self.card(card, photo, &theme, cx).into_any_element(),
            Shown::Reading => notice("กำลังอ่านบัตร", "อย่าเพิ่งถอดบัตร", theme.text, &theme)
                .with_animation(
                    "reading",
                    Animation::new(Duration::from_millis(1200))
                        .repeat()
                        .with_easing(pulsating_between(0.45, 1.0)),
                    |el, delta| el.opacity(delta),
                )
                .into_any_element(),
            Shown::Failed(why) => notice(
                "อ่านบัตรไม่ได้",
                &format!("{why}\nถอดบัตรแล้วเสียบใหม่"),
                theme.bad,
                &theme,
            )
            .into_any_element(),
            Shown::Nothing => match self.service {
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
            }
            .into_any_element(),
        };
        div()
            .id("page")
            .size_full()
            .overflow_y_scroll()
            .bg(theme.bg)
            .text_color(theme.text)
            .font_family("Noto Sans Thai")
            .child(body)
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

impl CardView {
    fn card(
        &self,
        card: &IdCard,
        photo: &Photo,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        // The core keeps no clock; this shell supplies today's date.
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let today = ThaiDate::from_unix_seconds(now as i64);
        let expiry = if card.expiry_date.is_lifetime() {
            ("ตลอดชีพ".to_owned(), theme.text)
        } else if card.is_expired(today) {
            (format!("{} · หมดอายุแล้ว", card.expiry_date), theme.bad)
        } else {
            (card.expiry_date.to_string(), theme.text)
        };
        let born = if card.birth_date.is_complete() {
            format!("{} · อายุ {} ปี", card.birth_date, card.age(today))
        } else {
            format!("พ.ศ. {} · อายุ {} ปี", card.birth_date, card.age(today))
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(photo_frame(photo, theme))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(self.text_row(
                                "ชื่อตัวและชื่อสกุล",
                                card.name_th.to_string(),
                                theme,
                                cx,
                            ))
                            .child(self.text_row("Name", card.name_en.to_string(), theme, cx)),
                    ),
            )
            .child(self.row(
                "เลขประจำตัวประชาชน",
                card.cid.formatted(),
                card.cid.to_string(),
                px(26.),
                theme.text,
                theme,
                cx,
            ))
            .child(self.text_row("เกิดวันที่", born, theme, cx))
            .child(self.text_row("เพศ", card.gender.thai().to_owned(), theme, cx))
            .child(self.text_row("ที่อยู่", card.address.to_string(), theme, cx))
            .child(self.text_row("วันออกบัตร", card.issue_date.to_string(), theme, cx))
            .child(self.row(
                "วันบัตรหมดอายุ",
                expiry.0.clone(),
                expiry.0,
                px(18.),
                expiry.1,
                theme,
                cx,
            ))
            // gpui wraps Thai only at spaces, and the issuer is written without any.
            .child(self.row(
                "สถานที่ออกบัตร",
                card.issuer.replace('/', " / "),
                card.issuer.clone(),
                px(18.),
                theme.text,
                theme,
                cx,
            ))
    }

    fn text_row(
        &self,
        label: &'static str,
        value: String,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.row(label, value.clone(), value, px(18.), theme.text, theme, cx)
    }

    /// A fact from the card. Tapping it copies `copies`.
    #[allow(clippy::too_many_arguments)]
    fn row(
        &self,
        label: &'static str,
        shows: String,
        copies: String,
        text_size: gpui::Pixels,
        color: Rgba,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let copied = matches!(self.copied, Some((row, _)) if row == label);
        let pressed = theme.pressed;
        div()
            .id(label)
            .min_h(px(60.))
            .px_4()
            .py_2()
            .rounded_xl()
            .bg(theme.row)
            .active(move |style| style.bg(pressed))
            .flex()
            .flex_col()
            .justify_center()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(px(13.))
                    .text_color(theme.muted)
                    .child(label)
                    .when(copied, |el| {
                        el.child(div().text_color(theme.good).child("คัดลอกแล้ว"))
                    }),
            )
            .child(
                div()
                    .text_size(text_size)
                    .line_height(text_size * 1.5)
                    .text_color(color)
                    .child(shows),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.copy(label, copies.clone(), cx)))
    }
}

/// The photo, or the truth about it while it is still coming off the card.
fn photo_frame(photo: &Photo, theme: &Theme) -> impl IntoElement + use<> {
    let frame = div()
        .w(px(108.))
        .h(px(129.))
        .flex_shrink_0()
        .rounded_xl()
        .overflow_hidden()
        .bg(theme.row)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .text_size(px(13.))
        .text_color(theme.muted);
    match photo {
        Photo::Ready(image) => frame
            .child(img(image.clone()).size_full().object_fit(ObjectFit::Cover))
            .into_any_element(),
        Photo::Failed => frame.child("อ่านรูปไม่ได้").into_any_element(),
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
