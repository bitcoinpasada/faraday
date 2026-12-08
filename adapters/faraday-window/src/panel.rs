//! A device's screen shown at its true size on this one (`--panel`): its
//! diagonal, its shape and this screen's pixels per inch.

use std::path::PathBuf;

use faraday_text::Text;

/// A device's screen, shown at its true size on this one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Panel {
    /// Its diagonal, inches.
    pub inches: f64,
    /// Its width to its height.
    pub aspect: (f64, f64),
    /// This screen's pixels per inch.
    pub ppi: f64,
}

impl Panel {
    /// The panel the command line names: `inches` (1 to 13), `aspect` as
    /// `W:H` (3:4 under four inches, 9:16 from four up when not given)
    /// and `ppi` (this screen's own, from its EDID when not given). The
    /// error is the reason to print.
    pub fn from_options(
        inches: &Text,
        aspect: Option<&Text>,
        ppi: Option<u16>,
    ) -> Result<Panel, String> {
        let inches: f64 = inches
            .as_str()
            .parse()
            .ok()
            .filter(|i| (1.0..=13.0).contains(i))
            .ok_or("--panel needs a diagonal in inches, 1 to 13")?;
        let aspect = match aspect {
            Some(a) => parse_aspect(a.as_str()).ok_or("--aspect needs W:H, such as 3:4")?,
            None if inches < 4.0 => (3.0, 4.0),
            None => (9.0, 16.0),
        };
        let ppi = match ppi {
            Some(p) if (50..=1000).contains(&p) => f64::from(p),
            Some(_) => return Err(String::from("--ppi needs this screen's pixels per inch")),
            // not shown: a line on the console of the desktop shell, no screen shows it
            None => screen_ppi().ok_or("this screen's pixels per inch are unknown: give --ppi")?,
        };
        Ok(Panel {
            inches,
            aspect,
            ppi,
        })
    }

    /// Its size in this screen's pixels.
    pub fn pixels(&self) -> (u32, u32) {
        let (aw, ah) = self.aspect;
        let d = (aw * aw + ah * ah).sqrt();
        let w = self.inches * aw / d * self.ppi;
        let h = self.inches * ah / d * self.ppi;
        (w.round() as u32, h.round() as u32)
    }
}

/// `W:H` as two positive numbers.
fn parse_aspect(s: &str) -> Option<(f64, f64)> {
    let (w, h) = s.split_once(':')?;
    let (w, h): (f64, f64) = (w.parse().ok()?, h.parse().ok()?);
    (w > 0.0 && h > 0.0).then_some((w, h))
}

/// This screen's pixels per inch, from the first connected panel's EDID:
/// its first detailed timing's active pixels over its size in millimetres.
fn screen_ppi() -> Option<f64> {
    let dir = std::fs::read_dir("/sys/class/drm").ok()?;
    let mut paths: Vec<PathBuf> = dir.flatten().map(|e| e.path()).collect();
    // A laptop's own panel first.
    paths.sort_by_key(|p| !p.to_string_lossy().contains("eDP"));
    for p in paths {
        let Ok(e) = std::fs::read(p.join("edid")) else {
            continue;
        };
        if e.len() < 72 {
            continue;
        }
        let px_w = f64::from(u16::from(e[56]) | (u16::from(e[58] & 0xF0) << 4));
        let px_h = f64::from(u16::from(e[59]) | (u16::from(e[61] & 0xF0) << 4));
        let mm_w = f64::from(u16::from(e[66]) | (u16::from(e[68] & 0xF0) << 4));
        let mm_h = f64::from(u16::from(e[67]) | (u16::from(e[68] & 0x0F) << 8));
        if px_w > 0.0 && mm_w > 0.0 && mm_h > 0.0 {
            let px = (px_w * px_w + px_h * px_h).sqrt();
            let inches = (mm_w * mm_w + mm_h * mm_h).sqrt() / 25.4;
            return Some(px / inches);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: A panel of 2.8 inches at 100 pixels per inch is shown 3:4, and one of 5 inches 9:16, at the pixels those inches come to on this screen.
    /// Regression: The window for a device's screen is sized in the wrong units or the wrong shape, so the app is not laid out at the device's true size.
    /// Owner: adapter
    #[test]
    fn a_panel_is_shown_at_its_true_size_in_its_default_shape() {
        let small = Panel::from_options(&Text::of("2.8"), None, Some(100)).unwrap();
        assert_eq!(small.pixels(), (168, 224));
        let phone = Panel::from_options(&Text::of("5"), None, Some(200)).unwrap();
        assert_eq!(phone.pixels(), (490, 872));
        let given = Panel::from_options(&Text::of("5"), Some(&Text::of("1:1")), Some(100)).unwrap();
        assert_eq!(given.pixels(), (354, 354));
    }
}
