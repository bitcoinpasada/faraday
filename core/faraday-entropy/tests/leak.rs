//! The wipe of faraday-entropy's secret types, under the leak allocator (07 §6.2, F336).
#![allow(
    clippy::disallowed_methods,
    reason = "a leak test copies the secret it plants, to name the form it looks for"
)]

use faraday_crypto::sha256;
use faraday_entropy::{
    BookletChar, CameraNoise, CardDraws, CoinFlips, DeviceRandom, DiceRolls, Mixed, PointerKeys,
    RawHex, SeedXor, Strength,
};
use faraday_leak_scan::Leak;

#[global_allocator]
static LEAK: Leak = Leak::new();

const KEY: [u8; 32] = *b"entropy-test-secret-0123456789ab";

/// Invariant: a `RawEntropy` wipes the entropy bytes it held when it drops.
/// Regression: `RawEntropy`'s `Drop` stopped zeroizing, so entropy that became a seed stayed in its freed block.
/// Owner: domain
#[test]
fn dropped_raw_entropy_is_wiped() {
    let held = sha256(&KEY);
    assert!(Leak::wiped(&held, || {
        let mut device = DeviceRandom::new();
        device.set(&KEY);
        device.entropy(Strength::Bits256).expect("entropy")
    }));
}

/// Invariant: a `DeviceRandom` wipes the 32 bytes the device gave when it drops.
/// Regression: `DeviceRandom`'s `Drop` stopped zeroizing, so the device's random bytes stayed in their block.
/// Owner: domain
#[test]
fn dropped_device_random_is_wiped() {
    assert!(Leak::wiped(&KEY, || {
        let mut device = DeviceRandom::new();
        device.set(&KEY);
        device
    }));
}

/// Invariant: a `SeedXor` wipes the running XOR of the parts it was given when it drops.
/// Regression: `SeedXor`'s `Drop` stopped zeroizing, so the accumulated seed stayed in its block.
/// Owner: domain
#[test]
fn dropped_seed_xor_is_wiped() {
    assert!(Leak::wiped(&KEY, || {
        let mut xor = SeedXor::new();
        xor.push(&KEY).expect("a part");
        xor
    }));
}

/// Invariant: a `RawHex` wipes the digits typed into it when it drops.
/// Regression: `RawHex`'s `Drop` stopped zeroizing, so typed hex entropy stayed in its block.
/// Owner: domain
#[test]
fn dropped_raw_hex_is_wiped() {
    let typed = "9f3a7c51d2e8b406";
    assert!(Leak::wiped(typed.as_bytes(), || {
        let mut hex = RawHex::new();
        for c in typed.chars() {
            assert!(hex.push(c));
        }
        hex
    }));
}

/// Invariant: a `CardDraws` wipes the card indices drawn into it when it drops.
/// Regression: `CardDraws`'s `Drop` stopped zeroizing, so the drawn cards stayed in their block.
/// Owner: domain
#[test]
fn dropped_card_draws_are_wiped() {
    let cards = [17u8, 3, 44, 29, 8, 51, 22, 35, 12, 40];
    assert!(Leak::wiped(&cards, || {
        let mut draws = CardDraws::new();
        for c in cards {
            assert!(draws.push(c));
        }
        draws
    }));
}

/// Invariant: a `DiceRolls` wipes the rolls entered into it when it drops.
/// Regression: `DiceRolls`'s `Drop` stopped zeroizing, so the entered dice stayed in their block.
/// Owner: domain
#[test]
fn dropped_dice_rolls_are_wiped() {
    let rolls = [3u8, 1, 6, 2, 5, 4, 4, 2, 6, 1, 5, 3];
    assert!(Leak::wiped(&rolls, || {
        let mut dice = DiceRolls::new();
        for r in rolls {
            assert!(dice.push(r));
        }
        dice
    }));
}

/// Invariant: a `BookletChar` wipes the rolls of the character in progress when it drops.
/// Regression: `BookletChar`'s `Drop` stopped zeroizing, so the booklet's rolls stayed in their block.
/// Owner: domain
#[test]
fn dropped_booklet_char_is_wiped() {
    let rolls = [4u8, 1, 6, 2, 5, 3, 3, 6, 1, 2];
    assert!(Leak::wiped(&rolls, || {
        let mut ch = BookletChar::new();
        for r in rolls {
            ch.push(r).expect("a face");
        }
        ch
    }));
}

/// Invariant: a `CoinFlips` wipes the flips entered into it when it drops.
/// Regression: `CoinFlips`'s `Drop` stopped zeroizing, so the entered flips stayed in their block.
/// Owner: domain
#[test]
fn dropped_coin_flips_are_wiped() {
    let flips = [1u8, 1, 0, 1, 0, 0, 1, 1, 1, 0, 1, 0, 0, 0, 1, 0];
    assert!(Leak::wiped(&flips, || {
        let mut coins = CoinFlips::new();
        for f in flips {
            assert!(coins.push(f == 1));
        }
        coins
    }));
}

/// Invariant: a `Mixed` wipes the commitments it was given when it drops.
/// Regression: `Mixed`'s `Drop` stopped zeroizing, so the mixed sources' commitments stayed in their block.
/// Owner: domain
#[test]
fn dropped_mixed_is_wiped() {
    assert!(Leak::wiped(&KEY, || {
        let mut mix = Mixed::new();
        assert!(mix.push(KEY));
        mix
    }));
}

/// Invariant: a `CameraNoise` wipes the frame digests it holds when it drops.
/// Regression: `CameraNoise`'s `Drop` stopped zeroizing, so the camera frames' digests stayed in their block.
/// Owner: domain
#[test]
fn dropped_camera_noise_is_wiped() {
    let frame: Vec<u8> = (0..4096u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    let digest = sha256(&frame);
    assert!(Leak::wiped(&digest, || {
        let mut noise = CameraNoise::new();
        let (_, taken) = noise.push(&frame);
        assert!(taken, "the frame is usable");
        noise
    }));
}

/// Invariant: a `PointerKeys` wipes the pointer and key records it holds when it drops.
/// Regression: `PointerKeys`'s `Drop` stopped zeroizing, so the recorded pointer moves stayed in their block.
/// Owner: domain
#[test]
fn dropped_pointer_keys_are_wiped() {
    let ms: u64 = 0x0102_0304_0506_0708;
    let mut record = vec![b'P', 0, 0, 0, 0];
    record.extend_from_slice(&ms.to_be_bytes());
    record.extend_from_slice(&[0x12, 0x34, 0x56, 0x78]);
    assert!(Leak::wiped(&record, || {
        let mut keys = PointerKeys::new();
        keys.pointer(0x1234, 0x5678, ms);
        keys
    }));
}
