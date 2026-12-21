use iced::widget::svg::{self, Handle};
use iced::{Color, Length};

/// Thin-stroke 1.5px vector icon helper for Aero Prism VisionOS UI.
pub fn icon<'a>(svg_str: &'static str, size: f32, color: Color) -> svg::Svg<'a> {
    svg::Svg::new(Handle::from_memory(svg_str.as_bytes()))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
}

/// Brand icon rendered with its own full gradient colors (MinDesign v3.2 Solar Amber-Rose prism mark).
pub fn brand_icon<'a>(size: f32) -> svg::Svg<'a> {
    svg::Svg::new(Handle::from_memory(BRAND_MARK.as_bytes()))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
}

pub const BRAND_MARK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#F59E0B"/>
      <stop offset="56%" stop-color="#EC4899"/>
      <stop offset="100%" stop-color="#FB7185"/>
    </linearGradient>
    <linearGradient id="prism" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#FFFFFF"/>
      <stop offset="100%" stop-color="#FEF3C7"/>
    </linearGradient>
  </defs>
  <rect x="1.5" y="1.5" width="29" height="29" rx="8.5" fill="url(#bg)" stroke="rgba(255,255,255,0.52)" stroke-width="1.2"/>
  <rect x="7" y="8" width="18" height="16" rx="3.2" fill="none" stroke="url(#prism)" stroke-width="1.9"/>
  <circle cx="12.2" cy="13.2" r="1.8" fill="#FFFFFF"/>
  <path d="M24.2 20.4 L19.6 15.8 C18.9 15.1 17.8 15.1 17.1 15.8 L10.2 22.8" fill="none" stroke="url(#prism)" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##;

pub const PHOTO_VIEWER: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <rect x="3" y="4" width="18" height="16" rx="3"/>
  <circle cx="9" cy="10" r="1.7"/>
  <path d="M21 16l-4.5-4.5a1.6 1.6 0 0 0-2.3 0L6 19.7"/>
</svg>"##;

pub const SPARKLES: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 3l1.7 5.3L19 10l-5.3 1.7L12 17l-1.7-5.3L5 10l5.3-1.7L12 3z"/>
  <path d="M19 3v3M20.5 4.5h-3M5 17v3M6.5 18.5h-3"/>
</svg>"##;

pub const PRISM_SHARPEN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 3L3 19h18L12 3z"/>
  <path d="M12 3v16"/>
  <path d="M12 11l5.5 4.5"/>
</svg>"##;

pub const LAYERS_BATCH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 3L3 8l9 5 9-5-9-5z"/>
  <path d="M3 12.5l9 5 9-5"/>
  <path d="M3 17l9 5 9-5"/>
</svg>"##;

pub const SHIELD_PRIVACY: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 3l7.5 3v6c0 4.6-3.2 7.8-7.5 9-4.3-1.2-7.5-4.4-7.5-9V6L12 3z"/>
  <path d="M9.5 12.2l1.8 1.8 3.6-3.8"/>
</svg>"##;

pub const SPLIT_COMPARE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 3v18"/>
  <path d="M8 7H5a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2h3"/>
  <path d="M16 7h3a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2h-3"/>
</svg>"##;

pub const COPY_CLEAN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <rect x="8" y="8" width="12" height="12" rx="2.5"/>
  <path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/>
  <path d="M12 14l1.5 1.5L16.5 12"/>
</svg>"##;

pub const MORE_DOTS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor">
  <circle cx="6" cy="12" r="1.7"/>
  <circle cx="12" cy="12" r="1.7"/>
  <circle cx="18" cy="12" r="1.7"/>
</svg>"##;

pub const FILMSTRIP: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <rect x="3" y="5" width="18" height="14" rx="2.5"/>
  <path d="M8 5v14M16 5v14"/>
</svg>"##;

pub const SLIDERS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M4 6h16M4 12h16M4 18h16"/>
  <circle cx="9" cy="6" r="2" fill="currentColor"/>
  <circle cx="15" cy="12" r="2" fill="currentColor"/>
  <circle cx="11" cy="18" r="2" fill="currentColor"/>
