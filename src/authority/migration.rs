// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::fmt;

/// An authority's refusal to migrate its information on a record
/// ([`LicensingAuthority::migrate_information`]). The kind says what the host
/// advises; the message, in the authority's words (the key at fault, say),
/// is what it shows with that advice.
///
/// Not exhaustive, so that a kind of refusal with advice of its own can be
/// added without breaking a host. A record that needs the pilot's decision
/// is refused as [`NeedsAnswer`](MigrationRefused::NeedsAnswer), the kind
/// whose advice is to add the answer.
///
/// [`LicensingAuthority::migrate_information`]: crate::authority::LicensingAuthority::migrate_information
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum MigrationRefused {
    /// The information is of a newer version than the rules write: it was
    /// saved by a newer app. The host says to update this app.
    Newer(String),
    /// The information is older than every migration the authority keeps.
    /// The host says to update in steps.
    TooOld(String),
    /// The information does not read as the version it claims, or has none:
    /// the record is damaged. The host says its file needs correcting.
    Unreadable(String),
    /// The information reads correctly as its own version, but cannot be
    /// migrated until the pilot gives an answer the new version needs, which
    /// only the pilot can give. The message says which answer, under which
    /// key. The host says to add it. The pilot adds it under that key to the
    /// stored information as it stands, still at its old version (the host
    /// keeps the logbook read-only until the update), and the authority's
    /// migration reads it there, so it must not refuse that key as unknown.
    NeedsAnswer(String),
}

impl MigrationRefused {
    /// Why the information was refused, for the host to show.
    pub fn message(&self) -> &str {
        match self {
            Self::Newer(message)
            | Self::TooOld(message)
            | Self::Unreadable(message)
            | Self::NeedsAnswer(message) => message,
        }
    }
}

impl fmt::Display for MigrationRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for MigrationRefused {}
