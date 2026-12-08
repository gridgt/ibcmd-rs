//! The bodies a platform stores beside a descriptor, read as data: a role's
//! rights, an interface's panels, a home page's columns, a standalone
//! content's references, a spreadsheet's column widths and a flowchart's
//! points. The comparison prints these; the model parses them once here.
//!
//! Every parser is total: a body the platform writes differently (another
//! dialect, a damaged file) yields the platform's default, because the
//! comparison must print a report rather than fail on one body.

use std::collections::BTreeMap;

use ibcmd_xml::{XmlElement, XmlNode, XmlReader};

/// The platform's default interface: the section and functions panels on
/// top, nothing on the left. Measured on the 8.3.27 chart pair and the 8.5.1
/// default/non-default pair, each against an absent body.
pub const DEFAULT_TOP_PANELS: [&str; 2] = [
    "b553047f-c9aa-4157-978d-448ecad24248",
    "b2735bd3-d822-4430-ba59-c9e869693b24",
];

/// The top and left panels of a client interface, by definition uuid.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct InterfacePanels {
    pub top: Vec<String>,
    pub left: Vec<String>,
}

/// A flowchart body: whether the grid is shown and the route-map points.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Flowchart {
    pub grid_enabled: bool,
    pub points: Vec<String>,
}

impl Default for Flowchart {
    fn default() -> Self {
        Self {
            grid_enabled: true,
            points: Vec::new(),
        }
    }
}

/// A role's `Rights.xml`: the three root flags and, per object, the rights
/// it lists. A right the file omits takes `set_for_new_objects`.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RightsView {
    pub set_for_new_objects: bool,
    pub objects: BTreeMap<String, BTreeMap<String, bool>>,
}

/// The home page's columns of item references, as the full names written in
/// the body (`Catalog.X`); the caller localises the kind.
pub fn work_area_columns(bytes: &[u8]) -> Vec<Vec<String>> {
    let Ok(document) = XmlReader::from_slice(bytes) else {
        return Vec::new();
    };
    let root = document.root();
    let left = child(root, "LeftColumn");
    let right = child(root, "RightColumn");
    if left.is_some() || right.is_some() {
        return vec![column_items(left), column_items(right)];
    }
    children_named(root, "Column")
        .into_iter()
        .map(|column| column_items(Some(column)))
        .collect()
}

fn column_items(column: Option<&XmlElement>) -> Vec<String> {
    let Some(column) = column else {
        return Vec::new();
    };
    children_named(column, "Item")
        .into_iter()
        .filter_map(|item| child(item, "Form"))
        .map(text_of)
        .filter_map(|text| {
            let (kind, name) = text.trim().split_once('.')?;
            Some(format!("{kind}.{name}"))
        })
        .collect()
}

