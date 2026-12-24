//! Hostile input must produce errors, never panics.

use proptest::prelude::*;
use rclinc_core::{
    ClipText, DeviceKey, Item, LamportTs, Message,
    codec::{HEADER_BYTES, MAX_FRAME_BYTES, payload_length},
};

proptest! {
    #[test]
    fn invariant_s7_decoder_survives_arbitrary_bytes(
        payload in prop::collection::vec(any::<u8>(), 0..2048), header in any::<[u8; 4]>(),
    ) {
        let _ = Message::from_payload(&payload);
        let _ = payload_length(header, MAX_FRAME_BYTES);
    }

    /// Starting from a valid message gets the decoder much further than noise.
    #[test]
    fn invariant_s7_decoder_survives_damaged_messages(
        text in ".{0,64}", cut in any::<prop::sample::Index>(),
        position in any::<prop::sample::Index>(), value in any::<u8>(),
    ) {
        let device = DeviceKey::from_bytes(&[1; 32]).id();
        let item = Item::new(LamportTs { counter: 1, device }, ClipText::new(text));
        let frame = Message::HistoryItems(vec![item.clone(), item]).to_frame().unwrap();
        let mut payload = frame[HEADER_BYTES..].to_vec();
        let cut = cut.index(payload.len());
        prop_assert!(Message::from_payload(&payload[..cut]).is_err());

        let position = position.index(payload.len());
        payload[position] = value;
        let _ = Message::from_payload(&payload);
    }
}
