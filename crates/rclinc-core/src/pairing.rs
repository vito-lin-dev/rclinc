//! Pairing with a one-time code.
//!
//! The member (the *sponsor*) shows a code, the *newcomer* enters it, and
//! SPAKE2 turns it into a shared key without revealing anything about it. Both
//! sides then prove that they got the same key:
//!
//! ```text
//! newcomer                              sponsor
//!    | ------------ Start -------------->  | takes the code away
//!    | <----------- Reply ---------------  | proves that it knows the code
//!    | ------------ Confirm ------------>  | adds the newcomer to the group
//!    | <----------- Welcome -------------  |
//! ```
//!
//! The ids of both devices, as established by the connection, enter the key.
//! Somebody in the middle, relaying between two connections, therefore ends up
//! with two different keys.
//!
//! Every run lets the other side test one guess. The sponsor gives its code
//! away with the first `Start`, so whatever happens next, there is no second
//! guess. Time and random numbers are passed in.

use std::{fmt, str::FromStr, time::Duration, time::Instant};

use hmac::{Hmac, KeyInit, Mac};
use rand_core::CryptoRngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use spake2::{Ed25519Group, Identity, Password, Spake2};
use thiserror::Error;
use zeroize::Zeroizing;

use crate::{DeviceId, DeviceName};

/// ALPN of the pairing protocol, the only one open to strangers.
pub const PAIR_ALPN: &[u8] = b"rclinc/pair/1";

/// How long a code can be used.
pub const PAIRING_WINDOW: Duration = Duration::from_secs(5 * 60);

/// Largest payload of a pairing frame.
pub const MAX_PAIRING_FRAME_BYTES: usize = 512;

const CODES: u32 = 1_000_000;

/// Proof of knowing the shared key.
pub type Confirmation = [u8; 32];

/// The six digits a user carries from one device to the other.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct PairingCode(u32);

impl PairingCode {
    /// Picks a code; all of them are equally likely.
    pub fn generate(rng: &mut impl CryptoRngCore) -> Self {
        // The numbers above the largest multiple of CODES would favour some.
        let limit = u32::MAX - u32::MAX % CODES;
        loop {
            let number = rng.next_u32();
            if number < limit {
                return Self(number % CODES);
            }
        }
    }

    fn password(&self) -> Password {
        Password::new(self.to_string())
    }
}

impl fmt::Display for PairingCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:06}", self.0)
    }
}

/// Does not show the code.
impl fmt::Debug for PairingCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PairingCode(..)")
    }
}

/// The text is not a pairing code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a pairing code consists of six digits")]
pub struct ParsePairingCodeError;

impl TryFrom<u32> for PairingCode {
    type Error = ParsePairingCodeError;

    fn try_from(number: u32) -> Result<Self, Self::Error> {
        if number < CODES {
            Ok(Self(number))
        } else {
            Err(ParsePairingCodeError)
        }
    }
}

impl From<PairingCode> for u32 {
    fn from(code: PairingCode) -> Self {
        code.0
    }
}

impl FromStr for PairingCode {
    type Err = ParsePairingCodeError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text.len() != 6 || !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(ParsePairingCodeError);
        }
        text.parse().map(Self).map_err(|_| ParsePairingCodeError)
    }
}

/// Why pairing did not work out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PairingError {
    /// The keys differ.
    #[error("the code was wrong, or somebody interfered with the connection")]
    WrongCode,
    /// The other side sent something else than expected.
    #[error("the other device does not follow the pairing protocol")]
    Malformed,
    /// The connection broke or the other side fell silent.
    #[error("the connection ended too early")]
    Interrupted,
    /// The code was right, but the sponsor cannot add the device.
    #[error("the group does not accept the device; it may have been revoked")]
    Refused,
    /// The window closed in the meantime.
    #[error("the pairing window has closed")]
    WindowClosed,
}

