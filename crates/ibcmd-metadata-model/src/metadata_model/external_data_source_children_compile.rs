//! ExternalDataSource child descriptors (`Cube`, `Table`, `DimensionTable`):
//! Designer XML -> native descriptor row, the inverse of
//! [`super::external_data_source_children::decode_row`].
//!
//! The slot map and the generated-type categories are the schema's
//! (`ibcmd_schema::external_data_source_children`), measured on the matrix
//! corpus; this module only fills them from the XML. A dimension table also
//! carries two internal field records (`[MEMBER_UNIQUE_NAME]`,
//! `[PARENT_UNIQUE_NAME]`) whose uuids the platform does not publish in the
//! XML and regenerates on every save, so they are generated here as well: the
//! exported XML does not depend on their values.

use anyhow::{Context, Result, anyhow, bail};
use ibcmd_restructure::brace_list;
use ibcmd_restructure::descriptor::CommandWrapper;
use ibcmd_schema::external_data_source_children as schema;

use super::attribute::{
    attribute_body, bool_prop, choice_history_on_input, create_on_input, localized_prop,
    string_prop,
};
use super::brace::Brace;
use super::common::Header;
use super::objects::parts::{Obj, compatibility};
use super::xml::Element;
use super::{DescriptorContext, ObjectXml};

/// Compiles one EDS child descriptor into its stored row tree.
pub(crate) fn compile(object: &ObjectXml<'_>, context: &DescriptorContext) -> Result<Brace> {
    let full = full_name(object, context)?;
    let properties = object.properties()?;
    let mut payload = vec![Brace::num(0); schema::body_arity(object.kind)];
    payload[0] = Brace::atom(schema::record_code(object.kind));
    payload[1] = brace_list![Brace::num(0), Header::of(object)?.to_brace()];
    fill_generated(&mut payload, object)?;
    match object.kind {
        schema::CUBE_KIND => cube_payload(&mut payload, properties, context)?,
        schema::TABLE_KIND => table_payload(&mut payload, properties, context)?,
        schema::DIMENSION_TABLE_KIND => {
            dimension_payload(&mut payload, properties, &full, context)?
        }
        other => bail!("unknown EDS child kind {other}"),
    }
    let collections = collections(object, &full, context)?;
    let mut root = Vec::with_capacity(3 + collections.len());
    root.push(Brace::num(1));
    root.push(Brace::List(payload));
    root.push(Brace::num(collections.len() as i64));
    root.extend(collections);
    Ok(Brace::List(root))
}

/// The full name the tree indexes the object by
/// (`ExternalDataSource.X.Cube.Y.DimensionTable.Z`).
fn full_name(object: &ObjectXml<'_>, context: &DescriptorContext) -> Result<String> {
    context
        .index
        .objects_by_uuid
        .get(&object.uuid)
        .cloned()
        .ok_or_else(|| anyhow!("{} {} is not in the source index", object.kind, object.uuid))
}

/// Every generated-type category of the kind, from `<InternalInfo>`.
fn fill_generated(payload: &mut [Brace], object: &ObjectXml<'_>) -> Result<()> {
    let info = object
        .element
        .child("InternalInfo")
        .ok_or_else(|| anyhow!("{}: no <InternalInfo>", object.kind))?;
    for category in schema::categories(object.kind) {
        let generated = info
            .children
            .iter()
            .find(|child| {
                child.name == "GeneratedType" && child.attr("category") == Some(category.category)
            })
            .ok_or_else(|| {
                anyhow!(
                    "{}: no <GeneratedType category=\"{}\">",
                    object.kind,
                    category.category
                )
            })?;
        payload[category.body_slot] = Brace::uuid(&child_text(generated, "TypeId")?);
        payload[category.body_slot + 1] = Brace::uuid(&child_text(generated, "ValueId")?);
    }
    Ok(())
}

fn child_text(element: &Element, name: &str) -> Result<String> {
    element
        .children
        .iter()
        .find(|child| child.name == name)
        .map(|child| child.text.trim().to_string())
        .filter(|text| !text.is_empty())
        .ok_or_else(|| anyhow!("<{}> has no <{name}>", element.name))
}

/// A reference property as a uuid, empty as the nil uuid.
fn reference(properties: &Element, name: &str, context: &DescriptorContext) -> Result<Brace> {
    reference_name(properties.child_text(name).unwrap_or_default(), context)
        .with_context(|| format!("<{name}>"))
}