</svg>"##;

pub const FOLDER_OPEN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M3 7a2 2 0 0 1 2-2h4.2l2 2.2H19a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z"/>
</svg>"##;

pub const SETTINGS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="12" cy="12" r="3"/>
  <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.09a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.09a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>
</svg>"##;

pub const SEARCH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="11" cy="11" r="7"/>
  <path d="M20 20l-3.8-3.8"/>
</svg>"##;

pub const WIN_MIN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16">
  <rect x="3.2" y="7.6" width="9.6" height="1.4" rx="0.7" fill="currentColor"/>
</svg>"##;

pub const WIN_MAX: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.35">
  <rect x="3.5" y="3.5" width="9" height="9" rx="1.4"/>
</svg>"##;

pub const WIN_CLOSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round">
  <path d="M4 4l8 8M12 4l-8 8"/>
</svg>"##;

pub const CHEVRON_LEFT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
  <path d="M15 6l-6 6 6 6"/>
</svg>"##;

pub const CHEVRON_RIGHT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
  <path d="M9 6l6 6-6 6"/>
</svg>"##;

pub const ROTATE_CW: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M20 11a8 8 0 1 0-2.3 5.6"/>
  <path d="M20 4v7h-7"/>
</svg>"##;

pub const FLIP_H: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 3v18"/>
  <path d="M8 7L4 12l4 5V7z"/>
  <path d="M16 7l4 5-4 5V7z"/>
</svg>"##;

pub const DOWNLOAD: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 4v12M7.5 11.5L12 16l4.5-4.5M4 20h16"/>
</svg>"##;

pub const TRASH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13"/>
</svg>"##;

pub const EXTERNAL_LINK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M14 4h6v6M10 14L20 4M19 14v5a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h5"/>
</svg>"##;

pub const CHECK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M5 12.5l4.5 4.5L19 7.5"/>
</svg>"##;

pub const EYE_ON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M2 12s3.8-6 10-6 10 6 10 6-3.8 6-10 6-10-6-10-6z"/>
  <circle cx="12" cy="12" r="2.8"/>
</svg>"##;

pub const EYE_OFF: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M3 3l18 18M10.6 10.6a2.5 2.5 0 0 0 3.5 3.5M6.5 6.8C4 8.4 2 12 2 12s3.8 6 10 6c1.9 0 3.6-.5 5-1.3M9.9 5.2A10.6 10.6 0 0 1 12 5c6.2 0 10 7 10 7a16.8 16.8 0 0 1-2.8 3.6"/>
</svg>"##;

pub const REFRESH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M20 6v5h-5M4 18v-5h5"/>
  <path d="M5.6 9A7.5 7.5 0 0 1 19.5 11M18.4 15A7.5 7.5 0 0 1 4.5 13"/>
</svg>"##;

pub const ARROW_UP_CIRCLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="12" cy="12" r="9"/>
  <path d="M12 16V8M8.5 11.5L12 8l3.5 3.5"/>
</svg>"##;

pub const HOME: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M3 10.5L12 3l9 7.5"/>
  <path d="M5.5 9.5V20a1 1 0 0 0 1 1H10v-5.5a1 1 0 0 1 1-1h2a1 1 0 0 1 1 1V21h3.5a1 1 0 0 0 1-1V9.5"/>
</svg>"##;

pub const INFO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="12" cy="12" r="9"/>
  <path d="M12 16v-4.2"/>
  <circle cx="12" cy="8.2" r="0.8" fill="currentColor" stroke="none"/>
</svg>"##;

pub const PIN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M15 4.5l4.5 4.5-3.2 3.2 1.2 4.3-4.3-1.2-3.7 3.7-2.5-2.5 3.7-3.7-1.2-4.3 4.3 1.2L15 4.5z"/>
  <path d="M5 19l4-4"/>
</svg>"##;