/// Everything that travels over a pairing connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PairingMessage {
    /// The newcomer begins.
    Start {
        /// Its SPAKE2 message.
        pake: Vec<u8>,
    },
    /// The sponsor answers.
    Reply {
        /// Its SPAKE2 message.
        pake: Vec<u8>,
        /// Its proof.
        confirmation: Confirmation,
    },
    /// The newcomer proves itself.
    Confirm {
        /// Its proof.
        confirmation: Confirmation,
        /// How it wants to be called.
        name: DeviceName,
    },
    /// The newcomer is a member now and can join through the sponsor.
    Welcome,
}

/// What both sides have to agree on.
struct Session {
    sponsor: DeviceId,
    newcomer: DeviceId,
    sponsor_pake: Vec<u8>,
    newcomer_pake: Vec<u8>,
    key: Zeroizing<Vec<u8>>,
}

#[derive(Debug, Clone, Copy)]
enum Role {
    Sponsor,
    Newcomer,
}

impl Session {
    fn mac(&self, role: Role) -> Result<Hmac<Sha256>, PairingError> {
        let mut mac =
            Hmac::<Sha256>::new_from_slice(&self.key).map_err(|_| PairingError::Malformed)?;
        mac.update(match role {
            Role::Sponsor => b"rclinc/pair/1 confirm sponsor ",
            Role::Newcomer => b"rclinc/pair/1 confirm newcomer",
        });
        // Everything has a fixed length: SPAKE2 refuses any other message.
        mac.update(self.sponsor.as_bytes());
        mac.update(self.newcomer.as_bytes());
        mac.update(&self.sponsor_pake);
        mac.update(&self.newcomer_pake);
        Ok(mac)
    }

    fn confirmation(&self, role: Role) -> Result<Confirmation, PairingError> {
        Ok(self.mac(role)?.finalize().into_bytes().into())
    }

    /// Takes the same time no matter where a wrong proof differs.
    fn verify(&self, role: Role, proof: &Confirmation) -> Result<(), PairingError> {
        self.mac(role)?
            .verify_slice(proof)
            .map_err(|_| PairingError::WrongCode)
    }
}

fn identity(role: Role, device: &DeviceId) -> Identity {
    let label: &[u8] = match role {
        Role::Sponsor => b"rclinc sponsor ",
        Role::Newcomer => b"rclinc newcomer ",
    };
    Identity::new(&[label, device.as_bytes()].concat())
}

/// The side that enters the code.
pub struct Newcomer {
    spake: Spake2<Ed25519Group>,
    pake: Vec<u8>,
    local: DeviceId,
    sponsor: DeviceId,
}

impl Newcomer {
    /// Begins pairing with `sponsor`, the id of which has to come from the
    /// connection. Returns the SPAKE2 message to send.
    pub fn start(
        code: &PairingCode,
        local: DeviceId,
        sponsor: DeviceId,
        rng: &mut impl CryptoRngCore,
    ) -> (Self, Vec<u8>) {
        let (spake, pake) = Spake2::start_b_with_rng(
            &code.password(),
            &identity(Role::Sponsor, &sponsor),
            &identity(Role::Newcomer, &local),
            rng,
        );
        let newcomer = Self {
            spake,
            pake: pake.clone(),
            local,
            sponsor,
        };
        (newcomer, pake)
    }

    /// Checks the sponsor's answer. Returns our own proof.
    pub fn verify(
        self,
        pake: Vec<u8>,
        confirmation: &Confirmation,
    ) -> Result<Confirmation, PairingError> {
        let key = self.spake.finish(&pake);
        let session = Session {
            sponsor: self.sponsor,
            newcomer: self.local,
            sponsor_pake: pake,
            newcomer_pake: self.pake,
            key: Zeroizing::new(key.map_err(|_| PairingError::Malformed)?),
        };
        session.verify(Role::Sponsor, confirmation)?;
        session.confirmation(Role::Newcomer)
    }
}

/// The time during which a sponsor accepts one newcomer. Closed until the user
/// asks for a code.
#[derive(Default)]
pub struct PairingWindow {
    state: State,
}

