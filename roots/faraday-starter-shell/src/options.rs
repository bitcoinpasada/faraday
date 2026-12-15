//! The command line (S6: no event is made here): `--image FILE`, `--downloads DIR`, `--size WxH`,
//! `--timings`, `--uninstall`, `--version` and `--help`, and `--sticks DIR` for the folder
//! Faraday Demo's sticks are made in (`docs/STARTER.md` §5.3).

use faraday_port::Text;
use faraday_starter_product::StarterOptions;
use faraday_window::WindowOptions;

const HELP: &str = "faraday-starter [--image FILE] [--downloads DIR] [--size WxH] [--timings] [--uninstall] | --version\n  --image: write FILE (.img, .img.xz, or -boot.vfat for keep data) in place of a found stick image\n  --downloads: the folder Transfer sends from and saves into (default ~/Downloads)\n  --sticks: the folder Faraday Demo's sticks are folders in (default ~/faraday-sticks)\n  --timings: once a second, what the frames cost on stderr\n  --version: print this build's version and exit\n  --uninstall: open on Installed, with Uninstall asked once (Windows' uninstall entry runs this)";

/// The window opens at this size, as the Starter always did.
const OPENS_AT: (u16, u16) = (1100, 760);

/// What the command line gives: the product's options, the window's, and the two folders.
pub struct Options {
    /// `--uninstall` and `--image`; what this computer says of its look is read by the root.
    pub product: StarterOptions,
    /// The window's.
    pub window: WindowOptions,
    /// The folder Faraday Demo's sticks are folders in.
    pub sticks: String,
    /// The folder Transfer sends from and saves into; none is the home folder's `Downloads`.
    pub downloads: Option<String>,
}

/// What reading the arguments ended in, other than options.
#[derive(Debug, PartialEq, Eq)]
pub enum Stop {
    /// `--help`: the text, and the process ends well.
    Help,
    /// `--version`: the version line, and the process ends well.
    Version,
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
        Err(Stop::Version) => {
            println!("{}", faraday_starter_product::version_line());
            std::process::exit(0);
        }
        Err(Stop::Refused(why)) => {
            eprintln!("faraday-starter: {why}");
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

/// `WxH` as two numbers.
fn size_of(s: &str) -> Option<(u16, u16)> {
    let (w, h) = s.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

/// The options the arguments give, or why they give none. `home` is where `faraday-sticks` is
/// made when `--sticks` is not given. `--version` answers before any other argument is read: the
/// installed copy is asked this (`docs/STARTER.md` §5.2).
pub fn read(args: impl IntoIterator<Item = String>, home: &str) -> Result<Options, Stop> {
    let mut args = args.into_iter().peekable();
    if args.peek().map(String::as_str) == Some("--version") {
        return Err(Stop::Version);
    }
    let mut product = StarterOptions::plain();
    let mut window = WindowOptions {
        look: crate::look::look(),
        size: Some(OPENS_AT),
        panel: None,
        aspect: None,
        ppi: None,
        timings: false,
        no_camera: false,
    };
    let mut sticks = format!("{home}/faraday-sticks");
    let mut downloads = None;
    while let Some(arg) = args.next() {
        let mut value = |what: &str| match args.next() {
            Some(v) => Ok(v),
            None => refused::<String>(what),
        };
        match arg.as_str() {
            "--image" => product.image = Some(Text::of(&value("--image needs a file")?)),
            "--downloads" => downloads = Some(value("--downloads needs a directory")?),
            "--sticks" => sticks = value("--sticks needs a directory")?,
            "--size" => match size_of(&value("--size needs WxH")?) {
                Some(size) => window.size = Some(size),
                None => return refused("--size needs WxH"),
            },
            "--timings" => window.timings = true,
            // The Windows uninstall entry's command (§5.2): the window opens on Installed with
            // Uninstall asked once.
            "--uninstall" => product.uninstall = true,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Result<Options, Stop> {
        read(list.iter().map(|s| (*s).to_string()), "/h")
    }

    /// Invariant: With no flag the Starter opens at its own window size, with Demo sticks in the home folder, no image and no uninstall asked.
    /// Regression: A default moves (the size, the sticks folder, Uninstall asked) and a person's first start differs from the documented one.
    /// Owner: root
    #[test]
    fn no_flag_gives_the_defaults() {
        let Ok(o) = args(&[]) else {
            panic!("no flag is refused")
        };
        assert_eq!(o.window.size, Some((1100, 760)));
        assert_eq!(o.sticks, "/h/faraday-sticks");
        assert!(o.downloads.is_none() && !o.window.timings);
        assert!(!o.product.uninstall && o.product.image.is_none());
    }

    /// Invariant: Each flag of the Starter's command line, `--uninstall` and `--sticks` among them, reaches the option it names.
    /// Regression: A flag is read into the wrong field or dropped, so the Windows uninstall entry opens Home instead of Uninstall.
    /// Owner: root
    #[test]
    fn the_flags_reach_their_options() {
        let Ok(o) = args(&[
            "--image",
            "/i/faraday.img",
            "--downloads",
            "/d",
            "--sticks",
            "/s",
            "--size",
            "800x600",
            "--timings",
            "--uninstall",
        ]) else {
            panic!("the flags are refused")
        };
        assert_eq!(
            o.product.image.as_ref().map(Text::as_str),
            Some("/i/faraday.img")
        );
        assert!(o.product.uninstall && o.window.timings);
        assert_eq!(o.window.size, Some((800, 600)));
        assert_eq!(
            (o.sticks.as_str(), o.downloads.as_deref()),
            ("/s", Some("/d"))
        );
    }

    /// Invariant: A flag not understood, a flag missing its value and a size that is not WxH are each refused with their words, `--version` and `--help` answer, and nothing opens.
    /// Regression: A bad value is taken as a default, so a typo in a size opens a window the person did not ask for; `--version` is not answered first, so the installed copy cannot be asked its version.
    /// Owner: root
    #[test]
    fn a_bad_flag_is_refused_with_its_text() {
        for (bad, text) in [
            (&["--size", "big"][..], "--size needs WxH"),
            (&["--image"], "--image needs a file"),
            (&["--downloads"], "--downloads needs a directory"),
            (&["--wat"], "unknown argument --wat"),
        ] {
            assert_eq!(args(bad).err(), Some(Stop::Refused(text.to_string())));
        }
        assert_eq!(args(&["--help"]).err(), Some(Stop::Help));
        assert_eq!(args(&["--version"]).err(), Some(Stop::Version));
        assert_eq!(
            args(&["--uninstall", "--version"]).err(),
            Some(Stop::Refused("unknown argument --version".to_string()))
        );
    }
}