/// The top and left panels of a client interface; an absent body is the
/// platform's default interface.
pub fn interface_panels(bytes: Option<&[u8]>) -> InterfacePanels {
    let default = InterfacePanels {
        top: DEFAULT_TOP_PANELS
            .iter()
            .map(|id| (*id).to_owned())
            .collect(),
        left: Vec::new(),
    };
    let Some(bytes) = bytes else {
        return default;
    };
    let Ok(document) = XmlReader::from_slice(bytes) else {
        return default;
    };
    let root = document.root();
    let part = |name: &str| {
        child(root, name)
            .map(|element| {
                children_named(element, "panel")
                    .into_iter()
                    .filter_map(|panel| child(panel, "uuid").map(text_of))
                    .map(|uuid| uuid.trim().to_owned())
                    .filter(|uuid| !uuid.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    InterfacePanels {
        top: part("top"),
        left: part("left"),
    }
}

/// The standalone configuration content's references, as written
/// (`Subsystem.X`).
pub fn standalone_items(bytes: &[u8]) -> Vec<String> {
    let Ok(document) = XmlReader::from_slice(bytes) else {
        return Vec::new();
    };
    children_named(document.root(), "UsedItem")
        .into_iter()
        .filter_map(|item| child(item, "Metadata"))
        .map(text_of)
        .filter_map(|text| {
            let (kind, name) = text.trim().split_once('.')?;
            Some(format!("{kind}.{name}"))
        })
        .collect()
}

/// The widths of a spreadsheet template's columns, by column index. A column
/// takes the width of the format its `formatIndex` names.
pub fn template_widths(bytes: &[u8]) -> Vec<i64> {
    let Ok(document) = XmlReader::from_slice(bytes) else {
        return Vec::new();
    };
    let root = document.root();
    let formats = children_named(root, "format")
        .into_iter()
        .map(|format| {
            child(format, "width")
                .map(text_of)
                .and_then(|width| width.trim().parse::<i64>().ok())
                .unwrap_or(0)
        })
        .collect::<Vec<_>>();
    let Some(columns) = child(root, "columns") else {
        return Vec::new();
    };
    let size = child(columns, "size")
        .map(text_of)
        .and_then(|size| size.trim().parse::<usize>().ok())
        .unwrap_or(0);
    let mut widths = vec![0i64; size];
    for item in children_named(columns, "columnsItem") {
        let index = child(item, "index")
            .map(text_of)
            .and_then(|index| index.trim().parse::<usize>().ok());
        let format_index = child(item, "column")
            .and_then(|column| child(column, "formatIndex"))
            .map(text_of)
            .and_then(|index| index.trim().parse::<usize>().ok());
        let (Some(index), Some(format_index)) = (index, format_index) else {
            continue;
        };
        if index >= widths.len() {
            widths.resize(index + 1, 0);
        }
        widths[index] = formats
            .get(format_index.saturating_sub(1))
            .copied()
            .unwrap_or(0);
    }
    widths
}

/// A flowchart body; an absent or unreadable one is the platform's default.
pub fn flowchart(bytes: Option<&[u8]>) -> Flowchart {
    let Some(bytes) = bytes else {
        return Flowchart::default();
    };
    let Ok(document) = XmlReader::from_slice(bytes) else {
        return Flowchart::default();
    };
    let root = document.root();
    let grid_enabled = child(root, "GridEnabled")
        .map(|element| text_of(element).trim() != "false")
        .unwrap_or(true);
    let mut points = Vec::new();
    if let Some(items) = child(root, "Items") {
        for item in items.children().iter().filter_map(|node| match node {
            XmlNode::Element(element) => Some(element),
            _ => None,
        }) {
            let Some(properties) = child(item, "Properties") else {
                continue;
            };
            let Some(name) = child(properties, "Name") else {
                continue;
            };
            let name = text_of(name).trim().to_owned();
            if !name.is_empty() {
                points.push(name);
            }
        }
    }
    Flowchart {
        grid_enabled,
        points,
    }
}

/// A role's `Rights.xml`, or `None` when the body does not parse.
pub fn rights(bytes: &[u8]) -> Option<RightsView> {
    let document = XmlReader::from_slice(bytes).ok()?;
    let root = document.root();
    let set_for_new_objects = child(root, "setForNewObjects")
        .map(|element| text_of(element).trim() == "true")
        .unwrap_or(false);
    let mut objects = BTreeMap::new();
    for object in children_named(root, "object") {
        let name = child(object, "name")
            .map(|element| text_of(element).trim().to_owned())
            .unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let mut rights = BTreeMap::new();
        for right in children_named(object, "right") {
            let right_name = child(right, "name")
                .map(|element| text_of(element).trim().to_owned())
                .unwrap_or_default();
            if right_name.is_empty() {
                continue;
            }
            let value = child(right, "value")
                .map(|element| text_of(element).trim() == "true")
                .unwrap_or(false);
            rights.insert(right_name, value);
        }
        objects.insert(name, rights);
    }
    Some(RightsView {
        set_for_new_objects,
        objects,
    })
}

/// One command of `Ext/CommandInterface.xml`: the reference the file spells
/// (`Catalog.X.StandardCommand.OpenList`) and its `Common` visibility.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommandVisibility {
    pub name: String,
    /// `Some(true)`/`Some(false)` when the file states `<xr:Common>`, `None`
    /// when it omits the flag.
    pub common: Option<bool>,
}

/// The commands `Ext/CommandInterface.xml` lists, in the file's order.
pub fn command_interface_commands(bytes: &[u8]) -> Vec<CommandVisibility> {
    let Ok(document) = XmlReader::from_slice(bytes) else {
        return Vec::new();
    };
    let Some(list) = child(document.root(), "CommandsVisibility") else {
        return Vec::new();
    };
    children_named(list, "Command")
        .into_iter()
        .filter_map(|command| {
            let name = attribute_of(command, "name")?.trim().to_owned();
            if name.is_empty() {
                return None;
            }
            let common = child(command, "Visibility")
                .and_then(|visibility| child(visibility, "Common"))
                .map(|value| text_of(value).trim() == "true");
            Some(CommandVisibility { name, common })
        })
        .collect()
}

/// The entries of `Ext/Content.xml` (an exchange plan's composition), as the
/// body spells them: `Catalog.X`, `Document.Y`.
pub fn exchange_plan_content(bytes: &[u8]) -> Vec<String> {
    let Ok(document) = XmlReader::from_slice(bytes) else {
        return Vec::new();
    };
    children_named(document.root(), "Item")
        .into_iter()
        .filter_map(|item| child(item, "Metadata").map(text_of))
        .map(|text| text.trim().to_owned())
        .filter(|text| text.contains('.') && !text.starts_with('.'))
        .collect()
}

/// The periodicities of `Ext/Aggregates.xml`, in the file's order: `Auto`,
/// `Day`, `Month`, ...
pub fn aggregate_periodicities(bytes: &[u8]) -> Vec<String> {
    let Ok(document) = XmlReader::from_slice(bytes) else {
        return Vec::new();
    };
    children_named(document.root(), "Aggregate")
        .into_iter()
        .map(|aggregate| {
            child(aggregate, "Periodicity")
                .map(text_of)
                .unwrap_or_else(|| "Auto".to_owned())
                .trim()
                .to_owned()
        })
        .collect()
}

/// The first element child with the local name `local`.
fn child<'a>(element: &'a XmlElement, local: &str) -> Option<&'a XmlElement> {
    element.children().iter().find_map(|node| match node {
        XmlNode::Element(child) if child.name().local() == local => Some(child),
        _ => None,
    })
}

/// The value of the first ordinary attribute with the local name `local`.
fn attribute_of<'a>(element: &'a XmlElement, local: &str) -> Option<&'a str> {
    element
        .attributes()
        .iter()
        .find_map(|attribute| match attribute.kind() {
            ibcmd_xml::AttributeKind::Ordinary(name) if name.local() == local => {
                Some(attribute.value())
            }
            _ => None,
        })
}