#[derive(Default)]
enum State {
    #[default]
    Closed,
    /// Waiting for a connection.
    Open {
        code: PairingCode,
        closes_at: Instant,
    },
    /// A connection has the window for itself but did not use the code yet.
    Claimed {
        code: PairingCode,
        closes_at: Instant,
        peer: DeviceId,
    },
    /// The code is gone; the proof of the newcomer is missing.
    Exchanging {
        closes_at: Instant,
        session: Session,
    },
}

impl PairingWindow {
    /// Opens the window for `code`. A window that was open before is replaced
    /// together with its code.
    pub fn open(&mut self, code: PairingCode, now: Instant) {
        self.state = State::Open {
            code,
            closes_at: now + PAIRING_WINDOW,
        };
    }

    /// Closes the window. The code is void.
    pub fn close(&mut self) {
        self.state = State::Closed;
    }

    fn close_if_expired(&mut self, now: Instant) {
        let closes_at = match &self.state {
            State::Closed => return,
            State::Open { closes_at, .. }
            | State::Claimed { closes_at, .. }
            | State::Exchanging { closes_at, .. } => *closes_at,
        };
        if now >= closes_at {
            self.close();
        }
    }

    /// Whether the window is open or in use.
    pub fn is_active(&mut self, now: Instant) -> bool {
        self.close_if_expired(now);
        !matches!(self.state, State::Closed)
    }

    /// Whether a new connection may claim the window.
    pub fn is_available(&mut self, now: Instant) -> bool {
        self.close_if_expired(now);
        matches!(self.state, State::Open { .. })
    }

    /// Reserves the window for the connection with `peer`. Fails if the window
    /// is closed or somebody else is using it.
    pub fn claim(&mut self, peer: DeviceId, now: Instant) -> Result<(), PairingError> {
        self.close_if_expired(now);
        match std::mem::take(&mut self.state) {
            State::Open { code, closes_at } => {
                self.state = State::Claimed {
                    code,
                    closes_at,
                    peer,
                };
                Ok(())
            }
            other => {
                self.state = other;
                Err(PairingError::WindowClosed)
            }
        }
    }

    /// The connection with `peer` is over. If it did not use the code, the
    /// window is available again; otherwise it closes.
    pub fn release(&mut self, peer: DeviceId) {
        self.state = match std::mem::take(&mut self.state) {
            State::Claimed {
                code,
                closes_at,
                peer: claimed_by,
            } if claimed_by == peer => State::Open { code, closes_at },
            State::Exchanging { session, .. } if session.newcomer == peer => State::Closed,
            other => other,
        };
    }

    /// Answers the newcomer's first message. Uses up the code, whatever comes
    /// of it. Returns our SPAKE2 message and our proof.
    pub fn answer(
        &mut self,
        local: DeviceId,
        peer: DeviceId,
        pake: Vec<u8>,
        now: Instant,
        rng: &mut impl CryptoRngCore,
    ) -> Result<(Vec<u8>, Confirmation), PairingError> {
        self.close_if_expired(now);
        let (code, closes_at) = match std::mem::take(&mut self.state) {
            State::Claimed {
                code,
                closes_at,
                peer: claimed_by,
            } if claimed_by == peer => (code, closes_at),
            other => {
                self.state = other;
                return Err(PairingError::WindowClosed);
            }
        };
        let (spake, sponsor_pake) = Spake2::<Ed25519Group>::start_a_with_rng(
            &code.password(),
            &identity(Role::Sponsor, &local),
            &identity(Role::Newcomer, &peer),
            rng,
        );
        let key = spake.finish(&pake).map_err(|_| PairingError::Malformed)?;
        let session = Session {
            sponsor: local,
            newcomer: peer,
            sponsor_pake: sponsor_pake.clone(),
            newcomer_pake: pake,
            key: Zeroizing::new(key),
        };
        let confirmation = session.confirmation(Role::Sponsor)?;
        self.state = State::Exchanging { closes_at, session };
        Ok((sponsor_pake, confirmation))
    }

