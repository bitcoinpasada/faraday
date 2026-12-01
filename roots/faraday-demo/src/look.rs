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

    /// Invariant: The Demo window opens titled with the product's own title strings and carrying the application icon as whole RGBA pixels.
    /// Regression: The root hands the window an empty title or no icon, so the window shows the system's default name and icon on X11.
    /// Owner: root
    #[test]
    fn the_window_takes_the_titles_and_the_icon() {
        let look = look();
        let (title, panel_title) = window_titles();
        assert_eq!(look.title, title);
        assert_eq!(look.panel_title, panel_title);
        assert!(look.panel_title.contains("{}"));
        let Some(icon) = look.icon else {
            panic!("the application icon did not decode")
        };
        assert!(icon.width > 0 && icon.height > 0);
        assert_eq!(icon.rgba.len(), (icon.width * icon.height * 4) as usize);
        assert!(icon.rgba.chunks(4).any(|p| p[3] != 0));
    }

    /// Invariant: A picture that is not an RGBA PNG gives a window without an icon and with its title.
    /// Regression: A bad picture panics the start or blocks the title.
    /// Owner: root
    #[test]
    fn a_bad_picture_leaves_only_the_icon_out() {
        let look = look_of(b"not a png");
        assert!(look.icon.is_none());
        assert_eq!(look.title, window_titles().0);
    }
}
