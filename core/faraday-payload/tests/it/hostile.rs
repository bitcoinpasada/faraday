//! The hostile-input sweep of the image list's reader.

use faraday_payload::ImageList;

/// Invariant: No damaged copy of an image list makes its reader panic or hang.
/// Regression: The header is cut at the length of its first words before they are known to be there.
/// Owner: domain
#[test]
fn hostile_image_list() {
    let list = crate::images::list();
    faraday_test_support::sweep("image_list", &[list.as_bytes()], |bytes| {
        if let Ok(list) = ImageList::parse(bytes) {
            let _ = list.classify("faraday-pi-0.2.1.img.xz");
        }
    });
}