    /// Checks the newcomer's proof. Closes the window, whatever comes of it.
    pub fn confirm(
        &mut self,
        peer: DeviceId,
        confirmation: &Confirmation,
        now: Instant,
    ) -> Result<(), PairingError> {
        self.close_if_expired(now);
        match std::mem::take(&mut self.state) {
            State::Exchanging { session, .. } if session.newcomer == peer => {
                session.verify(Role::Newcomer, confirmation)
            }
            other => {
                self.state = other;
                Err(PairingError::WindowClosed)
            }
        }
    }
}

/// Shows neither the code nor the key.
impl fmt::Debug for PairingWindow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.state {
            State::Closed => "PairingWindow(closed)",
            State::Open { .. } => "PairingWindow(open)",
            State::Claimed { .. } => "PairingWindow(claimed)",
            State::Exchanging { .. } => "PairingWindow(exchanging)",
        })
    }
}

#[cfg(test)]
mod tests {
    use rand_core::OsRng;

    use super::*;

    const SPONSOR: DeviceId = DeviceId::from_bytes([1; 32]);
    const NEWCOMER: DeviceId = DeviceId::from_bytes([2; 32]);
    const OTHER: DeviceId = DeviceId::from_bytes([3; 32]);

    fn code(number: u32) -> PairingCode {
        PairingCode::try_from(number).unwrap()
    }

    fn open_window(now: Instant) -> PairingWindow {
        let mut window = PairingWindow::default();
        window.open(code(123_456), now);
        window
    }

    /// Runs the protocol up to the newcomer's proof.
    fn exchange(
        window: &mut PairingWindow,
        entered: &PairingCode,
        now: Instant,
    ) -> Result<Confirmation, PairingError> {
        window.claim(NEWCOMER, now)?;
        let (newcomer, start) = Newcomer::start(entered, NEWCOMER, SPONSOR, &mut OsRng);
        let (pake, proof) = window.answer(SPONSOR, NEWCOMER, start, now, &mut OsRng)?;
        newcomer.verify(pake, &proof)
    }

    /// Nothing at all may be possible.
    fn assert_closed(window: &mut PairingWindow, now: Instant) {
        assert!(!window.is_active(now));
        assert!(!window.is_available(now));
        let refused = Err(PairingError::WindowClosed);
        assert_eq!(window.claim(NEWCOMER, now), refused);
        let (_, start) = Newcomer::start(&code(123_456), NEWCOMER, SPONSOR, &mut OsRng);
        let answer = window.answer(SPONSOR, NEWCOMER, start, now, &mut OsRng);
        assert_eq!(answer.err(), Some(PairingError::WindowClosed));
        assert_eq!(window.confirm(NEWCOMER, &[0; 32], now), refused);
    }

    #[test]
    fn the_right_code_pairs() {
        let now = Instant::now();
        let mut window = open_window(now);
        let proof = exchange(&mut window, &code(123_456), now).unwrap();
        assert_eq!(window.confirm(NEWCOMER, &proof, now), Ok(()));
    }

    #[test]
    fn invariant_s9_closed_window_refuses_everything() {
        let now = Instant::now();
        assert_closed(&mut PairingWindow::default(), now);
        let mut window = open_window(now);
        window.close();
        assert_closed(&mut window, now);
    }

    #[test]
    fn invariant_s9_window_closes_after_five_minutes() {
        let start = Instant::now();
        let end = start + Duration::from_secs(300);
        let mut window = open_window(start);
        assert!(window.is_available(end - Duration::from_millis(1)));
        assert_closed(&mut window, end);

        // Not even a pairing that began in time may finish late.
        let mut window = open_window(start);
        let proof = exchange(&mut window, &code(123_456), start).unwrap();
        let late = window.confirm(NEWCOMER, &proof, end);
        assert_eq!(late, Err(PairingError::WindowClosed));
        assert_closed(&mut window, start);
    }

