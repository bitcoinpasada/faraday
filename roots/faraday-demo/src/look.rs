//! The Demo window's title and icon (the window adapter holds no strings and decodes no picture).

use faraday_demo_product::window_titles;
use faraday_window::{Icon, Look};

/// The application icon, a PNG of 8-bit RGBA.
const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

/// The title, the panel title and the icon, from the strings and the icon the root carries.
pub fn look() -> Look {
    look_of(ICON_PNG)
}

/// A `Look` whose icon is `png`'s pixels; a picture that is not 8-bit RGBA leaves the icon out.
fn look_of(png: &[u8]) -> Look {
    let (title, panel_title) = window_titles();
    Look {
        title: title.to_string(),
        panel_title: panel_title.to_string(),
        icon: decode(png),
    }
}

fn decode(png_bytes: &[u8]) -> Option<Icon> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png_bytes))
        .read_info()
        .ok()?;
    let mut rgba = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut rgba).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    rgba.truncate(info.buffer_size());
    Some(Icon {
        rgba,
        width: info.width,
        height: info.height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: The application icon the Demo carries decodes to the RGBA pixels the window takes.
    /// Regression: The icon file is saved again as a palette or an RGB PNG, so the window opens with the system's default icon and nothing says so.
    /// Owner: root
    #[test]
    fn the_window_icon_decodes() {
        assert!(look().icon.is_some());
    }
}