fn reference_name(full: &str, context: &DescriptorContext) -> Result<Brace> {
    let full = full.trim();
    if full.is_empty() {
        return Ok(Brace::nil_uuid());
    }
    context
        .index
        .uuid_of(full)
        .map(Brace::uuid)
        .ok_or_else(|| anyhow!("unknown metadata reference {full}"))
}

fn cube_payload(
    payload: &mut [Brace],
    properties: &Element,
    context: &DescriptorContext,
) -> Result<()> {
    payload[schema::CUBE_NAME_IN_DATA_SOURCE_SLOT] = string_prop(properties, "NameInDataSource");
    payload[schema::CUBE_USE_STANDARD_COMMANDS_SLOT] =
        bool_prop(properties, "UseStandardCommands")?;
    payload[schema::CUBE_INCLUDE_HELP_IN_CONTENTS_SLOT] =
        bool_prop(properties, "IncludeHelpInContents")?;
    payload[schema::CUBE_DEFAULT_LIST_FORM_SLOT] =
        reference(properties, "DefaultListForm", context)?;
    payload[schema::CUBE_DEFAULT_RECORD_FORM_SLOT] =
        reference(properties, "DefaultRecordForm", context)?;
    payload[schema::CUBE_RECORD_PRESENTATION_SLOT] =
        localized_prop(properties, "RecordPresentation");
    payload[schema::CUBE_EXTENDED_RECORD_PRESENTATION_SLOT] =
        localized_prop(properties, "ExtendedRecordPresentation");
    payload[schema::CUBE_LIST_PRESENTATION_SLOT] = localized_prop(properties, "ListPresentation");
    payload[schema::CUBE_EXTENDED_LIST_PRESENTATION_SLOT] =
        localized_prop(properties, "ExtendedListPresentation");
    payload[schema::CUBE_EXPLANATION_SLOT] = localized_prop(properties, "Explanation");
    payload[schema::CUBE_CHARACTERISTICS_SLOT] = characteristics(properties, context)?;
    Ok(())
}