    #[test]
    fn invariant_s9_code_is_void_after_success() {
        let now = Instant::now();
        let mut window = open_window(now);
        let proof = exchange(&mut window, &code(123_456), now).unwrap();
        window.confirm(NEWCOMER, &proof, now).unwrap();
        assert_closed(&mut window, now);
    }

    #[test]
    fn invariant_s9_code_is_void_after_one_wrong_guess() {
        let now = Instant::now();
        // The newcomer notices and hangs up.
        let mut window = open_window(now);
        let result = exchange(&mut window, &code(123_457), now);
        assert_eq!(result, Err(PairingError::WrongCode));
        window.release(NEWCOMER);
        assert_closed(&mut window, now);

        // The newcomer sends something anyway.
        let mut window = open_window(now);
        exchange(&mut window, &code(123_457), now).unwrap_err();
        let result = window.confirm(NEWCOMER, &[7; 32], now);
        assert_eq!(result, Err(PairingError::WrongCode));
        assert_closed(&mut window, now);

        // The first message is nonsense.
        let mut window = open_window(now);
        window.claim(NEWCOMER, now).unwrap();
        let answer = window.answer(SPONSOR, NEWCOMER, vec![0; 5], now, &mut OsRng);
        assert_eq!(answer.err(), Some(PairingError::Malformed));
        assert_closed(&mut window, now);
    }

    #[test]
    fn only_one_connection_can_use_the_window() {
        let now = Instant::now();
        let mut window = open_window(now);
        window.claim(OTHER, now).unwrap();
        assert!(window.claim(NEWCOMER, now).is_err());
        let (_, start) = Newcomer::start(&code(123_456), NEWCOMER, SPONSOR, &mut OsRng);
        let answer = window.answer(SPONSOR, NEWCOMER, start, now, &mut OsRng);
        assert!(answer.is_err());
        // Somebody who only connected does not spoil the code.
        window.release(NEWCOMER);
        assert!(!window.is_available(now));
        window.release(OTHER);
        exchange(&mut window, &code(123_456), now).unwrap();
    }

    #[test]
    fn device_ids_must_match_those_of_the_connection() {
        let now = Instant::now();
        for (local, sponsor) in [(OTHER, SPONSOR), (NEWCOMER, OTHER)] {
            let mut window = open_window(now);
            window.claim(NEWCOMER, now).unwrap();
            // Right code, but one side believes in a different peer.
            let (newcomer, start) = Newcomer::start(&code(123_456), local, sponsor, &mut OsRng);
            let (pake, proof) = window
                .answer(SPONSOR, NEWCOMER, start, now, &mut OsRng)
                .unwrap();
            let result = newcomer.verify(pake, &proof);
            assert_eq!(result, Err(PairingError::WrongCode));
        }
    }

    #[test]
    fn a_proof_cannot_be_sent_back() {
        let now = Instant::now();
        let mut window = open_window(now);
        window.claim(NEWCOMER, now).unwrap();
        let (_, start) = Newcomer::start(&code(1), NEWCOMER, SPONSOR, &mut OsRng);
        let (_, proof) = window
            .answer(SPONSOR, NEWCOMER, start, now, &mut OsRng)
            .unwrap();
        let result = window.confirm(NEWCOMER, &proof, now);
        assert_eq!(result, Err(PairingError::WrongCode));
    }

    #[test]
    fn codes_have_six_digits_and_stay_out_of_debug_output() {
        assert_eq!(code(42).to_string(), "000042");
        assert_eq!("000042".parse(), Ok(code(42)));
        for text in ["42", "1234567", "12345a", "+12345", " 12345", ""] {
            assert_eq!(text.parse::<PairingCode>(), Err(ParsePairingCodeError));
        }
        assert!(PairingCode::try_from(1_000_000).is_err());
        let generated = PairingCode::generate(&mut OsRng);
        assert_eq!(generated.to_string().parse(), Ok(generated));

        assert!(!format!("{:?}", code(123_456)).contains("123456"));
        let window = open_window(Instant::now());
        assert!(!format!("{window:?}").contains("123456"));
    }
}
