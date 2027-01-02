//! What a phone asks its user before the app may do it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    Action, Model,
    text::{Text, Trouble},
    view::{Block, Item},
};

/// Something that needs the consent of the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permit {
    /// Talking to devices in the same network.
    LocalNetwork,
    /// Using the camera, only to scan a QR code.
    Camera,
}

/// What the user has said about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grant {
    /// Yes.
    Given,
    /// Nothing so far, or no, but the system would ask again.
    Open,
    /// No, and the system does not ask any more.
    Refused,
}

/// How things are with the phone.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Phone {
    /// What the user has said. Without an entry, this version of the system asks nobody.
    pub permits: BTreeMap<Permit, Grant>,
}

impl Model {
    /// What is missing, if the user has not agreed.
    pub(crate) fn missing(&self, permit: Permit) -> Option<Trouble> {
        match (permit, self.phone.permits.get(&permit)?) {
            (_, Grant::Given) | (Permit::Camera, _) => None,
            (Permit::LocalNetwork, Grant::Open) => Some(Trouble::LocalNetworkOpen),
            (Permit::LocalNetwork, Grant::Refused) => Some(Trouble::LocalNetworkRefused),
        }
    }

    /// Explains what the system is going to ask, before it does. Devices can also meet over the
    /// internet, so nobody has to agree.
    pub(crate) fn about_local_network(&self, blocks: &mut Vec<Block>) {
        if let Some(trouble) = self.missing(Permit::LocalNetwork) {
            blocks.push(self.problem_block(&trouble.into()));
        }
    }

    /// What helps with a finding of the check, if that is for the user to allow.
    pub(crate) fn with_permit(&self, kind: &str, item: Item) -> Item {
        let trouble = match kind {
            "local_network" => self.missing(Permit::LocalNetwork),
            "camera" => match self.phone.permits.get(&Permit::Camera) {
                Some(Grant::Refused) => Some(Trouble::CameraRefused),
                _ => None,
            },
            _ => None,
        };
        match trouble {
            Some(trouble) => self.with_problem(&trouble.into(), item),
            None => item,
        }
    }

    /// The buttons of those problems that only a phone has.
    pub(crate) fn phone_remedy(trouble: Trouble) -> Option<Vec<(Text, Action)>> {
        Some(vec![match trouble {
            Trouble::KeyLost => (Text::StartOver, Action::AskStartOver),
            Trouble::LocalNetworkOpen => (Text::Allow, Action::Allow(Permit::LocalNetwork)),
            Trouble::LocalNetworkRefused | Trouble::CameraRefused => {
                (Text::OpenSystem, Action::OpenSystem)
            }
            Trouble::CameraOpen
            | Trouble::CameraFailed
            | Trouble::ScanForeign
            | Trouble::ScanNewer
            | Trouble::ScanDamaged
            | Trouble::ScanOwn => (Text::ScanAgain, Action::Scan),
            _ => return None,
        }])
    }
}
