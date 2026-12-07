//! The register kinds a `Движения` group lists, and their order.
//!
//! The platform names the groups in Russian in both report languages
//! (`Register records` → `***РегистрыБухгалтерии`, checked on the English
//! report), so the titles are not localisable text: only the order and the
//! kind identity live here.

/// Register kind → rank of its `Движения` group, in the platform's order.
pub const REGISTER_RECORD_KINDS: &[(&str, usize)] = &[
    ("AccountingRegister", 0),
    ("AccumulationRegister", 1),
    ("CalculationRegister", 2),
    ("InformationRegister", 3),
];

/// The group rank of a register kind; `None` for a kind the list does not
/// name (the report then prints it in the trailing `Регистры` group).
#[must_use]
pub fn register_record_rank(kind: &str) -> Option<usize> {
    REGISTER_RECORD_KINDS
        .iter()
        .find_map(|(candidate, rank)| (*candidate == kind).then_some(*rank))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_groups_follow_the_platform_order() {
        assert_eq!(register_record_rank("AccountingRegister"), Some(0));
        assert_eq!(register_record_rank("AccumulationRegister"), Some(1));
        assert_eq!(register_record_rank("CalculationRegister"), Some(2));
        assert_eq!(register_record_rank("InformationRegister"), Some(3));
    }

    #[test]
    fn an_unknown_kind_has_no_rank() {
        assert_eq!(register_record_rank("Catalog"), None);
        assert_eq!(register_record_rank(""), None);
    }

    #[test]
    fn the_ranks_are_distinct_and_contiguous() {
        let ranks = REGISTER_RECORD_KINDS
            .iter()
            .map(|(_, rank)| *rank)
            .collect::<Vec<_>>();
        assert_eq!(ranks, (0..REGISTER_RECORD_KINDS.len()).collect::<Vec<_>>());
    }
}
