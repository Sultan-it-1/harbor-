//! Colours, shared widgets and right-to-left helpers.

use iced::widget::{button, column, container, image, row, space, text, Row};
use iced::{border, Background, Border, Color, Element, Length, Shadow, Theme};

pub const BG: Color = Color::from_rgb(0.043, 0.043, 0.059);
pub const PANEL: Color = Color::from_rgb(0.082, 0.082, 0.106);
pub const CARD: Color = Color::from_rgb(0.12, 0.12, 0.15);
pub const MUTED: Color = Color::from_rgb(0.62, 0.62, 0.68);
pub const TEXT: Color = Color::from_rgb(0.95, 0.95, 0.97);
pub const ACCENT: Color = Color::from_rgb(0.231, 0.51, 0.965);
pub const DANGER: Color = Color::from_rgb(0.94, 0.33, 0.33);

pub const POSTER_W: f32 = 150.0;
pub const POSTER_H: f32 = 225.0;

pub fn theme() -> Theme {
    Theme::custom(
        "Harbor",
        iced::theme::Palette {
            background: BG,
            text: TEXT,
            primary: ACCENT,
            success: Color::from_rgb(0.2, 0.75, 0.45),
            warning: Color::from_rgb(0.95, 0.7, 0.2),
            danger: DANGER,
        },
    )
}

/// A row whose children run right to left in Arabic.
pub fn dir_row<'a, M: 'a>(rtl: bool, mut items: Vec<Element<'a, M>>) -> Row<'a, M> {
    if rtl {
        items.reverse();
    }
    Row::with_children(items)
}

pub fn panel<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> container::Container<'a, M> {
    container(content).padding(16).style(|_| container::Style {
        background: Some(Background::Color(PANEL)),
        border: border::rounded(12),
        ..Default::default()
    })
}

pub fn title<'a, M: 'a>(s: impl text::IntoFragment<'a>) -> Element<'a, M> {
    text(s).size(22).color(TEXT).into()
}

pub fn muted<'a, M: 'a>(s: impl text::IntoFragment<'a>) -> Element<'a, M> {
    text(s).size(14).color(MUTED).into()
}

fn base_button(bg: Option<Color>, fg: Color, status: button::Status) -> button::Style {
    let bg = match (bg, status) {
        (Some(c), button::Status::Hovered) => Some(Color { a: c.a, r: c.r * 1.15, g: c.g * 1.15, b: c.b * 1.15 }),
        (Some(c), button::Status::Pressed) => Some(Color { a: c.a, r: c.r * 0.9, g: c.g * 0.9, b: c.b * 0.9 }),
        (None, button::Status::Hovered | button::Status::Pressed) => Some(Color::from_rgba(1.0, 1.0, 1.0, 0.08)),
        (c, _) => c,
    };
    button::Style {
        background: bg.map(Background::Color),
        text_color: if matches!(status, button::Status::Disabled) { MUTED } else { fg },
        border: Border { radius: 8.0.into(), ..Default::default() },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn primary_style(_: &Theme, status: button::Status) -> button::Style {
    base_button(Some(ACCENT), Color::WHITE, status)
}

pub fn secondary_style(_: &Theme, status: button::Status) -> button::Style {
    base_button(Some(CARD), TEXT, status)
}

pub fn ghost_style(_: &Theme, status: button::Status) -> button::Style {
    base_button(None, TEXT, status)
}

pub fn danger_style(_: &Theme, status: button::Status) -> button::Style {
    base_button(Some(Color::from_rgb(0.35, 0.12, 0.12)), Color::WHITE, status)
}

pub fn nav_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        if active {
            base_button(Some(Color::from_rgba(0.231, 0.51, 0.965, 0.22)), Color::WHITE, status)
        } else {
            base_button(None, MUTED, status)
        }
    }
}

/// A slim scrollbar for the rows of posters and season tabs.
pub fn thin_horizontal() -> iced::widget::scrollable::Direction {
    use iced::widget::scrollable::{Direction, Scrollbar};
    Direction::Horizontal(Scrollbar::new().width(5).scroller_width(5))
}

/// The image for a poster, or a plain card with the title while it loads.
pub fn poster<'a, M: 'a>(handle: Option<&image::Handle>, name: &'a str, w: f32, h: f32) -> Element<'a, M> {
    match handle {
        Some(h_) => container(image(h_.clone()).width(w).height(h).content_fit(iced::ContentFit::Cover))
            .style(|_| container::Style { border: border::rounded(10), ..Default::default() })
            .clip(true)
            .into(),
        None => container(text(name).size(14).color(MUTED).center())
            .width(w)
            .height(h)
            .padding(10)
            .center_x(w)
            .center_y(h)
            .style(|_| container::Style {
                background: Some(Background::Color(CARD)),
                border: border::rounded(10),
                ..Default::default()
            })
            .into(),
    }
}

/// A thin bar under a poster showing how much was watched.
pub fn progress_bar<'a, M: 'a>(fraction: f32, w: f32) -> Element<'a, M> {
    let done = (w * fraction.clamp(0.0, 1.0)).max(2.0);
    container(row![
        container(space()).width(done).height(4).style(|_| container::Style {
            background: Some(Background::Color(ACCENT)),
            border: border::rounded(2),
            ..Default::default()
        }),
        space().width(Length::Fill),
    ])
    .width(w)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.15))),
        border: border::rounded(2),
        ..Default::default()
    })
    .into()
}

pub fn spinner_text<'a, M: 'a>(s: &'a str) -> Element<'a, M> {
    column![text(s).size(15).color(MUTED)].padding(8).into()
}
