//! The command line (S6: no event is made here).

use faraday_demo_product::DemoOptions;
use faraday_kernel::settings::TextSize;
use faraday_port::Text;
use faraday_window::WindowOptions;

const HELP: &str = "faraday [--sticks DIR] [--size WxH] [--transfer] [--downloads DIR] [--panel INCHES [--aspect W:H] [--ppi N]] [--text standard|large|larger] [--timings] [--no-camera]\n  the sticks are the pills at the top of the window\n  --transfer: open on Transfer · --downloads: the folder Transfer sends from and saves into (default ~/Downloads)\n  --panel: a device's screen at its true size: 2.8 is the Pi's panel (3:4), 5 a phone (9:16)\n  --aspect: the panel's width to height · --ppi: this screen's pixels per inch, if its EDID is wrong\n  --text: the text size to start at, as Settings sets it\n  --timings: once a second, what the frames cost (render, copy to the window, frame to frame) on stderr\n  --no-camera: no camera is offered";

/// What the command line gives: the product's options, the window's, and the two folders.
pub struct Options {
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "read by `product`, once the Demo can be made from them"
        )
    )]
    pub product: DemoOptions,
    pub window: WindowOptions,
    /// The folder the sticks are folders in.
    pub sticks: String,
    /// The folder Transfer sends from and saves into; none is the home folder's `Downloads`.
    pub downloads: Option<String>,
}

/// What reading the arguments ended in, other than options.
#[derive(Debug, PartialEq, Eq)]
pub enum Stop {
    /// `--help`: the text, and the process ends well.
    Help,
    /// A flag not understood: what to say, and the process ends with 2.
    Refused(String),
}

/// The command line of this process; one that cannot be read is said and the process ends.
#[must_use]
pub fn parse() -> Options {
    match read(std::env::args().skip(1), &home()) {
        Ok(options) => options,
        Err(Stop::Help) => {
            println!("{HELP}");
            std::process::exit(0);
        }
        Err(Stop::Refused(why)) => {
            eprintln!("faraday: {why}");
            std::process::exit(2);
        }
    }
}

/// The home folder, `$HOME` or the Windows profile.
fn home() -> String {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| String::from("."))
}

fn refused<T>(why: &str) -> Result<T, Stop> {
    Err(Stop::Refused(why.to_string()))
}

/// The text size an `--text` value names.
fn text_size(name: &str) -> Option<TextSize> {
    match name {
        "standard" => Some(TextSize::Standard),
        "large" => Some(TextSize::Large),
        "larger" => Some(TextSize::Larger),
        _ => None,
    }
}