/// `{0,{0}}` or `{0,{N,{"#",<characteristic>,{4,...}}...}}`: the cube's or
/// table's characteristic list. The matrix stores every field reference as
/// `-1` and the filter value unset; anything else is refused rather than
/// written into the wrong slot.
fn characteristics(properties: &Element, context: &DescriptorContext) -> Result<Brace> {
    let members = properties
        .child("Characteristics")
        .map(|element| {
            element
                .children
                .iter()
                .filter(|child| child.name == "Characteristic")
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if members.is_empty() {
        return Ok(brace_list![Brace::num(0), brace_list![Brace::num(0)]]);
    }
    let mut items = vec![Brace::num(members.len() as i64)];
    for member in members {
        let types = member
            .child("CharacteristicTypes")
            .ok_or_else(|| anyhow!("Characteristic has no <CharacteristicTypes>"))?;
        let values = member
            .child("CharacteristicValues")
            .ok_or_else(|| anyhow!("Characteristic has no <CharacteristicValues>"))?;
        let reference = |element: &Element, _name: &str| -> Result<Brace> {
            let from = element.attr("from").unwrap_or_default();
            Ok(brace_list![Brace::num(1), reference_name(from, context)?])
        };
        let number = |element: &Element, name: &str| -> Result<Brace> {
            let text = element
                .child_text(name)
                .ok_or_else(|| anyhow!("Characteristic has no <{name}>"))?;
            let value = text
                .trim()
                .parse::<i64>()
                .with_context(|| format!("<{name}> is not a field reference: {text:?}"))?;
            Ok(brace_list![
                Brace::num(1),
                brace_list![Brace::num(value)],
                Brace::num(0)
            ])
        };
        let filter_value = match types.child("TypesFilterValue") {
            Some(value) if value.attr("nil") == Some("true") => brace_list![Brace::str("U")],
            Some(_) => bail!("Characteristics: assigned types filter value is not measured"),
            None => bail!("Characteristics: no <TypesFilterValue>"),
        };
        items.push(brace_list![
            Brace::str("#"),
            Brace::uuid("fe839d42-d094-40ba-b903-75bccc21ba30"),
            brace_list![
                Brace::num(4),
                reference(types, "CharacteristicTypes")?,
                reference(values, "CharacteristicValues")?,
                number(types, "KeyField")?,
                number(types, "TypesFilterField")?,
                number(types, "DataPathField")?,
                number(types, "MultipleValuesUseField")?,
                filter_value,
                number(values, "ObjectField")?,
                number(values, "TypeField")?,
                number(values, "ValueField")?,
                number(values, "MultipleValuesKeyField")?,
                number(values, "MultipleValuesOrderField")?
            ]
        ]);
    }
    Ok(brace_list![Brace::num(0), Brace::List(items)])
}

fn dimension_payload(
    payload: &mut [Brace],
    properties: &Element,
    _full: &str,
    context: &DescriptorContext,
) -> Result<()> {
    // The two internal fields are not published in the XML; their uuids are
    // the platform's own regenerated identities, so fresh ones work.
    let ref_type = generated_uuid(payload, schema::DIMENSION_TABLE_KIND, "Ref")?;
    let member = field_uuid();
    let parent = field_uuid();
    payload[schema::DIMENSION_DEFAULT_CHOICE_FORM_SLOT] =
        reference(properties, "DefaultChoiceForm", context)?;
    payload[schema::DIMENSION_DEFAULT_LIST_FORM_SLOT] =
        reference(properties, "DefaultListForm", context)?;
    payload[schema::DIMENSION_DEFAULT_OBJECT_FORM_SLOT] =
        reference(properties, "DefaultObjectForm", context)?;
    payload[schema::DIMENSION_NAME_IN_DATA_SOURCE_SLOT] =
        string_prop(properties, "NameInDataSource");
    payload[15] = reference(properties, "PresentationField", context)?;
    payload[14] = brace_list![
        Brace::num(0),
        Brace::num(1),
        brace_list![
            Brace::str("#"),
            Brace::uuid(schema::KEY_FIELD_REF_TYPE),
            brace_list![Brace::num(1), Brace::uuid(&member)]
        ]
    ];
    payload[schema::DIMENSION_QUICK_CHOICE_SLOT] = bool_prop(properties, "QuickChoice")?;
    payload[schema::DIMENSION_USE_STANDARD_COMMANDS_SLOT] =
        bool_prop(properties, "UseStandardCommands")?;
    payload[schema::DIMENSION_LIST_PRESENTATION_SLOT] =
        localized_prop(properties, "ListPresentation");
    payload[schema::DIMENSION_EXTENDED_LIST_PRESENTATION_SLOT] =
        localized_prop(properties, "ExtendedListPresentation");
    payload[schema::DIMENSION_OBJECT_PRESENTATION_SLOT] =
        localized_prop(properties, "ObjectPresentation");
    payload[schema::DIMENSION_EXTENDED_OBJECT_PRESENTATION_SLOT] =
        localized_prop(properties, "ExtendedObjectPresentation");
    payload[schema::DIMENSION_EXPLANATION_SLOT] = localized_prop(properties, "Explanation");
    payload[schema::DIMENSION_INCLUDE_HELP_IN_CONTENTS_SLOT] =
        bool_prop(properties, "IncludeHelpInContents")?;
    payload[schema::DIMENSION_HIERARCHY_NAME_IN_DATA_SOURCE_SLOT] =
        string_prop(properties, "HierarchyNameInDataSource");
    payload[schema::DIMENSION_LEVEL_NUMBER_SLOT] = number_prop(properties, "LevelNumber", 0)?;
    // Slot 28 is the parent field's uuid; the record itself is slot 32.
    payload[28] = Brace::uuid(&parent);
    payload[schema::DIMENSION_UNFILLED_PARENT_VALUE_SLOT] =
        unfilled_parent_value(properties.child("UnfilledParentValue"))?;
    payload[schema::DIMENSION_HIERARCHICAL_SLOT] = bool_prop(properties, "Hierarchical")?;
    // Two slots the decoder only admits at the measured `{0,{0}}` default.
    for slot in [22, 25] {
        payload[slot] = brace_list![Brace::num(0), brace_list![Brace::num(0)]];
    }
    payload[schema::DIMENSION_MEMBER_FIELD_SLOT] = brace_list![
        internal_field_record(
            &member,
            "MEMBER_UNIQUE_NAME",
            "[MEMBER_UNIQUE_NAME]",
            brace_list![Brace::str("S"), Brace::num(1000), Brace::num(1)],
        ),
        Brace::num(0)
    ];
    payload[schema::DIMENSION_PARENT_FIELD_SLOT] = brace_list![
        internal_field_record(
            &parent,
            "PARENT_UNIQUE_NAME",
            "[PARENT_UNIQUE_NAME]",
            brace_list![Brace::str("#"), Brace::uuid(&ref_type)],
        ),
        Brace::num(0)
    ];
    Ok(())
}

fn generated_uuid(payload: &[Brace], kind: &str, category: &str) -> Result<String> {
    let slot = schema::categories(kind)
        .iter()
        .find(|entry| entry.category == category)
        .map(|entry| entry.body_slot)
        .ok_or_else(|| anyhow!("{kind} has no generated category {category}"))?;
    payload
        .get(slot)
        .and_then(Brace::as_atom)
        .map(str::to_string)
        .ok_or_else(|| anyhow!("{kind} has no generated type at slot {slot}"))
}

fn field_uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// `{1,{27,...},"[NAME]",0,1}`: an internal field of a dimension table with
/// the measured attribute body of a plain field.
fn internal_field_record(uuid: &str, name: &str, presentation: &str, pattern: Brace) -> Brace {
    brace_list![
        Brace::num(1),
        brace_list![
            Brace::num(27),
            brace_list![
                Brace::num(2),
                brace_list![
                    Brace::num(3),
                    brace_list![Brace::num(1), Brace::num(0), Brace::uuid(uuid)],
                    Brace::str(name),
                    brace_list![Brace::num(0)],
                    Brace::str(""),
                    Brace::num(0),
                    Brace::num(0),
                    Brace::nil_uuid(),
                    Brace::num(0)
                ],
                brace_list![Brace::str("Pattern"), pattern]
            ],
            Brace::num(0),
            brace_list![Brace::num(0)],
            brace_list![Brace::num(0)],
            Brace::num(0),
            Brace::str(""),
            Brace::num(0),
            brace_list![Brace::str("U")],
            brace_list![Brace::str("U")],
            Brace::num(0),
            Brace::nil_uuid(),
            Brace::num(2),
            Brace::num(0),
            brace_list![Brace::num(5006), Brace::num(0)],
            brace_list![Brace::num(3), Brace::num(0), Brace::num(0)],
            brace_list![Brace::num(0), Brace::num(0)],
            Brace::num(0),
            brace_list![Brace::num(0)],
            brace_list![Brace::str("S"), Brace::str("")],
            Brace::num(0),
            Brace::num(0),
            Brace::num(0)
        ],
        Brace::str(presentation),
        Brace::num(0),
        Brace::num(1)
    ]
}

fn table_payload(
    payload: &mut [Brace],
    properties: &Element,
    context: &DescriptorContext,
) -> Result<()> {
    payload[schema::TABLE_TYPE_SLOT] = enumerated(
        properties.child_text("TableType"),
        &[("Table", 0), ("Expression", 1)],
    )?;
    payload[schema::TABLE_NAME_IN_DATA_SOURCE_SLOT] = string_prop(properties, "NameInDataSource");
    payload[schema::TABLE_EXPRESSION_IN_DATA_SOURCE_SLOT] =
        expression_in_data_source(properties.child_text("ExpressionInDataSource"))?;
    payload[schema::TABLE_TABLE_DATA_TYPE_SLOT] = enumerated(
        properties.child_text("TableDataType"),
        &[("NonobjectData", 1), ("ObjectData", 0)],
    )?;
    payload[schema::TABLE_KEY_FIELDS_SLOT] = typed_field_items(
        properties.child("KeyFields"),
        schema::KEY_FIELD_REF_TYPE,
        1,
        context,
    )?;
    payload[schema::TABLE_PRESENTATION_FIELD_SLOT] =
        reference(properties, "PresentationField", context)?;
    payload[schema::TABLE_PARENT_FIELD_SLOT] = reference(properties, "ParentField", context)?;
    payload[schema::TABLE_UNFILLED_PARENT_VALUE_SLOT] =
        unfilled_parent_value(properties.child("UnfilledParentValue"))?;
    payload[schema::TABLE_USE_STANDARD_COMMANDS_SLOT] =
        bool_prop(properties, "UseStandardCommands")?;
    payload[schema::TABLE_QUICK_CHOICE_SLOT] = bool_prop(properties, "QuickChoice")?;
    payload[schema::TABLE_CHARACTERISTICS_SLOT] = characteristics(properties, context)?;
    payload[schema::TABLE_INPUT_BY_STRING_SLOT] = brace_list![
        Brace::num(1),
        typed_field_items(
            properties.child("InputByString"),
            schema::INPUT_BY_STRING_REF_TYPE,
            0,
            context
        )?
    ];
    payload[schema::TABLE_CREATE_ON_INPUT_SLOT] =
        create_on_input(properties.child_text("CreateOnInput"))?;
    payload[schema::TABLE_SEARCH_MODES_SLOT] = brace_list![
        enumerated(
            properties.child_text("SearchStringModeOnInputByString"),
            &[("Begin", 1), ("AnyPart", 2)],
        )?,
        Brace::num(2),
        enumerated(
            properties.child_text("ChoiceDataGetModeOnInputByString"),
            &[("Directly", 0), ("Background", 1)],
        )?
    ];
    payload[schema::TABLE_CHOICE_HISTORY_ON_INPUT_SLOT] =
        choice_history_on_input(properties.child_text("ChoiceHistoryOnInput"))?;
    payload[schema::TABLE_DEFAULT_OBJECT_FORM_SLOT] =
        reference(properties, "DefaultObjectForm", context)?;
    payload[schema::TABLE_DEFAULT_RECORD_FORM_SLOT] =
        reference(properties, "DefaultRecordForm", context)?;
    payload[schema::TABLE_DEFAULT_LIST_FORM_SLOT] =
        reference(properties, "DefaultListForm", context)?;
    payload[schema::TABLE_DEFAULT_CHOICE_FORM_SLOT] =
        reference(properties, "DefaultChoiceForm", context)?;
    payload[schema::TABLE_OBJECT_PRESENTATION_SLOT] =
        localized_prop(properties, "ObjectPresentation");
    payload[schema::TABLE_EXTENDED_OBJECT_PRESENTATION_SLOT] =
        localized_prop(properties, "ExtendedObjectPresentation");
    payload[schema::TABLE_RECORD_PRESENTATION_SLOT] =
        localized_prop(properties, "RecordPresentation");
    payload[schema::TABLE_EXTENDED_RECORD_PRESENTATION_SLOT] =
        localized_prop(properties, "ExtendedRecordPresentation");
    payload[schema::TABLE_LIST_PRESENTATION_SLOT] = localized_prop(properties, "ListPresentation");
    payload[schema::TABLE_EXTENDED_LIST_PRESENTATION_SLOT] =
        localized_prop(properties, "ExtendedListPresentation");
    payload[schema::TABLE_EXPLANATION_SLOT] = localized_prop(properties, "Explanation");
    payload[schema::TABLE_INCLUDE_HELP_IN_CONTENTS_SLOT] =
        bool_prop(properties, "IncludeHelpInContents")?;
    payload[schema::TABLE_READ_ONLY_SLOT] = bool_prop(properties, "ReadOnly")?;
    payload[schema::TABLE_TRANSACTIONS_ISOLATION_LEVEL_SLOT] = enumerated(
        properties.child_text("TransactionsIsolationLevel"),
        &[
            ("Auto", 0),
            ("ReadUncommitted", 1),
            ("ReadCommitted", 2),
            ("RepeatableRead", 3),
            ("Serializable", 4),
        ],
    )?;
    payload[schema::TABLE_DATA_VERSION_FIELD_SLOT] =
        reference(properties, "DataVersionField", context)?;
    payload[schema::TABLE_EDIT_TYPE_SLOT] = enumerated(
        properties.child_text("EditType"),
        &[("InList", 0), ("InDialog", 1), ("BothWays", 2)],
    )?;
    payload[schema::TABLE_BASED_ON_SLOT] = based_on(properties.child("BasedOn"), context)?;
    payload[schema::TABLE_DATA_LOCK_FIELDS_SLOT] = brace_list![
        Brace::num(1),
        typed_field_items(
            properties.child("DataLockFields"),
            schema::INPUT_BY_STRING_REF_TYPE,
            0,
            context
        )?
    ];
    payload[schema::TABLE_DATA_LOCK_CONTROL_MODE_SLOT] = enumerated(
        properties.child_text("DataLockControlMode"),
        &[("Automatic", 0), ("Managed", 1), ("AutomaticAndManaged", 2)],
    )?;
    Ok(())
}

fn number_prop(properties: &Element, name: &str, absent: i64) -> Result<Brace> {
    match properties.child_text(name) {
        None => Ok(Brace::num(absent)),
        Some(text) => text
            .trim()
            .parse::<i64>()
            .map(Brace::num)
            .with_context(|| format!("<{name}> is not a number: {text:?}")),
    }
}

fn enumerated(value: Option<&str>, table: &[(&str, i64)]) -> Result<Brace> {
    let Some(value) = value else {
        return Ok(Brace::num(
            table.first().map(|(_, code)| *code).unwrap_or(0),
        ));
    };
    table
        .iter()
        .find(|(candidate, _)| *candidate == value.trim())
        .map(|(_, code)| Brace::num(*code))
        .ok_or_else(|| anyhow!("unknown value {value:?}"))
}

fn unfilled_parent_value(element: Option<&Element>) -> Result<Brace> {
    match element {
        Some(element) if element.attr("nil") == Some("true") => Ok(brace_list![Brace::str("U")]),
        Some(element) => Ok(brace_list![
            Brace::str("S"),
            Brace::str(element.text.clone())
        ]),
        None => Ok(brace_list![Brace::str("U")]),
    }
}

fn expression_in_data_source(text: Option<&str>) -> Result<Brace> {
    Ok(brace_list![
        Brace::num(0),
        Brace::str(text.unwrap_or_default()),
        Brace::str(""),
        brace_list![Brace::num(0), Brace::num(0), Brace::num(0)]
    ])
}

/// `{0,<count>,{"#",<metadata-object ref>,{1,<uuid>}}...}`.
fn based_on(element: Option<&Element>, context: &DescriptorContext) -> Result<Brace> {
    let mut members = Vec::new();
    if let Some(element) = element {
        for member in &element.children {
            members.push(brace_list![
                Brace::str("#"),
                Brace::uuid("157fa490-4ce9-11d4-9415-008048da11f9"),
                brace_list![Brace::num(1), reference_name(&member.text, context)?]
            ]);
        }
    }
    let mut list = vec![Brace::num(0), Brace::num(members.len() as i64)];
    list.extend(members);
    Ok(Brace::List(list))
}

/// `{0,<count>,{"#",<type>,{<kind>,<uuid>}}...}` for `KeyFields`,
/// `InputByString` and `DataLockFields` (the callers wrap it where needed).
fn typed_field_items(
    element: Option<&Element>,
    type_id: &str,
    reference_kind: i64,
    context: &DescriptorContext,
) -> Result<Brace> {
    let mut members = Vec::new();
    if let Some(element) = element {
        for member in &element.children {
            members.push(brace_list![
                Brace::str("#"),
                Brace::uuid(type_id),
                brace_list![
                    Brace::num(reference_kind),
                    reference_name(&member.text, context)?
                ]
            ]);
        }
    }
    let mut list = vec![Brace::num(0), Brace::num(members.len() as i64)];
    list.extend(members);
    Ok(Brace::List(list))
}

fn collections(
    object: &ObjectXml<'_>,
    full: &str,
    context: &DescriptorContext,
) -> Result<Vec<Brace>> {
    let mut out = vec![
        member_collection(
            object,
            full,
            "Form",
            schema::forms_collection(object.kind),
            context,
        )?,
        member_collection(
            object,
            full,
            "Template",
            schema::TEMPLATES_COLLECTION,
            context,
        )?,
        commands(object, full, context)?,
    ];
    match object.kind {
        schema::CUBE_KIND => {
            out.push(member_collection(
                object,
                full,
                "DimensionTable",
                schema::CUBE_DIMENSION_TABLES_COLLECTION,
                context,
            )?);
            out.push(record_collection(
                schema::CUBE_INLINE_DIMENSIONS_COLLECTION,
                children_named(object.element, "Dimension"),
                context,
                |_properties, body| brace_list![Brace::num(27), body],
            )?);
            out.push(record_collection(
                schema::CUBE_INLINE_RESOURCES_COLLECTION,
                children_named(object.element, "Resource"),
                context,
                |properties, body| {
                    brace_list![
                        Brace::num(0),
                        body,
                        string_prop(properties, "NameInDataSource")
                    ]
                },
            )?);
        }
        schema::TABLE_KIND | schema::DIMENSION_TABLE_KIND => {
            out.push(field_collection(object.element, context)?);
        }
        other => bail!("unknown EDS child kind {other}"),
    }
    Ok(out)
}

fn children_named<'a>(element: &'a Element, name: &str) -> Vec<&'a Element> {
    element
        .child("ChildObjects")
        .map(|children| {
            children
                .children
                .iter()
                .filter(|child| child.name == name)
                .collect()
        })
        .unwrap_or_default()
}

