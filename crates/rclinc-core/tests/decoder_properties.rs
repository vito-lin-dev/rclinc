//! Hostile input must produce errors, never panics.

use std::time::Instant;

use proptest::prelude::*;
use rand_core::OsRng;
use rclinc_core::{
    ClipText, DeviceId, DeviceKey, Item, LamportTs, Message, Newcomer, PairingCode, PairingMessage,
    PairingWindow,
    codec::{HEADER_BYTES, MAX_FRAME_BYTES, decode_payload, payload_length},
};

proptest! {
    #[test]
    fn invariant_s7_decoder_survives_arbitrary_bytes(
        payload in prop::collection::vec(any::<u8>(), 0..2048), header in any::<[u8; 4]>(),
    ) {
        let _ = Message::from_payload(&payload);
        let _ = decode_payload::<PairingMessage>(&payload);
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

    /// Pairing is open to strangers, so its messages get the same treatment.
    /// The first byte is often the right one to reach the point decoding.
    #[test]
    fn invariant_s7_pairing_survives_arbitrary_messages(
        side in prop::sample::select(vec![b'A', b'B', b'S']),
        point in prop::collection::vec(any::<u8>(), 0..40), proof in any::<[u8; 32]>(),
    ) {
        let (local, peer) = (DeviceId::from_bytes([1; 32]), DeviceId::from_bytes([2; 32]));
        let code: PairingCode = "123456".parse().unwrap();
        let mut pake = vec![side];
        pake.extend(point);

        let now = Instant::now();
        let mut window = PairingWindow::default();
        window.open(code.clone(), now);
        window.claim(peer, now).unwrap();
        let _ = window.answer(local, peer, pake.clone(), now, &mut OsRng);
        prop_assert!(window.confirm(peer, &proof, now).is_err());
        prop_assert!(!window.is_active(now));

        let (newcomer, _) = Newcomer::start(&code, peer, local, &mut OsRng);
        prop_assert!(newcomer.verify(pake, &proof).is_err());
    }
}
