//! The order in which the platform stores a generated reference list.
//!
//! An `ExchangePlanContent` row is not kept in the XML order: loading a tree
//! rebuilds the list and writes it canonically. Measured on 8.5.1.1150: a
//! 42-item tree whose `<Item>` elements were reversed on disk loads back into
//! the original order, and that order is the ascending uuid order (sorting by
//! the first eight hex digits, the `Data1` field, gives the same sequence).
//!
//! The same rule is checked against the 1693-item list of a large
//! configuration corpus, so it is not an artefact of one small
//! configuration.
//!
//! A hash-table walk (MSVC `std::unordered_map` buckets) was tested on the
//! 42-item list and refuted: neither that walk nor a boost one reproduces the
//! stored sequence from the input order, while the plain uuid sort does.

/// Sorts a generated reference list the way the platform stores it: by uuid,
/// ascending. Hex digits are compared case-insensitively, because the
/// platform compares the 128-bit value, not the spelling.
pub fn sort_by_uuid<T>(items: &mut [T], uuid: impl Fn(&T) -> &str) {
    items.sort_by(|left, right| {
        uuid(left)
            .bytes()
            .map(|byte| byte.to_ascii_lowercase())
            .cmp(uuid(right).bytes().map(|byte| byte.to_ascii_lowercase()))
    });
}

#[cfg(test)]
mod tests {
    use super::sort_by_uuid;

    fn sorted(mut uuids: Vec<&str>) -> Vec<&str> {
        sort_by_uuid(&mut uuids, |uuid| uuid);
        uuids
    }

    #[test]
    fn an_empty_list_stays_empty() {
        assert!(sorted(Vec::new()).is_empty());
    }

    #[test]
    fn one_item_is_its_own_order() {
        assert_eq!(
            sorted(vec!["bbbbbbbb-0000-4000-8000-000000000000"]).len(),
            1
        );
    }

    #[test]
    fn the_order_is_the_uuid_order_not_the_input_order() {
        let uuids = vec![
            "cccccccc-cccc-4ccc-cccc-cccccccccccc",
            "aaaaaaaa-aaaa-4aaa-aaaa-aaaaaaaaaaaa",
            "bbbbbbbb-bbbb-4bbb-bbbb-bbbbbbbbbbbb",
        ];
        assert_eq!(
            sorted(uuids),
            vec![
                "aaaaaaaa-aaaa-4aaa-aaaa-aaaaaaaaaaaa",
                "bbbbbbbb-bbbb-4bbb-bbbb-bbbbbbbbbbbb",
                "cccccccc-cccc-4ccc-cccc-cccccccccccc",
            ]
        );
    }

    #[test]
    fn hex_digits_compare_case_insensitively() {
        let uuids = vec![
            "BBBBBBBB-bbbb-4bbb-bbbb-bbbbbbbbbbbb",
            "aaaaaaaa-aaaa-4aaa-aaaa-aaaaaaaaaaaa",
            "CCCCCCCC-cccc-4ccc-cccc-cccccccccccc",
        ];
        let order = sorted(uuids);
        assert!(order[0].starts_with("aaaa"));
        assert!(order[1].starts_with("BBBB"));
        assert!(order[2].starts_with("CCCC"));
    }

    #[test]
    fn a_shared_first_field_falls_back_to_the_next_one() {
        let uuids = vec![
            "025463a6-0000-4000-8000-000000000002",
            "025463a6-0000-4000-8000-000000000001",
        ];
        let order = sorted(uuids);
        assert!(order[0].ends_with("0001"));
        assert!(order[1].ends_with("0002"));
    }
}
