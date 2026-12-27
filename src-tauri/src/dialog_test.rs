// SPDX-License-Identifier: GPL-3.0-or-later

use super::zip_name;

#[test]
fn the_file_type_has_a_name_also_without_a_database() {
    assert_eq!(zip_name(String::new()), "ZIP");
    assert_eq!(zip_name("ZIP archive".into()), "ZIP archive");
}
