// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use logbook_shared_kernel::{Privilege, PrivilegeId, PrivilegePart, Term, TermId};

fn privilege(id: &str, aircraft: &str) -> Privilege {
    Privilege::new(
        PrivilegeId::new(id),
        "By day under the VFR",
        Term {
            id: TermId::new(aircraft),
            name: aircraft.into(),
        },
        vec![PrivilegePart::new("As pilot in command", vec![])],
    )
}

#[test]
fn a_privilege_has_no_key_until_it_is_given_one() {
    assert_eq!(privilege("sea", "single-engine").key, None);
}

#[test]
fn privileges_given_the_same_key_share_it() {
    let single = privilege("day-sea", "single-engine").with_key("day-vfr");
    let multi = privilege("day-mea", "multi-engine").with_key("day-vfr");
    assert_eq!(single.key, multi.key);
    assert_eq!(single.key.as_deref(), Some("day-vfr"));
    assert_ne!(single.id, multi.id);
}