/// `A` `sep` `B` as two numbers.
fn pair<T: std::str::FromStr>(s: &str, sep: char) -> Option<(T, T)> {
    let (a, b) = s.split_once(sep)?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

/// The options the arguments give, or why they give none. `home` is where `faraday-sticks` is
/// made when `--sticks` is not given.
pub fn read(args: impl IntoIterator<Item = String>, home: &str) -> Result<Options, Stop> {
    let mut product = DemoOptions {
        text: None,
        transfer: false,
    };
    let mut window = WindowOptions {
        size: None,
        panel: None,
        aspect: None,
        ppi: None,
        timings: false,
        no_camera: false,
    };
    let mut sticks = format!("{home}/faraday-sticks");
    let mut downloads = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut value = |what: &str| match args.next() {
            Some(v) => Ok(v),
            None => refused::<String>(what),
        };
        match arg.as_str() {
            "--sticks" => sticks = value("--sticks needs a directory")?,
            "--downloads" => downloads = Some(value("--downloads needs a directory")?),
            "--transfer" => product.transfer = true,
            "--timings" => window.timings = true,
            "--no-camera" => window.no_camera = true,
            "--text" => {
                let size = text_size(&value("--text needs standard, large or larger")?);
                match size {
                    Some(size) => product.text = Some(size),
                    None => return refused("--text needs standard, large or larger"),
                }
            }
            "--panel" => {
                let v = value("--panel needs a diagonal in inches, 1 to 13")?;
                match v.trim_end_matches("in").parse::<f64>() {
                    Ok(i) if (1.0..=13.0).contains(&i) => window.panel = Some(Text::of(&v)),
                    _ => return refused("--panel needs a diagonal in inches, 1 to 13"),
                }
            }
            "--aspect" => {
                let v = value("--aspect needs W:H, such as 3:4")?;
                match pair::<f64>(&v, ':') {
                    Some((w, h)) if w > 0.0 && h > 0.0 => window.aspect = Some(Text::of(&v)),
                    _ => return refused("--aspect needs W:H, such as 3:4"),
                }
            }
            "--ppi" => {
                let v = value("--ppi needs this screen's pixels per inch")?;
                match v.parse::<u16>() {
                    Ok(p) if (50..=1000).contains(&p) => window.ppi = Some(p),
                    _ => return refused("--ppi needs this screen's pixels per inch"),
                }
            }
            "--size" => {
                let v = value("--size needs WxH")?;
                match pair::<u16>(&v, 'x') {
                    Some(size) => window.size = Some(size),
                    None => return refused("--size needs WxH"),
                }
            }
            "--help" | "-h" => return Err(Stop::Help),
            other => return refused(&format!("unknown argument {other}")),
        }
    }
    Ok(Options {
        product,
        window,
        sticks,
        downloads,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Result<Options, Stop> {
        read(list.iter().map(|s| (*s).to_string()), "/h")
    }

    /// Invariant: With no flag the Demo opens at its own window size, with sticks in the home folder and Transfer not first.
    /// Regression: A default moves (the sticks folder, a flag on) and a person's first start differs from the documented one.
    /// Owner: faraday-demo
    #[test]
    fn no_flag_gives_the_defaults() {
        let Ok(o) = args(&[]) else {
            panic!("no flag is refused")
        };
        assert_eq!(o.sticks, "/h/faraday-sticks");
        assert!(o.downloads.is_none() && o.window.size.is_none() && o.window.panel.is_none());
        assert!(!o.product.transfer && o.product.text.is_none());
        assert!(!o.window.timings && !o.window.no_camera);
    }

    /// Invariant: Each flag of the command line reaches the option it names.
    /// Regression: A flag is read into the wrong field or dropped, so the window opens at the wrong size or Transfer is not first.
    /// Owner: faraday-demo
    #[test]
    fn the_flags_reach_their_options() {
        let Ok(o) = args(&[
            "--size",
            "800x600",
            "--transfer",
            "--sticks",
            "/s",
            "--downloads",
            "/d",
            "--panel",
            "2.8",
            "--aspect",
            "3:4",
            "--ppi",
            "300",
            "--text",
            "large",
            "--no-camera",
            "--timings",
        ]) else {
            panic!("the flags are refused")
        };
        assert_eq!(o.window.size, Some((800, 600)));
        assert_eq!(
            (o.sticks.as_str(), o.downloads.as_deref()),
            ("/s", Some("/d"))
        );
        assert_eq!(o.window.ppi, Some(300));
        assert!(o.product.transfer && o.window.no_camera && o.window.timings);
        assert!(matches!(o.product.text, Some(TextSize::Large)));
    }

    /// Invariant: A flag not understood is refused with its text and nothing opens.
    /// Regression: A bad value is taken as a default, so a typo in a size or a panel opens a window the person did not ask for.
    /// Owner: faraday-demo
    #[test]
    fn a_bad_flag_is_refused_with_its_text() {
        for (bad, text) in [
            (&["--size", "big"][..], "--size needs WxH"),
            (
                &["--panel", "20"],
                "--panel needs a diagonal in inches, 1 to 13",
            ),
            (
                &["--text", "huge"],
                "--text needs standard, large or larger",
            ),
            (&["--ppi"], "--ppi needs this screen's pixels per inch"),
            (&["--wat"], "unknown argument --wat"),
        ] {
            assert_eq!(args(bad).err(), Some(Stop::Refused(text.to_string())));
        }
        assert_eq!(args(&["--help"]).err(), Some(Stop::Help));
    }
}
