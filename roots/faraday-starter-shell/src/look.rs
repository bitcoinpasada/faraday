//! The Starter window's title and icon (the window adapter holds no strings and decodes no picture).

use faraday_starter_product::window_title;
use faraday_window::{Icon, Look};

/// The application icon, a PNG of 8-bit RGBA.
const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

/// The title, the panel title and the icon, from the strings and the icon the root carries.
pub fn look() -> Look {
    look_of(ICON_PNG)
}

/// A `Look` whose icon is `png`'s pixels; a picture that is not 8-bit RGBA leaves the icon out.
fn look_of(png: &[u8]) -> Look {
    Look {
        title: window_title().to_string(),
        panel_title: window_title().to_string(),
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

    /// Invariant: The committed application icon decodes to whole RGBA pixels for the window.
    /// Regression: The icon is saved again as a palette or 16-bit picture and is silently left out, so the window shows the system's default icon.
    /// Owner: root
    #[test]
    fn the_committed_icon_decodes_for_the_window() {
        let Some(icon) = look().icon else {
            panic!("the application icon did not decode")
        };
        assert!(icon.width > 0 && icon.height > 0);
        assert_eq!(icon.rgba.len(), (icon.width * icon.height * 4) as usize);
        assert!(icon.rgba.chunks(4).any(|p| p[3] != 0));
    }
}