/// The element children with the local name `local`.
fn children_named<'a>(element: &'a XmlElement, local: &str) -> Vec<&'a XmlElement> {
    element
        .children()
        .iter()
        .filter_map(|node| match node {
            XmlNode::Element(child) if child.name().local() == local => Some(child),
            _ => None,
        })
        .collect()
}

/// The direct text of an element.
fn text_of(element: &XmlElement) -> String {
    let mut out = String::new();
    for node in element.children() {
        match node {
            XmlNode::Text(text) => out.push_str(text.value()),
            XmlNode::CData(text) => out.push_str(text.value()),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_absent_interface_is_the_default_one() {
        let panels = interface_panels(None);
        assert_eq!(panels.top.len(), DEFAULT_TOP_PANELS.len());
        assert!(panels.left.is_empty());
    }

    #[test]
    fn a_home_page_body_reads_both_columns() {
        let body = br#"<HomePageWorkArea>
            <LeftColumn><Item><Form>Catalog.Left</Form></Item></LeftColumn>
            <RightColumn><Item><Form>Report.Right</Form></Item></RightColumn>
        </HomePageWorkArea>"#;
        assert_eq!(
            work_area_columns(body),
            vec![
                vec!["Catalog.Left".to_owned()],
                vec!["Report.Right".to_owned()]
            ]
        );
    }

    #[test]
    fn a_standalone_content_lists_its_references() {
        let body = br#"<StandaloneConfigurationContent>
            <UsedItem><Metadata>Subsystem.One</Metadata></UsedItem>
            <UsedItem><Metadata>Subsystem.Two</Metadata></UsedItem>
        </StandaloneConfigurationContent>"#;
        assert_eq!(
            standalone_items(body),
            vec!["Subsystem.One".to_owned(), "Subsystem.Two".to_owned()]
        );
    }

    #[test]
    fn a_template_reads_column_widths_through_formats() {
        let body = br#"<document>
            <format><width>10</width></format>
            <format><width>20</width></format>
            <columns><size>3</size>
                <columnsItem><index>0</index><column><formatIndex>2</formatIndex></column></columnsItem>
            </columns>
        </document>"#;
        assert_eq!(template_widths(body), vec![20, 0, 0]);
    }

    #[test]
    fn a_flowchart_reads_the_grid_and_points() {
        let body = br#"<Flowchart><GridEnabled>false</GridEnabled>
            <Items><Item><Properties><Name>Start</Name></Properties></Item></Items>
        </Flowchart>"#;
        let parsed = flowchart(Some(body));
        assert!(!parsed.grid_enabled);
        assert_eq!(parsed.points, vec!["Start".to_owned()]);
    }

    #[test]
    fn a_rights_body_reads_root_flags_and_objects() {
        let body = br#"<Rights>
            <setForNewObjects>true</setForNewObjects>
            <object><name>Catalog.X</name>
                <right><name>Read</name><value>true</value></right>
                <right><name>View</name><value>false</value></right>
            </object>
        </Rights>"#;
        let parsed = rights(body).expect("parsed");
        assert!(parsed.set_for_new_objects);
        let object = parsed.objects.get("Catalog.X").expect("object");
        assert_eq!(object.get("Read"), Some(&true));
        assert_eq!(object.get("View"), Some(&false));
    }
}
