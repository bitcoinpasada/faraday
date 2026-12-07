//! The devices family's value types (02 §3.6).

/// One interface of a USB device: `bInterfaceClass`, `bInterfaceSubClass` and
/// `bInterfaceProtocol`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Interface {
    /// The class: 3 HID, 8 mass storage.
    pub class: u8,
    /// The subclass: 1 for a HID boot device.
    pub subclass: u8,
    /// The interface's protocol.
    pub protocol: u8,
}

/// A USB device as `/sys/bus/usb/devices` holds it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UsbDevice {
    /// The port the device sits on.
    pub port: faraday_text::Text,
    /// The vendor id.
    pub vendor: u16,
    /// The product id.
    pub product: u16,
    /// The manufacturer string.
    pub manufacturer: faraday_text::Text,
    /// The product string.
    pub name: faraday_text::Text,
    /// The device's interfaces.
    pub interfaces: alloc::vec::Vec<Interface>,
}

/// The adapter's number for an input device it holds back until the person lets it in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InputId(pub u32);

/// A screen's EDID, the first 128 bytes as read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edid(pub [u8; 128]);
