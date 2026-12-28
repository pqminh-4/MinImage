use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Mutex, OnceLock};

use iced::widget::image as iced_image;
use iced::widget::svg::{self, Handle};
use iced::{Color, ContentFit, Element, Length};

const BRAND_LOGO_PNG: &[u8] = include_bytes!("../../../../assets/icons/128x128.png");

static BRAND_LOGO_HANDLE: OnceLock<iced_image::Handle> = OnceLock::new();
static SVG_HANDLE_CACHE: OnceLock<Mutex<HashMap<usize, Handle>>> = OnceLock::new();

fn cached_svg_handle(svg_str: &'static str) -> Handle {
    let cache = SVG_HANDLE_CACHE.get_or_init(|| Mutex::new(HashMap::with_capacity(16)));
    let key = svg_str.as_ptr() as usize;
    let mut map = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(h) = map.get(&key) {
        return h.clone();
    }
    let handle = Handle::from_memory(svg_str.as_bytes());
    map.insert(key, handle.clone());
    handle
}

fn decode_embedded_png_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let buf_size = reader.output_buffer_size()?;
    let mut buf = vec![0u8; buf_size];
    let info = reader.next_frame(&mut buf).ok()?;
    let raw = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in raw.as_chunks::<3>().0 {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        _ => return None,
    };
    Some((info.width, info.height, rgba))
}

fn cached_brand_handle() -> iced_image::Handle {
    BRAND_LOGO_HANDLE
        .get_or_init(|| {
            if let Some((w, h, rgba)) = decode_embedded_png_rgba(BRAND_LOGO_PNG) {
                iced_image::Handle::from_rgba(w, h, rgba)
            } else {
                iced_image::Handle::from_bytes(BRAND_LOGO_PNG)
            }
        })
        .clone()
}

pub fn icon<'a>(svg_str: &'static str, size: f32, color: Color) -> svg::Svg<'a> {
    svg::Svg::new(cached_svg_handle(svg_str))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
}

pub fn brand_icon<'a, Message: 'a>(size: f32) -> Element<'a, Message> {
    iced_image::Image::new(cached_brand_handle())
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .content_fit(ContentFit::Contain)
        .into()
}

pub const WIN_MIN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round">
  <path d="M3.5 8.5h9"/>
</svg>"##;

pub const WIN_CLOSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round">
  <path d="M4 4l8 8M12 4l-8 8"/>
</svg>"##;

pub const DOWNLOAD: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 4v12M7.5 11.5L12 16l4.5-4.5M4 20h16"/>
</svg>"##;

pub const CHECK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M5 12.5l4.5 4.5L19 7.5"/>
</svg>"##;

pub const FOLDER: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M3 7a2 2 0 0 1 2-2h4.2l2 2.2H19a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z"/>
</svg>"##;

pub const SLIDERS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M4 7h16M4 17h16"/>
  <circle cx="9" cy="7" r="2.2" fill="currentColor"/>
  <circle cx="15" cy="17" r="2.2" fill="currentColor"/>
</svg>"##;

pub const EXTERNAL_LINK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <path d="M14 4h6v6M10 14L20 4M19 14v5a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h5"/>
</svg>"##;

pub const TRASH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13"/>
</svg>"##;

pub const SHIELD: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 3l7.5 3v6c0 4.6-3.2 7.8-7.5 9-4.3-1.2-7.5-4.4-7.5-9V6L12 3z"/>
  <path d="M9.5 12.2l1.8 1.8 3.6-3.8"/>
</svg>"##;

pub const SPARKLES: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 3l1.7 5.3L19 10l-5.3 1.7L12 17l-1.7-5.3L5 10l5.3-1.7L12 3z"/>
</svg>"##;

pub const SUN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="12" cy="12" r="4"/>
  <path d="M12 2.5v2M12 19.5v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2.5 12h2M19.5 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41"/>
</svg>"##;

pub const MOON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M20.5 14.5A8.5 8.5 0 1 1 9.5 3.5a6.7 6.7 0 0 0 11 11z"/>
</svg>"##;
