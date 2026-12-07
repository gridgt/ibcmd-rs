//! Tests of the bodies a source tree carries: the parts of a stored form and
//! the command objects an owner keeps inline.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use ibcmd_module_blob::v8_container::{V8Element, build_v8_container, make_v8_element_header};

use super::Element;
use super::bodies::{
    add_form_parts, configuration_ext, merge_exported, read_archive_bodies, undecoded_body_files,
};
use super::trees::{ConfigurationObjects, TreeObject, read_tree_objects_with};

/// A tree in the temp folder, removed with the value.
struct Tree {
    root: PathBuf,
}

impl Tree {
    fn new(label: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "ibcmd-apply-check-bodies-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_nanos())
                .unwrap_or_default()
        ));
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn put(&self, rel: &str, bytes: impl AsRef<[u8]>) {
        let path = self.root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn read(&self) -> ConfigurationObjects {
        read_tree_objects_with(&self.root, true).unwrap()
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn object(kind: &str, uuid: &str, name: &str, children: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<MetaDataObject version=\"2.20\">\r\n\
         <{kind} uuid=\"{uuid}\"><Properties><Name>{name}</Name></Properties>\
         <ChildObjects>{children}</ChildObjects></{kind}></MetaDataObject>"
    )
}

const CATALOG: &str = "6bc2c3f8-6027-411e-97c5-6f1b7e4cea61";
const FORM: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const COMMAND: &str = "bbbbbbbb-0000-4000-8000-000000000001";

fn catalog(children: &str) -> String {
    object("Catalog", CATALOG, "C", children)
}

fn form() -> String {
    object("Form", FORM, "F", "")
}

fn command(uuid: &str, name: &str) -> String {
    format!("<Command uuid=\"{uuid}\"><Properties><Name>{name}</Name></Properties></Command>")
}

const MODULE: &[u8] = b"// module\r\n";
const LAYOUT: &[u8] = b"\xEF\xBB\xBF{27,0}";

#[test]
fn a_managed_form_gets_its_module_and_layout() {
    let tree = Tree::new("managed");
    tree.put("Catalogs/C.xml", catalog(""));
    tree.put("Catalogs/C/Forms/F.xml", form());
    tree.put(
        "Catalogs/C/Forms/F/Ext/Form.xml",
        "<?xml version=\"1.0\"?>\n<Form>\n\t\t\t<Behavior>Usual</Behavior>\n</Form>",
    );
    tree.put("Catalogs/C/Forms/F/Ext/Form/Module.bsl", MODULE);

    let objects = tree.read();
    let form = objects
        .objects
        .values()
        .find(|object| object.uuid == FORM)
        .expect("the form");
    assert_eq!(form.ext.get("Module.bsl"), Some(&MODULE.to_vec()));
    assert_eq!(
        form.ext.get("FormLayout.bin").map(Vec::as_slice),
        Some(b"<?xml version=\"1.0\"?>\n<Form>\n</Form>".as_slice())
    );
}

#[test]
fn an_ordinary_form_bin_is_split_into_module_and_layout() {
    let tree = Tree::new("ordinary");
    tree.put("Catalogs/C.xml", catalog(""));
    tree.put("Catalogs/C/Forms/F.xml", form());
    let bin = build_v8_container(&[
        V8Element {
            name: "module".to_owned(),
            header: make_v8_element_header("module"),
            data: MODULE.to_vec(),
        },
        V8Element {
            name: "form".to_owned(),
            header: make_v8_element_header("form"),
            data: LAYOUT.to_vec(),
        },
    ])
    .unwrap();
    tree.put("Catalogs/C/Forms/F/Ext/Form.bin", bin);

    let objects = tree.read();
    let form = objects
        .objects
        .values()
        .find(|object| object.uuid == FORM)
        .expect("the form");
    assert_eq!(form.ext.get("Module.bsl"), Some(&MODULE.to_vec()));
    assert_eq!(form.ext.get("FormLayout.bin"), Some(&b"{27,0}".to_vec()));
}

#[test]
fn a_form_bin_without_a_layout_gets_only_the_module() {
    let tree = Tree::new("module-only");
    tree.put("Catalogs/C.xml", catalog(""));
    tree.put("Catalogs/C/Forms/F.xml", form());
    let bin = build_v8_container(&[V8Element {
        name: "module".to_owned(),
        header: make_v8_element_header("module"),
        data: MODULE.to_vec(),
    }])
    .unwrap();
    tree.put("Catalogs/C/Forms/F/Ext/Form.bin", bin);

    let objects = tree.read();
    let form = objects
        .objects
        .values()
        .find(|object| object.uuid == FORM)
        .expect("the form");
    assert_eq!(form.ext.get("Module.bsl"), Some(&MODULE.to_vec()));
    assert!(!form.ext.contains_key("FormLayout.bin"));
}

#[test]
fn a_broken_form_bin_is_ignored() {
    let tree = Tree::new("broken");
    tree.put("Catalogs/C.xml", catalog(""));
    tree.put("Catalogs/C/Forms/F.xml", form());
    tree.put("Catalogs/C/Forms/F/Ext/Form.bin", b"not a container");

    let objects = tree.read();
    let form = objects
        .objects
        .values()
        .find(|object| object.uuid == FORM)
        .expect("the form");
    assert!(!form.ext.contains_key("Module.bsl"));
    assert!(!form.ext.contains_key("FormLayout.bin"));
}

#[test]
fn a_plain_object_does_not_get_form_parts() {
    let mut ext = BTreeMap::new();
    ext.insert("Form.bin".to_owned(), LAYOUT.to_vec());
    add_form_parts("Catalog", &mut ext);
    assert!(!ext.contains_key("Module.bsl"));
    assert!(!ext.contains_key("FormLayout.bin"));
}

#[test]
fn a_command_folder_becomes_a_command_object() {
    let tree = Tree::new("command");
    tree.put("Catalogs/C.xml", catalog(&command(COMMAND, "Open")));
    tree.put(
        "Catalogs/C/Commands/Open/Ext/CommandModule.bsl",
        b"Procedure Open()\r\nEndProcedure\r\n",
    );

    let objects = tree.read();
    let command = objects
        .objects
        .values()
        .find(|object| object.kind == "Command")
        .expect("the command object");
    assert_eq!(command.name, "Catalog.C.Command.Open");
    assert_eq!(command.uuid, COMMAND);
    assert!(command.ext.contains_key("CommandModule.bsl"));
}

#[test]
fn a_command_without_a_descriptor_child_is_skipped() {
    let tree = Tree::new("command-no-child");
    tree.put("Catalogs/C.xml", catalog(""));
    tree.put("Catalogs/C/Commands/Open/Ext/CommandModule.bsl", MODULE);

    let objects = tree.read();
    assert!(
        objects
            .objects
            .values()
            .all(|object| object.kind != "Command")
    );
}

#[test]
fn a_command_without_a_uuid_is_skipped() {
    let tree = Tree::new("command-no-uuid");
    tree.put("Catalogs/C.xml", catalog(&command("", "Open")));
    tree.put("Catalogs/C/Commands/Open/Ext/CommandModule.bsl", MODULE);

    let objects = tree.read();
    assert!(
        objects
            .objects
            .values()
            .all(|object| object.kind != "Command")
    );
}

#[test]
fn a_command_folder_without_a_module_is_skipped() {
    let tree = Tree::new("command-no-module");
    tree.put("Catalogs/C.xml", catalog(&command(COMMAND, "Open")));
    tree.put("Catalogs/C/Commands/Open/Ext/.keep", "");

    let objects = tree.read();
    assert!(
        objects
            .objects
            .values()
            .all(|object| object.kind != "Command")
    );
}

#[test]
fn commands_of_several_owners_keep_their_prefix() {
    let tree = Tree::new("command-owners");
    tree.put("Catalogs/C.xml", catalog(&command(COMMAND, "Open")));
    tree.put(
        "Catalogs/C/Commands/Open/Ext/CommandModule.bsl",
        b"Procedure Open()\r\nEndProcedure\r\n",
    );
    tree.put(
        "Reports/R.xml",
        object("Report", "cccccccc-0000-4000-8000-000000000001", "R", ""),
    );
    tree.put(
        "Reports/R/Commands/Close/Ext/CommandModule.bsl",
        b"Procedure Close()\r\nEndProcedure\r\n",
    );

    let objects = tree.read();
    let names = objects
        .objects
        .values()
        .filter(|object| object.kind == "Command")
        .map(|object| object.name.as_str())
        .collect::<Vec<_>>();
    assert!(names.contains(&"Catalog.C.Command.Open"));
}

#[test]
fn the_configuration_ext_is_read_from_the_root() {
    let tree = Tree::new("root-ext");
    tree.put("Ext/ManagedApplicationModule.bsl", MODULE);
    let ext = configuration_ext(&tree.root);
    assert_eq!(
        ext.get("ManagedApplicationModule.bsl"),
        Some(&MODULE.to_vec())
    );
}

#[test]
fn merge_exported_attaches_bodies_and_commands() {
    let tree = Tree::new("merge");
    tree.put("Ext/Help.xml", b"<Help/>");
    let mut objects = ConfigurationObjects::default();
    let configuration = TreeObject::named(
        "Configuration".to_owned(),
        "Configuration".to_owned(),
        Element {
            name: "Configuration".to_owned(),
            ..Element::default()
        },
    );
    objects
        .objects
        .insert("Configuration".to_owned(), configuration);

    let mut exported = ConfigurationObjects::default();
    let mut command = TreeObject::named(
        "Catalogs/C/Commands/Open.xml".to_owned(),
        "Catalog.C.Command.Open".to_owned(),
        Element {
            name: "Command".to_owned(),
            ..Element::default()
        },
    );
    command
        .ext
        .insert("CommandModule.bsl".to_owned(), MODULE.to_vec());
    exported.objects.insert(command.rel.clone(), command);

    merge_exported(&mut objects, exported, &tree.root);
    assert!(
        objects
            .objects
            .values()
            .any(|object| { object.kind == "Command" && object.name == "Catalog.C.Command.Open" })
    );
    let configuration = objects
        .objects
        .values()
        .find(|object| object.kind == "Configuration")
        .expect("the configuration");
    assert_eq!(
        configuration.ext.get("Help.xml"),
        Some(&b"<Help/>".to_vec())
    );
}

#[test]
fn a_form_that_only_gained_the_default_behaviour_is_unchanged() {
    let mut before = BTreeMap::new();
    before.insert("Form.xml".to_owned(), b"<Form>\n</Form>".to_vec());
    let mut after = BTreeMap::new();
    after.insert(
        "Form.xml".to_owned(),
        b"<Form>\n\t\t\t<Behavior>Usual</Behavior>\n</Form>".to_vec(),
    );
    add_form_parts("Form", &mut before);
    add_form_parts("Form", &mut after);
    assert_eq!(before.get("FormLayout.bin"), after.get("FormLayout.bin"));
}

fn object_with(kind: &str, uuid: &str) -> (ConfigurationObjects, TreeObject) {
    let mut object = TreeObject::named(
        format!("{kind}.X"),
        format!("{kind}.X"),
        Element {
            name: kind.to_owned(),
            ..Element::default()
        },
    );
    object.uuid = uuid.to_owned();
    object.kind = kind.to_owned();
    let mut objects = ConfigurationObjects::default();
    objects.objects.insert(object.rel.clone(), object.clone());
    (objects, object)
}

#[test]
fn a_configuration_body_row_attaches_to_the_configuration() {
    let (objects, object) = object_with("Configuration", "00000000-0000-0000-0000-000000000001");
    let bytes = b"\xef\xbb\xbf{1,0,2}";
    let packed = ibcmd_module_blob::deflate_raw(bytes).unwrap();
    let bodies = read_archive_bodies(
        &objects,
        [("00000000-0000-0000-0000-000000000002.8", packed.as_slice())],
    );
    assert_eq!(
        bodies
            .get(&object.uuid)
            .and_then(|files| files.get("HomePageWorkArea.bin"))
            .map(Vec::as_slice),
        Some(bytes.as_slice())
    );
}

#[test]
fn a_module_row_becomes_the_bsl_text() {
    let (objects, object) = object_with("CommonModule", "aaaaaaaa-0000-4000-8000-000000000002");
    let text = "Процедура Тест() КонецПроцедуры\r\n".as_bytes();
    let packed = ibcmd_module_blob::pack_module_blob_bytes_base_free(text, None)
        .unwrap()
        .blob;
    let name = format!("{}.0", object.uuid);
    let bodies = read_archive_bodies(&objects, [(name.as_str(), packed.as_slice())]);
    assert_eq!(
        bodies
            .get(&object.uuid)
            .and_then(|files| files.get("Module.bsl"))
            .map(Vec::as_slice),
        Some(text)
    );
}

#[test]
fn a_picture_row_keeps_its_bytes() {
    let (objects, object) = object_with("CommonPicture", "aaaaaaaa-0000-4000-8000-000000000003");
    let bytes = b"\xef\xbb\xbf{1,{0,0,-1,-1}}";
    let packed = ibcmd_module_blob::deflate_raw(bytes).unwrap();
    let name = format!("{}.0", object.uuid);
    let bodies = read_archive_bodies(&objects, [(name.as_str(), packed.as_slice())]);
    assert_eq!(
        bodies
            .get(&object.uuid)
            .and_then(|files| files.get("Picture.bin"))
            .map(Vec::as_slice),
        Some(bytes.as_slice())
    );
}

#[test]
fn an_interface_row_becomes_the_interface_body() {
    let (objects, object) = object_with("Interface", "aaaaaaaa-0000-4000-8000-000000000001");
    let bytes = b"; interface\r\n";
    let packed = ibcmd_module_blob::deflate_raw(bytes).unwrap();
    let name = format!("{}.0", object.uuid);
    let bodies = undecoded_body_files(&objects, [(name.as_str(), packed.as_slice())]);
    assert_eq!(
        bodies
            .get(&object.uuid)
            .and_then(|files| files.get("Interface.bin"))
            .map(Vec::as_slice),
        Some(bytes.as_slice())
    );
}

#[test]
fn a_decoded_role_is_not_kept_as_an_interface_body() {
    let (objects, object) = object_with("Catalog", "bbbbbbbb-0000-4000-8000-000000000001");
    let packed = ibcmd_module_blob::deflate_raw(b"module").unwrap();
    let name = format!("{}.0", object.uuid);
    let bodies = undecoded_body_files(&objects, [(name.as_str(), packed.as_slice())]);
    assert!(bodies.is_empty());
}

#[test]
fn an_unknown_owner_is_ignored() {
    let (objects, _) = object_with("Interface", "aaaaaaaa-0000-4000-8000-000000000002");
    let packed = ibcmd_module_blob::deflate_raw(b"x").unwrap();
    let bodies = undecoded_body_files(
        &objects,
        [("cccccccc-0000-4000-8000-000000000001.0", packed.as_slice())],
    );
    assert!(bodies.is_empty());
}

#[test]
fn a_broken_interface_row_keeps_its_packed_bytes() {
    let (objects, object) = object_with("Interface", "aaaaaaaa-0000-4000-8000-000000000003");
    let name = format!("{}.0", object.uuid);
    let bodies = undecoded_body_files(&objects, [(name.as_str(), b"not deflate".as_slice())]);
    assert_eq!(
        bodies
            .get(&object.uuid)
            .and_then(|files| files.get("Interface.bin"))
            .map(Vec::as_slice),
        Some(b"not deflate".as_slice())
    );
}
