//! Seeded dice (ADR 0013): ChaCha20 as the generator, our own mapping from its words to faces.
//! A throw is a function of the seed and the roll number and nothing else, so the dice cannot
//! depend on the bets, and any throw can be read without the ones before it. Nothing here is
//! random: the caller chooses the seed.
//!
//! - **Key:** the seed text, 1 to 32 printable ASCII characters, padded with zero bytes to 32.
//! - **Stream:** the roll number, the first throw being 0. The block counter starts at 0.
//! - **Words:** the keystream read as little-endian 32-bit words, in order.
//! - **Faces:** a word at or above 4294967292 (the largest multiple of 6 that fits) is passed
//!   over; otherwise the face is `word % 6 + 1`. The first face is die 1, the next die 2.

use chacha20::ChaCha20Rng;
use chacha20::rand_core::{Rng, SeedableRng};

use crate::model::Refusal;

const KEY_BYTES: usize = 32;
/// Words below this split evenly into six faces.
const LIMIT: u32 = (u32::MAX / 6) * 6;

/// The throw at `roll_number` under `seed`.
pub fn throw(seed: &str, roll_number: u32) -> Result<(i64, i64), Refusal> {
    let mut rng = generator(key_of(seed)?, roll_number);
    let mut words = std::iter::repeat_with(move || rng.next_u32()).filter_map(face_of);
    match (words.next(), words.next()) {
        (Some(die1), Some(die2)) => Ok((die1, die2)),
        _ => Err(Refusal::malformed("the dice generator stopped")),
    }
}

fn key_of(seed: &str) -> Result<[u8; KEY_BYTES], Refusal> {
    let printable = seed.bytes().all(|b| (b' '..=b'~').contains(&b));
    if seed.is_empty() || seed.len() > KEY_BYTES || !printable {
        return Err(Refusal::malformed(
            "a seed is 1 to 32 printable ASCII characters",
        ));
    }
    let mut key = [0; KEY_BYTES];
    for (slot, byte) in key.iter_mut().zip(seed.bytes()) {
        *slot = byte;
    }
    Ok(key)
}

fn generator(key: [u8; KEY_BYTES], roll_number: u32) -> ChaCha20Rng {
    let mut rng = ChaCha20Rng::from_seed(key);
    rng.set_stream(u64::from(roll_number));
    rng
}

fn face_of(word: u32) -> Option<i64> {
    (word < LIMIT).then(|| i64::from(word % 6) + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 8439 appendix A.1, test vector 1: an all-zero key and nonce, counter 0. It shows the
    /// generator is the ChaCha20 it is named as, with the stream in the nonce.
    #[test]
    fn the_generator_is_chacha20() {
        let mut rng = generator([0; KEY_BYTES], 0);
        let words = [rng.next_u32(), rng.next_u32(), rng.next_u32()];
        assert_eq!(
            words.map(u32::to_le_bytes),
            [
                [0x76, 0xb8, 0xe0, 0xad],
                [0xa0, 0xf1, 0x3d, 0x90],
                [0x40, 0x5d, 0x6a, 0xe5],
            ]
        );
    }

    #[test]
    fn words_map_to_faces_without_bias() {
        assert_eq!(LIMIT, 4_294_967_292);
        assert_eq!(face_of(0), Some(1));
        assert_eq!(face_of(5), Some(6));
        assert_eq!(face_of(LIMIT - 1), Some(6));
        assert_eq!(face_of(LIMIT), None);
        assert_eq!(face_of(u32::MAX), None);
    }

    #[test]
    fn a_seed_outside_the_rule_is_refused() {
        for seed in ["", "a\u{0}", "é", "a\nb", &"x".repeat(33)] {
            assert!(throw(seed, 0).is_err(), "{seed:?}");
        }
        assert!(throw(&"x".repeat(32), u32::MAX).is_ok());
    }
}
