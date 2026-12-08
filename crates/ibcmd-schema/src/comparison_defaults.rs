//! The values the platform reads for a property a stored descriptor omits.
//!
//! These are the comparison's defaults, not the decoder's: they say what an
//! absent or empty property means when two configurations are compared, and
//! they are measured from the platform's own reports. A property with a
//! non-empty block default has no comparison default: the platform prints the
//! value, and treating it as a default would hide a real change.

/// The value a comparison reads for an absent property.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PropertyDefault {
    /// An empty value: the platform writes nothing for it.
    Empty,
    /// A fixed text the platform writes when the property is empty.
    Text(&'static str),
}

/// A form's `UseInInterfaceCompatibilityMode` reads as `Any` when omitted.
pub const FORM_INTERFACE_COMPATIBILITY_DEFAULT: &str = "Any";

/// An enumeration value's `Color` reads as `auto` when omitted.
pub const ENUM_VALUE_COLOR_DEFAULT: &str = "auto";

/// The comparison default of `(kind, property)`, or `None` when the platform
/// has none (the stored value is always printed).
#[must_use]
pub fn comparison_default(kind: &str, property: &str) -> Option<PropertyDefault> {
    if kind == "Configuration" {
        use crate::ConfigurationPropertyEvidencedDefault as Schema;
        return match crate::configuration_v85_projection::default_property(property)? {
            Schema::Empty => Some(PropertyDefault::Empty),
            Schema::Text(text) => Some(PropertyDefault::Text(text)),
            Schema::Block(_) => None,
        };
    }
    // The modern attribute tail stores the storage-location pair explicitly;
    // its default is `Use` with an empty field list, so an older record that
    // omits the pair compares equal to a newer one that materializes it.
    match property {
        "BinaryDataStorageLocationUse" => return Some(PropertyDefault::Text("Use")),
        "BinaryDataStorageLocationUseField" => return Some(PropertyDefault::Empty),
        _ => {}
    }
    Some(match (kind, property) {
        ("Form" | "CommonForm", "UseInInterfaceCompatibilityMode") => {
            PropertyDefault::Text(FORM_INTERFACE_COMPATIBILITY_DEFAULT)
        }
        ("EnumValue", "Color") => PropertyDefault::Text(ENUM_VALUE_COLOR_DEFAULT),
        (
            "Report",
            "AuxiliaryVariantForm"
            | "AuxiliaryObjectForm"
            | "AuxiliaryListForm"
            | "AuxiliaryChoiceForm",
        ) => PropertyDefault::Empty,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_form_s_interface_compatibility_defaults_to_any() {
        assert_eq!(
            comparison_default("Form", "UseInInterfaceCompatibilityMode"),
            Some(PropertyDefault::Text("Any"))
        );
        assert_eq!(
            comparison_default("CommonForm", "UseInInterfaceCompatibilityMode"),
            Some(PropertyDefault::Text("Any"))
        );
    }

    #[test]
    fn an_enum_value_colour_defaults_to_auto() {
        assert_eq!(
            comparison_default("EnumValue", "Color"),
            Some(PropertyDefault::Text("auto"))
        );
    }

    #[test]
    fn a_report_s_auxiliary_forms_default_to_empty() {
        for name in [
            "AuxiliaryVariantForm",
            "AuxiliaryObjectForm",
            "AuxiliaryListForm",
            "AuxiliaryChoiceForm",
        ] {
            assert_eq!(
                comparison_default("Report", name),
                Some(PropertyDefault::Empty),
                "{name}"
            );
        }
    }

    #[test]
    fn the_attribute_storage_location_pair_defaults_to_use_and_empty() {
        for kind in ["Catalog", "Document", "InformationRegister"] {
            assert_eq!(
                comparison_default(kind, "BinaryDataStorageLocationUse"),
                Some(PropertyDefault::Text("Use")),
                "{kind}"
            );
            assert_eq!(
                comparison_default(kind, "BinaryDataStorageLocationUseField"),
                Some(PropertyDefault::Empty),
                "{kind}"
            );
        }
    }

    #[test]
    fn an_unknown_property_has_no_default() {
        assert_eq!(comparison_default("Form", "Name"), None);
        assert_eq!(comparison_default("Catalog", "CodeLength"), None);
    }

    #[test]
    fn a_configuration_block_default_is_not_a_comparison_default() {
        // A block-valued property prints its contents; hiding it as a default
        // would drop a real change.
        assert_eq!(comparison_default("Configuration", "ChildObjects"), None);
    }
}
