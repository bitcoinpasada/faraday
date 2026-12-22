//! The command line (S6: no event is made here).

use faraday_demo_product::DemoOptions;
use faraday_demo_product::TextSize;
use faraday_port::Text;
use faraday_window::WindowOptions;

const HELP: &str = "faraday [--sticks DIR] [--size WxH] [--downloads DIR] [--panel INCHES [--aspect W:H] [--ppi N]] [--text standard|large|larger] [--timings] [--no-camera]\n  the sticks are the pills at the top of the window\n  --downloads: the folder Transfer sends from and saves into (default ~/Downloads)\n  --panel: a device's screen at its true size: 2.8 is the Pi's panel (3:4), 5 a phone (9:16)\n  --aspect: the panel's width to height · --ppi: this screen's pixels per inch, if its EDID is wrong\n  --text: the text size to start at, as Settings sets it\n  --timings: once a second, what the frames cost (render, copy to the window, frame to frame) on stderr\n  --no-camera: no camera is offered";

/// What the command line gives: the product's options, the window's, and the two folders.
pub struct Options {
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
        look: crate::look::look(),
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
            // `--transfer` is refused as unknown until Transfer is a page the Demo shows: the
            // online app routes it, but no destination opens it yet.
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
            // not shown: a line on the console of the desktop shell, no screen shows it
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
