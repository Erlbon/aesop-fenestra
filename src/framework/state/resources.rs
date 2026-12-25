use crate::framework::reachability::Pass;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use crate::binary_xml::XmlEvent;
use crate::resource_table::ResourcePrimitive;

const FIRST_DESCRIPTOR: i32 = 3;

pub(crate) struct ResourcesState {
    pub(crate) themes: HashMap<String, RuntimeTheme>,
    pub(crate) typed_arrays: HashMap<String, RuntimeTypedArray>,
    pub(crate) xml_parsers: HashMap<String, XmlParserState>,
    pub(crate) xml_parser_attr_resource_ids: HashMap<String, Vec<Vec<u32>>>,
    pub(crate) asset_fds: HashMap<String, AssetFdState>,
    pub(crate) file_descriptors: HashMap<String, AssetFdState>,
    pub(crate) writable_fd_paths: HashMap<String, String>,
    pub(crate) open_files: HashMap<String, OpenFile>,
    pub(crate) next_descriptor: i32,
    pub(crate) open_directories: HashMap<i32, VecDeque<String>>,
    pub(crate) current_ui_mode: Option<i32>,
    pub(crate) explicit_ui_mode_override: bool,
}

impl ResourcesState {
    pub(crate) fn take_descriptor(&mut self) -> i32 {
        self.next_descriptor += 1;
        self.next_descriptor - 1
    }

    pub(crate) fn new() -> Self {
        Self {
            themes: HashMap::new(),
            typed_arrays: HashMap::new(),
            xml_parsers: HashMap::new(),
            xml_parser_attr_resource_ids: HashMap::new(),
            asset_fds: HashMap::new(),
            file_descriptors: HashMap::new(),
            writable_fd_paths: HashMap::new(),
            open_files: HashMap::new(),
            next_descriptor: FIRST_DESCRIPTOR,
            open_directories: HashMap::new(),
            current_ui_mode: None,
            explicit_ui_mode_override: false,
        }
    }
}

pub(crate) enum OpenFile {
    Stored(std::fs::File),
    Made(std::io::Cursor<Vec<u8>>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AssetFdState {
    pub(crate) asset_path: String,
    pub(crate) bytes: Arc<[u8]>,
    pub(crate) closed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RuntimeTheme {
    pub(crate) styles: Vec<RuntimeThemeStyle>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RuntimeThemeStyle {
    pub(crate) resource_id: u32,
    pub(crate) force: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RuntimeTypedArray {
    pub(crate) values: HashMap<i32, ResourcePrimitive>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct XmlParserState {
    pub(crate) resource_id: i32,
    pub(crate) events: Vec<XmlEvent>,
    pub(crate) position: XmlParserPosition,
    pub(crate) closed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum XmlParserPosition {
    StartDocument,
    Event(usize),
    EndDocument,
}

impl ResourcesState {
    pub(crate) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            themes,
            typed_arrays,
            xml_parsers,
            xml_parser_attr_resource_ids,
            asset_fds,
            file_descriptors,
            writable_fd_paths,
            open_files: _,
            next_descriptor: _,
            open_directories: _,
            current_ui_mode: _,
            explicit_ui_mode_override: _,
        } = self;
        pass.owned_plain(themes);
        pass.owned_plain(typed_arrays);
        pass.owned_plain(xml_parsers);
        pass.owned_plain(xml_parser_attr_resource_ids);
        pass.owned_plain(asset_fds);
        pass.owned_plain(file_descriptors);
        pass.owned_plain(writable_fd_paths);
    }
}
