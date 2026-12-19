//! The USB devices attached, as `/sys/bus/usb/devices` describes them:
//! the same attributes `faraday-grant` reads before it authorises a
//! device, read here for the app's device check (`docs/STARTER.md` §3.1a).
//! Every one of them is readable by any user; nothing is bound or opened.

use std::fs;
use std::path::Path;

use faraday_port::devices::{Interface, UsbDevice};

fn read(dir: &Path, name: &str) -> Option<String> {
    fs::read_to_string(dir.join(name))
        .ok()
        .map(|s| s.trim().to_string())
}

fn hex<T: TryFrom<u32>>(dir: &Path, name: &str) -> Option<T> {
    u32::from_str_radix(&read(dir, name)?, 16)
        .ok()
        .and_then(|v| T::try_from(v).ok())
}

/// Every device under `root` (`/sys/bus/usb/devices`), root hubs and
/// all, sorted by port, each with its interfaces.
pub fn devices(root: &Path) -> Vec<UsbDevice> {
    scan(root, false).unwrap_or_default()
}

/// [`devices`] for the device check's watch: `None` when the look failed, because the
/// directory cannot be listed or a device's identity or an interface's class cannot be read
/// (a device that went while it was looked at is read again at the next look). A failed look
/// is never "nothing attached" (06 section 7).
pub fn devices_read(root: &Path) -> Option<Vec<UsbDevice>> {
    scan(root, true)
}

fn scan(root: &Path, strict: bool) -> Option<Vec<UsbDevice>> {
    let Ok(entries) = fs::read_dir(root) else {
        return None;
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let mut out = Vec::new();
    for port in names.iter().filter(|n| !n.contains(':')) {
        let dir = root.join(port);
        let (Some(vendor), Some(product)) = (hex(&dir, "idVendor"), hex(&dir, "idProduct")) else {
            if strict {
                return None;
            }
            continue;
        };
        let prefix = format!("{port}:");
        let mut interfaces = Vec::new();
        for n in names.iter().filter(|n| n.starts_with(&prefix)) {
            let i = root.join(n);
            let class = hex(&i, "bInterfaceClass");
            let subclass = hex(&i, "bInterfaceSubClass");
            let protocol = hex(&i, "bInterfaceProtocol");
            if strict && (class.is_none() || subclass.is_none() || protocol.is_none()) {
                return None;
            }
            interfaces.push(Interface {
                class: class.unwrap_or(0),
                subclass: subclass.unwrap_or(0),
                protocol: protocol.unwrap_or(0),
            });
        }
        out.push(UsbDevice {
            port: faraday_text::Text::of(port),
            vendor,
            product,
            manufacturer: faraday_text::Text::of(&read(&dir, "manufacturer").unwrap_or_default()),
            name: faraday_text::Text::of(&read(&dir, "product").unwrap_or_default()),
            interfaces,
        });
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: A USB device reads as its own identity and interfaces, and a device behind it on a hub keeps its own.
    /// Regression: Interfaces are matched by the start of the port's name, so a hub is read with the interfaces of the keyboard behind it.
    /// Owner: adapter
    #[test]
    fn a_receiver_reads_as_its_identity_and_interfaces() {
        let root = std::env::temp_dir().join(format!("faraday-usb-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let put = |dir: &str, name: &str, value: &str| {
            fs::create_dir_all(root.join(dir)).unwrap();
            fs::write(root.join(dir).join(name), format!("{value}\n")).unwrap();
        };
        put("usb1", "idVendor", "1d6b");
        put("usb1", "idProduct", "0002");
        put("1-2", "idVendor", "046d");
        put("1-2", "idProduct", "c52b");
        put("1-2", "manufacturer", "Logitech");
        put("1-2", "product", "USB Receiver");
        put("1-2:1.0", "bInterfaceClass", "03");
        put("1-2:1.0", "bInterfaceSubClass", "01");
        put("1-2:1.0", "bInterfaceProtocol", "01");
        put("1-2.4", "idVendor", "1d6b");
        put("1-2.4", "idProduct", "0104");
        put("1-2.4:1.0", "bInterfaceClass", "08");
        let found = devices(&root);
        let _ = fs::remove_dir_all(&root);
        assert_eq!(found.len(), 3);
        let r = &found[0];
        assert_eq!(
            (r.port.as_str(), r.vendor, r.product),
            ("1-2", 0x046d, 0xc52b)
        );
        assert_eq!(r.name, "USB Receiver");
        assert_eq!(
            r.interfaces,
            vec![Interface {
                class: 3,
                subclass: 1,
                protocol: 1
            }]
        );
        assert_eq!(found[1].interfaces.len(), 1);
        assert!(found[2].interfaces.is_empty());
    }
}
