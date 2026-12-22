//! The sweep of what a screen says of itself (`docs/spec/07-tests.md` §7.4).

use faraday_paper::edid;

/// Invariant: No damaged copy of a screen's EDID, nor of the boot parameters that hold one, makes a reader of it panic or hang.
/// Regression: A block count or a data block's length read from the EDID indexes past its end.
/// Owner: domain
///
/// The television's EDID has an extension with a video block and an HDMI block, so the damage
/// reaches the walk over them.
#[test]
fn hostile_edid() {
    let boot_params = include_bytes!("../../../../fuzz/faraday/corpus/edid/boot-params.bin");
    // The same extension said to be full, its last block longer than what is left of it.
    let mut full = crate::edid::TELEVISION.to_vec();
    let blocks_end = usize::from(full[128 + 2]);
    full[128 + 2] = 127;
    full[128 + blocks_end..].fill(0);
    full[128 + 126] = 0x5f;
    faraday_test_support::sweep(
        "edid",
        &[
            crate::edid::TELEVISION,
            &full,
            // To the end of the EDID in them; no reader looks past it.
            &boot_params[..0x140 + 128],
        ],
        |data| {
            for edid in [Some(data), edid::from_boot_params(data)]
                .into_iter()
                .flatten()
            {
                let _ = edid::display(edid);
                let _ = edid::edid_name(edid);
                let _ = (edid::tv_maker(edid), edid::hdmi_or_dvi(edid));
                if let Some(size) = edid::size(edid) {
                    let _ = (size.dpi(), size.diagonal_tenth_mm());
                }
            }
        },
    );
}