/// A collection of separate-row members: names in `<ChildObjects>`, uuids in
/// the row.
fn member_collection(
    object: &ObjectXml<'_>,
    full: &str,
    kind: &str,
    class: &str,
    context: &DescriptorContext,
) -> Result<Brace> {
    let items = children_named(object.element, kind)
        .into_iter()
        .map(|member| reference_name(&format!("{full}.{kind}.{}", member.text.trim()), context))
        .collect::<Result<Vec<_>>>()?;
    Ok(uuid_collection(class, items))
}

/// `{<class>,<count>,<uuid>...}`.
fn uuid_collection(class: &str, items: Vec<Brace>) -> Brace {
    let mut list = Vec::with_capacity(items.len() + 2);
    list.push(Brace::uuid(class));
    list.push(Brace::num(items.len() as i64));
    list.extend(items);
    Brace::List(list)
}

fn commands(object: &ObjectXml<'_>, full: &str, context: &DescriptorContext) -> Result<Brace> {
    let obj = Obj {
        xml: object,
        cx: context,
        props: object.properties()?,
        compat: compatibility(context),
        full: full.to_owned(),
    };
    let records = obj
        .commands(CommandWrapper::Owner)
        .context("external data source child commands")?;
    Ok(uuid_collection(
        schema::commands_collection(object.kind),
        records,
    ))
}

