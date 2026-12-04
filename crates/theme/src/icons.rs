//! Fireside's icons, drawn on a 24-unit grid in white so they can take any color.

use eframe::egui::{self, Color32, Image, Rect, Ui, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Icon {
    uri: &'static str,
    svg: &'static str,
}

macro_rules! icon {
    ($name:ident, $file:literal, $body:literal) => {
        pub const $name: Icon = Icon {
            uri: concat!("bytes://sedge-", $file, ".svg"),
            svg: concat!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="white" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">"##,
                $body,
                "</svg>"
            ),
        };
    };
}

icon!(
    HOME,
    "home",
    r##"<path d="M4 11 12 4l8 7"/><path d="M6.5 10v9.5h11V10"/><path d="M10 19.5V14h4v5.5"/>"##
);
icon!(
    MUSIC,
    "music",
    r##"<path d="M9 17.5V6l10-2v11.5"/><circle cx="6.7" cy="17.5" r="2.4"/><circle cx="16.7" cy="15.5" r="2.4"/>"##
);
icon!(
    FILM,
    "film",
    r##"<rect x="3.5" y="5" width="17" height="14" rx="2.5"/><path d="M8 5v14M16 5v14M3.5 12h17M3.5 8.5H8M3.5 15.5H8M16 8.5h4.5M16 15.5h4.5"/>"##
);
icon!(
    FILE,
    "file",
    r##"<path d="M7 3.5h7l4 4v13H7a1 1 0 0 1-1-1v-15a1 1 0 0 1 1-1Z"/><path d="M14 3.5v4h4M12 11v6M9 14h6"/>"##
);
icon!(
    FOLDER,
    "folder",
    r##"<path d="M3.5 7a1.5 1.5 0 0 1 1.5-1.5h4.5L12 8h7a1.5 1.5 0 0 1 1.5 1.5v8A1.5 1.5 0 0 1 19 19H5a1.5 1.5 0 0 1-1.5-1.5Z"/>"##
);
icon!(
    LINK,
    "link",
    r##"<path d="M10 14a4 4 0 0 0 5.7 0l3-3A4 4 0 0 0 13 5.3l-1.2 1.2"/><path d="M14 10a4 4 0 0 0-5.7 0l-3 3A4 4 0 0 0 11 18.7l1.2-1.2"/>"##
);
icon!(
    QUEUE,
    "queue",
    r##"<path d="M4 6.5h12M4 12h12M4 17.5h7"/><path d="m15.5 14.5 5 3-5 3Z" fill="white"/>"##
);
icon!(
    LIST,
    "list",
    r##"<path d="M9 6.5h11M9 12h11M9 17.5h11"/><circle cx="4.5" cy="6.5" r="1" fill="white"/><circle cx="4.5" cy="12" r="1" fill="white"/><circle cx="4.5" cy="17.5" r="1" fill="white"/>"##
);
icon!(PLAY, "play", r##"<path d="M8 5.5v13L19 12Z" fill="white"/>"##);
icon!(
    PAUSE,
    "pause",
    r##"<rect x="6.5" y="5.5" width="3.6" height="13" rx="1" fill="white"/><rect x="13.9" y="5.5" width="3.6" height="13" rx="1" fill="white"/>"##
);
icon!(
    PREVIOUS,
    "previous",
    r##"<path d="M18 6v12l-9-6Z" fill="white"/><path d="M6 6v12"/>"##
);
icon!(
    NEXT,
    "next",
    r##"<path d="M6 6v12l9-6Z" fill="white"/><path d="M18 6v12"/>"##
);
icon!(
    BACK,
    "back",
    r##"<path d="M11.5 7v10L4 12Z" fill="white"/><path d="M20 7v10l-7.5-5Z" fill="white"/>"##
);
icon!(
    FORWARD,
    "forward",
    r##"<path d="M12.5 7v10L20 12Z" fill="white"/><path d="M4 7v10l7.5-5Z" fill="white"/>"##
);
icon!(
    VOLUME,
    "volume",
    r##"<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4Z" fill="white"/><path d="M15.5 9a4.5 4.5 0 0 1 0 6M18 6.5a8 8 0 0 1 0 11"/>"##
);
icon!(
    MUTED,
    "muted",
    r##"<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4Z" fill="white"/><path d="m15.5 9.5 5 5m0-5-5 5"/>"##
);
icon!(
    EXPAND,
    "expand",
    r##"<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/>"##
);
icon!(
    SHRINK,
    "shrink",
    r##"<path d="M9 4v5H4M15 4v5h5M9 20v-5H4M15 20v-5h5"/>"##
);
icon!(
    SUBTITLES,
    "subtitles",
    r##"<rect x="3.5" y="5" width="17" height="14" rx="3"/><path d="M7 15h5M15 15h2M7 11.5h2M12 11.5h5"/>"##
);
icon!(
    TRACKS,
    "tracks",
    r##"<path d="M5 10v4M9 6v12M13 9v6M17 4v16M21 10v4"/>"##
);
icon!(
    SPEED,
    "speed",
    r##"<path d="M4.5 18a8.5 8.5 0 1 1 15 0"/><path d="m12 14 4-4"/><circle cx="12" cy="14" r="1.3" fill="white"/>"##
);
icon!(
    SLIDERS,
    "sliders",
    r##"<path d="M6 4v7M6 15v5M12 4v3M12 11v9M18 4v10M18 18v2"/><circle cx="6" cy="13" r="2"/><circle cx="12" cy="9" r="2"/><circle cx="18" cy="16" r="2"/>"##
);
icon!(
    CAMERA,
    "camera",
    r##"<path d="M3.5 8.5A1.5 1.5 0 0 1 5 7h3l1.5-2h5L16 7h3a1.5 1.5 0 0 1 1.5 1.5V18a1.5 1.5 0 0 1-1.5 1.5H5A1.5 1.5 0 0 1 3.5 18Z"/><circle cx="12" cy="13" r="3.4"/>"##
);
icon!(
    HEADPHONES,
    "headphones",
    r##"<path d="M4.5 15v-3a7.5 7.5 0 0 1 15 0v3"/><rect x="4" y="13.5" width="4" height="6.5" rx="1.5"/><rect x="16" y="13.5" width="4" height="6.5" rx="1.5"/>"##
);
icon!(MENU, "menu", r##"<path d="M4.5 7h15M4.5 12h15M4.5 17h15"/>"##);
icon!(CLOSE, "close", r##"<path d="m6.5 6.5 11 11m0-11-11 11"/>"##);
icon!(PLUS, "plus", r##"<path d="M12 5v14M5 12h14"/>"##);
icon!(
    STAR,
    "star",
    r##"<path d="m12 4 2.4 5 5.4.7-4 3.7 1 5.4-4.8-2.7L7.2 18.8l1-5.4-4-3.7L9.6 9Z"/>"##
);
icon!(
    STARRED,
    "starred",
    r##"<path d="m12 4 2.4 5 5.4.7-4 3.7 1 5.4-4.8-2.7L7.2 18.8l1-5.4-4-3.7L9.6 9Z" fill="white"/>"##
);
icon!(
    SHUFFLE,
    "shuffle",
    r##"<path d="M4 7h3c5 0 5 10 10 10h3M4 17h3c1.8 0 2.9-1.3 3.8-3M13.2 10c.9-1.7 2-3 3.8-3h3"/><path d="m17.5 4.5 2.7 2.5-2.7 2.5M17.5 14.5l2.7 2.5-2.7 2.5"/>"##
);
icon!(
    REPEAT,
    "repeat",
    r##"<path d="M5 12V10a3 3 0 0 1 3-3h11M19 12v2a3 3 0 0 1-3 3H5"/><path d="m16.5 4.5 2.7 2.5-2.7 2.5M7.5 14.5 4.8 17l2.7 2.5"/>"##
);
icon!(
    REPEAT_ONE,
    "repeat-one",
    r##"<path d="M5 12V10a3 3 0 0 1 3-3h11M19 12v2a3 3 0 0 1-3 3H5"/><path d="m16.5 4.5 2.7 2.5-2.7 2.5M7.5 14.5 4.8 17l2.7 2.5M11 10.8l1.5-1v4.6"/>"##
);
icon!(
    BROOM,
    "broom",
    r##"<path d="M14 4 11 11M7.5 11.5h8l2 8.5h-12Z"/><path d="M10 20v-3.5M13.5 20v-3.5"/>"##
);
icon!(
    SAVE,
    "save",
    r##"<path d="M12 4v11M7.5 10.5 12 15l4.5-4.5M5 19.5h14"/>"##
);
icon!(UP, "up", r##"<path d="M15 5.5 8.5 12l6.5 6.5"/>"##);
icon!(
    REFRESH,
    "refresh",
    r##"<path d="M19 12a7 7 0 1 1-2.2-5.1M19 4v4h-4"/>"##
);

icon!(
    MOON,
    "moon",
    r##"<path d="M19.5 14.5A8 8 0 0 1 9.5 4.5a8 8 0 1 0 10 10Z"/>"##
);

icon!(
    GRID,
    "grid",
    r##"<rect x="4" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.5"/>"##
);

icon!(
    TV,
    "tv",
    r##"<rect x="3.5" y="7.5" width="17" height="12" rx="2.5"/><path d="m8.5 3.5 3.5 4 3.5-4"/>"##
);
icon!(
    CHECKLIST,
    "checklist",
    r##"<path d="m4 7 1.8 1.8L9 5.5M4 16.5l1.8 1.8L9 15M13 7h7M13 17h7"/>"##
);

icon!(
    CAST,
    "cast",
    r##"<path d="M4 8V6.5A1.5 1.5 0 0 1 5.5 5h13A1.5 1.5 0 0 1 20 6.5v11a1.5 1.5 0 0 1-1.5 1.5H14"/><path d="M4 12a7 7 0 0 1 7 7M4 15.5A3.5 3.5 0 0 1 7.5 19"/><circle cx="4.5" cy="18.5" r="0.6" fill="white"/>"##
);
icon!(
    MINI,
    "mini",
    r##"<rect x="3.5" y="5" width="17" height="14" rx="2.5"/><rect x="11.5" y="11.5" width="6.5" height="5" rx="1" fill="white"/>"##
);

impl Icon {
    pub fn image(self, size: f32, color: Color32) -> Image<'static> {
        Image::from_bytes(self.uri, self.svg.as_bytes())
            .fit_to_exact_size(Vec2::splat(size))
            .tint(color)
    }

    /// Paints the icon centered in `rect`.
    pub fn paint(self, ui: &Ui, rect: Rect, size: f32, color: Color32) {
        self.image(size, color)
            .paint_at(ui, Rect::from_center_size(rect.center(), Vec2::splat(size)));
    }
}

/// Needed once before any icon is shown.
pub fn install(ctx: &egui::Context) {
    egui_extras::install_image_loaders(ctx);
}