/// A collection of inline attribute records: `{<class>,<count>,{{<code>,<body>},0}...}`.
fn record_collection(
    class: &str,
    members: Vec<&Element>,
    context: &DescriptorContext,
    record: impl Fn(&Element, Brace) -> Brace,
) -> Result<Brace> {
    let mut items = Vec::with_capacity(members.len());
    for member in members {
        let uuid = member
            .attr("uuid")
            .ok_or_else(|| anyhow!("<{}> has no uuid", member.name))?;
        let properties = member
            .child("Properties")
            .ok_or_else(|| anyhow!("<{}> has no <Properties>", member.name))?;
        let body = attribute_body(uuid, properties, context)?;
        items.push(brace_list![record(properties, body), Brace::num(0)]);
    }
    Ok(uuid_collection(class, items))
}

fn field_collection(element: &Element, context: &DescriptorContext) -> Result<Brace> {
    let mut items = Vec::with_capacity(children_named(element, "Field").len());
    for member in children_named(element, "Field") {
        let uuid = member
            .attr("uuid")
            .ok_or_else(|| anyhow!("<Field> has no uuid"))?;
        let properties = member
            .child("Properties")
            .ok_or_else(|| anyhow!("<Field> has no <Properties>"))?;
        let body = attribute_body(uuid, properties, context)?;
        let allow_null = match properties.child_text("AllowNull") {
            None => Brace::flag(true),
            Some(_) => bool_prop(properties, "AllowNull")?,
        };
        items.push(brace_list![
            brace_list![
                Brace::num(1),
                body,
                string_prop(properties, "NameInDataSource"),
                bool_prop(properties, "ReadOnly")?,
                allow_null
            ],
            Brace::num(0)
        ]);
    }
    Ok(uuid_collection(schema::FIELDS_COLLECTION, items))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::metadata_model::brace::parse_row;
    use crate::metadata_model::xml::MetadataXml;
    use crate::metadata_model::{DescriptorContext, ObjectXml};

    /// Both checked-in corpora: the matrix keeps inline `Dimension`,
    /// `Resource` and `Field` children, the second one has them empty.
    const CORPORA: [&str; 2] = ["eds-matrix", "eds-corpus2"];

    fn fixture(dir: &str, name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures")
            .join(dir)
            .join(name)
    }

    /// The fixtures keep the four source XMLs beside the tree rather than in
    /// their `ExternalDataSources/...` folders; the test reproduces the
    /// layout the index and the reference names expect.
    fn tree(dir: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "ibcmd-eds-compile-{}",
            uuid::Uuid::new_v4().hyphenated()
        ));
        let root_dir = root.join("ExternalDataSources/ВнешнийИсточникДанных1");
        std::fs::create_dir_all(root_dir.join("Cubes/Куб1/DimensionTables")).unwrap();
        std::fs::create_dir_all(root_dir.join("Tables")).unwrap();
        std::fs::copy(
            fixture(dir, "root.xml"),
            root.join("ExternalDataSources/ВнешнийИсточникДанных1.xml"),
        )
        .unwrap();
        std::fs::copy(fixture(dir, "cube.xml"), root_dir.join("Cubes/Куб1.xml")).unwrap();
        std::fs::copy(
            fixture(dir, "table.xml"),
            root_dir.join("Tables/Таблица1.xml"),
        )
        .unwrap();
        std::fs::copy(
            fixture(dir, "dimension.xml"),
            root_dir.join("Cubes/Куб1/DimensionTables/ТаблицаИзмерения1.xml"),
        )
        .unwrap();
        root
    }

    fn compile_file(context: &DescriptorContext, kind: &str, relative: &str) -> Brace {
        let path = context.root.join(relative);
        let bytes = std::fs::read(&path).unwrap();
        let document = MetadataXml::parse(&bytes).unwrap();
        let element = document.object().unwrap();
        let object = ObjectXml {
            element,
            kind,
            uuid: element.attr("uuid").unwrap().to_ascii_lowercase(),
            name: element.path(&["Properties", "Name"]).unwrap().text.clone(),
            path: &path,
        };
        if kind == "ExternalDataSource" {
            crate::metadata_model::external_data_source::compile(&object, context).unwrap()
        } else {
            super::compile(&object, context).unwrap()
        }
    }

    fn expected(dir: &str, name: &str) -> Brace {
        parse_row(&std::fs::read(fixture(dir, name)).unwrap()).unwrap()
    }

    fn uuids_in(text: &str) -> BTreeSet<String> {
        text.split(|character: char| !(character.is_ascii_hexdigit() || character == '-'))
            .filter(|token| token.len() == 36)
            .filter(|token| uuid::Uuid::parse_str(token).is_ok())
            .map(|token| token.to_ascii_lowercase())
            .collect()
    }

    /// The generated identities the platform does not publish in the XML are
    /// replaced on both sides: the exported XML does not depend on them.
    fn anonymize(node: &Brace, known: &BTreeSet<String>) -> Brace {
        let generated = |text: &str| {
            uuid::Uuid::parse_str(text).is_ok() && !known.contains(&text.to_ascii_lowercase())
        };
        match node {
            Brace::Str(text) if generated(text) => Brace::str("generated"),
            Brace::Atom(text) if generated(text) => Brace::atom("generated"),
            Brace::List(items) => {
                Brace::List(items.iter().map(|item| anonymize(item, known)).collect())
            }
            other => other.clone(),
        }
    }

    #[test]
    fn the_cube_and_table_rows_are_compiled_to_the_platform_bytes() {
        for dir in CORPORA {
            let root = tree(dir);
            let context = DescriptorContext::new(&root, "2.20").unwrap();
            let cube = compile_file(
                &context,
                "Cube",
                "ExternalDataSources/ВнешнийИсточникДанных1/Cubes/Куб1.xml",
            );
            assert_eq!(cube, expected(dir, "cube.txt"), "{dir} cube");
            let table = compile_file(
                &context,
                "Table",
                "ExternalDataSources/ВнешнийИсточникДанных1/Tables/Таблица1.xml",
            );
            assert_eq!(table, expected(dir, "table.txt"), "{dir} table");
            let _ = std::fs::remove_dir_all(root);
        }
    }

    #[test]
    fn the_root_row_lists_its_children() {
        for dir in CORPORA {
            let root = tree(dir);
            let context = DescriptorContext::new(&root, "2.20").unwrap();
            let row = compile_file(
                &context,
                "ExternalDataSource",
                "ExternalDataSources/ВнешнийИсточникДанных1.xml",
            );
            assert_eq!(row, expected(dir, "root.txt"), "{dir} root");
            let _ = std::fs::remove_dir_all(root);
        }
    }

    #[test]
    fn the_dimension_table_row_matches_up_to_its_internal_field_uuids() {
        for dir in CORPORA {
            let root = tree(dir);
            let context = DescriptorContext::new(&root, "2.20").unwrap();
            let relative = "ExternalDataSources/ВнешнийИсточникДанных1/Cubes/Куб1/DimensionTables/ТаблицаИзмерения1.xml";
            let row = compile_file(&context, "DimensionTable", relative);
            let xml = std::fs::read_to_string(root.join(relative)).unwrap();
            let known = uuids_in(&xml);
            assert_eq!(
                anonymize(&row, &known),
                anonymize(&expected(dir, "dimension.txt"), &known),
                "{dir} dimension"
            );
            let _ = std::fs::remove_dir_all(root);
        }
    }
}
