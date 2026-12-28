use std::collections::{BTreeMap, BTreeSet};

use crate::apk::CachedApk;
#[cfg(test)]
use crate::binary_xml::XmlEndElement;
use crate::binary_xml::{XmlAttribute, XmlEvent, XmlStartElement, XmlValue};
use crate::dex_run::DexViewSnapshot;
use crate::error::{FenestraError, Result};
use crate::resource_table::{self, ResourceFile};

const MAX_INCLUDE_DEPTH: usize = 16;
const MAX_RENDERED_TREE_LINES_PER_LAYOUT: usize = 24;
const MATCH_PARENT: i32 = -1;
const WRAP_CONTENT: i32 = -2;
const DEFAULT_TEXT_HEIGHT: u32 = 28;
const DEFAULT_IMAGE_HEIGHT: u32 = 120;
const DEFAULT_PROGRESS_HEIGHT: u32 = 32;
const DEFAULT_VIEW_HEIGHT: u32 = 44;
const DEFAULT_TEXT_SIZE: u32 = 16;
const ANDROID_VIEW_VISIBLE: i32 = 0;
const ANDROID_VIEW_INVISIBLE: i32 = 4;
const ANDROID_VIEW_GONE: i32 = 8;

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutRenderSummary {
    pub lines: Vec<String>,
    pub text_elements: Vec<LayoutTextElement>,
    pub view_visibilities: Vec<LayoutViewVisibility>,
    pub scrollable_view_ids: BTreeSet<u32>,
    pub placed_views: Vec<(i32, [i32; 4])>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutTextElement {
    pub text: String,
    pub kind: LayoutTextKind,
    pub view_id: Option<u32>,
    pub on_click: Option<String>,
    pub drawable_resource_id: Option<u32>,
    pub drawable_padding: u32,
    pub drawable_tint: Option<LayoutDrawableTint>,
    pub drawable_center_inside: bool,
    pub drawable: Option<LayoutDrawable>,
    pub text_size: Option<u32>,
    pub text_padding_left: u32,
    pub text_padding_right: u32,
    pub text_color: Option<u32>,
    pub background_color: Option<u32>,
    pub background_corner_radius: u32,
    pub background_border_color: Option<u32>,
    pub background_border_width: u32,
    pub elevation_px: u32,
    pub alignment: LayoutTextAlignment,
    pub accessory: Option<crate::ui::ActivityTextAccessory>,
    pub editable: bool,
    pub enabled: bool,
    pub depth: usize,
    pub frame: Option<LayoutFrame>,
    pub clip: Option<LayoutFrame>,
    pub parent_clip: Option<LayoutFrame>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutDrawable {
    pub resource_id: u32,
    pub path: String,
    pub content: crate::ui::ActivityImageContent,
    pub tint_color: Option<u32>,
    pub center_inside: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutDrawableTint {
    Color(u32),
    Resource(u32),
    Attribute(u32),
}

pub use crate::theme::{LayoutTheme, LayoutThemeStyle};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutViewVisibility {
    pub view_id: u32,
    pub visibility: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutTextKind {
    Label,
    Button,
    Surface,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutTextAlignment {
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutFrame {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl LayoutFrame {
    pub(crate) fn right(self) -> i32 {
        self.x.saturating_add_unsigned(self.width)
    }

    pub(crate) fn bottom(self) -> i32 {
        self.y.saturating_add_unsigned(self.height)
    }

    // cite: frameworks-base Rect.java#intersect
    pub(crate) fn intersect(self, other: LayoutFrame) -> LayoutFrame {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        LayoutFrame {
            x,
            y,
            width: length_between(x, self.right().min(other.right())),
            height: length_between(y, self.bottom().min(other.bottom())),
        }
    }
}

pub(crate) fn length_between(start: i32, end: i32) -> u32 {
    end.saturating_sub(start).max(0).unsigned_abs()
}

mod content;
mod drawable;
mod measure;
mod projection;
mod resource;
mod tree;

pub(crate) use content::*;
pub(crate) use measure::*;
pub(crate) use projection::*;
pub(crate) use resource::*;
pub(crate) use tree::*;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::binary_xml::{XmlAttribute, XmlValue};

    #[test]
    fn snapshot_layout_ids_are_positive_and_unique() {
        let snapshot = DexViewSnapshot {
            content_layouts: vec![3, 1, -1],
            inflated_layouts: vec![3, 2, 0],
            theme_styles: Vec::new(),
            resource_sdk_version: 35,
            resource_ui_mode: 0,
            resource_display_width: 420,
            resource_display_height: 760,
            runtime_view_roots: Vec::new(),
            runtime_canvas_frames: Vec::new(),
            view_lookup_ids: Vec::new(),
            view_texts: Vec::new(),
            view_images: Vec::new(),
            view_text_cursors: Vec::new(),
            view_visibilities: Vec::new(),
            transparent_view_ids: Vec::new(),
            view_ids_to_place: Vec::new(),
            app_placed_children: Vec::new(),
            surface_view_ids: Vec::new(),
            window_wraps_content: false,
            view_enabled_states: Vec::new(),
            view_checked_states: Vec::new(),
            click_listeners: Vec::new(),
            declared_on_click_handlers: Vec::new(),
            adapter_rows: Vec::new(),
            dynamic_children: Vec::new(),
            container_layouts: Vec::new(),
            activity_overlays: Vec::new(),
            dialog_overlays: Vec::new(),
            windows: Vec::new(),
            action_bar_title: None,
            action_bar_nav_icon: None,
            action_bar_overflow_open: false,
            action_bar_present: false,
            action_bar_home_as_up: false,
            options_menu: Vec::new(),
        };

        assert_eq!(snapshot_layout_ids(&snapshot), vec![1, 2, 3]);
    }

    #[test]
    fn decodes_android_complex_dimensions_to_pixels() {
        assert_eq!(complex_dimension_to_px(0x0000_1001), 16);
        assert_eq!(complex_dimension_to_px(0x0000_0e02), 14);
    }

    #[test]
    fn maps_xml_visibility_to_android_runtime_visibility() {
        let tree = ViewNode {
            name: "TableRow".to_owned(),
            attributes: vec![
                view_attribute("id", XmlValue::Reference(0x7f0901cb)),
                view_attribute("visibility", XmlValue::Integer(2)),
            ],
            children: vec![ViewNode {
                name: "Button".to_owned(),
                attributes: vec![view_attribute("text", XmlValue::String("sin".to_owned()))],
                children: Vec::new(),
            }],
        };
        let mut visibilities = BTreeMap::new();
        let mut elements = Vec::new();

        collect_view_visibilities(&tree, &mut visibilities);
        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 100,
            },
            None,
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(visibilities.get(&0x7f0901cb), Some(&ANDROID_VIEW_GONE));
        assert!(elements.is_empty());
    }

    #[test]
    fn runtime_visibility_overrides_xml_visibility_before_rendering() {
        let mut tree = ViewNode {
            name: "TableRow".to_owned(),
            attributes: vec![
                view_attribute("id", XmlValue::Reference(0x7f0901cb)),
                view_attribute("visibility", XmlValue::Integer(2)),
            ],
            children: vec![ViewNode {
                name: "Button".to_owned(),
                attributes: vec![view_attribute("text", XmlValue::String("sin".to_owned()))],
                children: Vec::new(),
            }],
        };
        let mut runtime_visibilities = BTreeMap::new();
        let mut elements = Vec::new();

        runtime_visibilities.insert(0x7f0901cb, ANDROID_VIEW_VISIBLE);
        apply_runtime_visibility(&mut tree, &runtime_visibilities);
        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 100,
            },
            None,
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(
            elements,
            vec![LayoutTextElement {
                text: "sin".to_owned(),
                kind: LayoutTextKind::Button,
                view_id: None,
                on_click: None,
                drawable_resource_id: None,
                drawable_padding: 0,
                drawable_tint: None,
                drawable_center_inside: false,
                drawable: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: None,
                alignment: LayoutTextAlignment::Start,
                accessory: None,
                editable: false,
                enabled: true,
                depth: 1,
                frame: Some(LayoutFrame {
                    x: 0,
                    y: 0,
                    width: 200,
                    height: 28,
                }),
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }]
        );
    }

    #[test]
    fn formats_layout_summary_from_start_elements() {
        let resource = ResourceFile {
            resource_id: 0x7f0e0001,
            type_name: "layout".to_owned(),
            key_name: "main".to_owned(),
            path: "res/layout/main.xml".to_owned(),
        };
        let events = vec![
            XmlEvent::Start(XmlStartElement {
                name: "LinearLayout".to_owned(),
                namespace: None,
                attributes: Vec::new(),
            }),
            XmlEvent::Start(XmlStartElement {
                name: "TextView".to_owned(),
                namespace: None,
                attributes: Vec::new(),
            }),
            XmlEvent::End(XmlEndElement {
                name: "TextView".to_owned(),
                namespace: None,
            }),
        ];

        assert_eq!(
            format_layout_summary(&resource, &events),
            "layout 0x7f0e0001 main -> res/layout/main.xml root=LinearLayout elements=LinearLayout > TextView"
        );
    }

    #[test]
    fn builds_view_tree_from_start_and_end_events() {
        let events = vec![
            XmlEvent::Start(XmlStartElement {
                name: "LinearLayout".to_owned(),
                namespace: None,
                attributes: Vec::new(),
            }),
            XmlEvent::Start(XmlStartElement {
                name: "TextView".to_owned(),
                namespace: None,
                attributes: vec![XmlAttribute {
                    name: "text".to_owned(),
                    namespace: None,
                    value: XmlValue::String("Ready".to_owned()),
                }],
            }),
            XmlEvent::End(XmlEndElement {
                name: "TextView".to_owned(),
                namespace: None,
            }),
            XmlEvent::End(XmlEndElement {
                name: "LinearLayout".to_owned(),
                namespace: None,
            }),
        ];

        let tree = build_view_tree(&events, &[])
            .expect("tree should exist")
            .expect("tree should build");

        assert_eq!(tree.name, "LinearLayout");
        assert_eq!(tree.children.len(), 1);
        assert_eq!(tree.children[0].name, "TextView");
        assert_eq!(
            render_view_tree_lines(&tree, 8),
            vec![
                "view LinearLayout".to_owned(),
                "  view TextView text=Ready".to_owned()
            ]
        );
    }

    #[test]
    fn reads_include_layout_reference() {
        let node = ViewNode {
            name: "include".to_owned(),
            attributes: vec![view_attribute("layout", XmlValue::Reference(0x7f0e0001))],
            children: Vec::new(),
        };

        assert_eq!(
            include_layout_reference(&node).expect("include should resolve"),
            0x7f0e0001
        );
    }

    // cite: frameworks-base LayoutInflater.java#parseInclude
    #[test]
    fn include_id_and_visibility_replace_those_of_the_included_root() {
        let node = |name: &str, attributes| ViewNode {
            name: name.to_owned(),
            attributes,
            children: Vec::new(),
        };
        let mut root = node(
            "FrameLayout",
            vec![view_attribute("id", XmlValue::Reference(1))],
        );
        let include = node(
            "include",
            vec![
                view_attribute("id", XmlValue::Reference(2)),
                view_attribute("visibility", XmlValue::Integer(2)),
            ],
        );
        override_included_root(&mut root, &include);
        assert_eq!(root.attributes, include.attributes);
    }

    #[test]
    fn collects_visible_text_elements() {
        let tree = ViewNode {
            name: "LinearLayout".to_owned(),
            attributes: Vec::new(),
            children: vec![
                ViewNode {
                    name: "TextView".to_owned(),
                    attributes: vec![view_attribute(
                        "text",
                        XmlValue::String("Accept".to_owned()),
                    )],
                    children: Vec::new(),
                },
                ViewNode {
                    name: "TextView".to_owned(),
                    attributes: vec![
                        view_attribute("text", XmlValue::String("Hidden".to_owned())),
                        view_attribute("visibility", XmlValue::Integer(2)),
                    ],
                    children: Vec::new(),
                },
            ],
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 100,
            },
            None,
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(
            elements,
            vec![LayoutTextElement {
                text: "Accept".to_owned(),
                kind: LayoutTextKind::Label,
                view_id: None,
                on_click: None,
                drawable_resource_id: None,
                drawable_padding: 0,
                drawable_tint: None,
                drawable_center_inside: false,
                drawable: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: None,
                alignment: LayoutTextAlignment::Start,
                accessory: None,
                editable: false,
                enabled: true,
                depth: 1,
                frame: Some(LayoutFrame {
                    x: 0,
                    y: 0,
                    width: 200,
                    height: 28,
                }),
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }]
        );
    }

    #[test]
    fn collects_empty_text_attribute_as_text_element() {
        let tree = ViewNode {
            name: "LinearLayout".to_owned(),
            attributes: Vec::new(),
            children: vec![ViewNode {
                name: "EditText".to_owned(),
                attributes: vec![
                    view_attribute("id", XmlValue::Reference(0x7f09011b)),
                    view_attribute("text", XmlValue::String(String::new())),
                ],
                children: Vec::new(),
            }],
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 100,
            },
            None,
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(
            elements,
            vec![LayoutTextElement {
                text: String::new(),
                kind: LayoutTextKind::Label,
                view_id: Some(0x7f09011b),
                on_click: None,
                drawable_resource_id: None,
                drawable_padding: 0,
                drawable_tint: None,
                drawable_center_inside: false,
                drawable: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: None,
                alignment: LayoutTextAlignment::Start,
                accessory: None,
                editable: true,
                enabled: true,
                depth: 1,
                frame: Some(LayoutFrame {
                    x: 0,
                    y: 0,
                    width: 200,
                    height: 28,
                }),
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }]
        );
    }

    #[test]
    fn collects_identified_text_view_without_a_text_attribute() {
        let tree = ViewNode {
            name: "ScrollView".to_owned(),
            attributes: Vec::new(),
            children: vec![ViewNode {
                name: "TextView".to_owned(),
                attributes: vec![view_attribute("id", XmlValue::Reference(0x7f05_0021))],
                children: Vec::new(),
            }],
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 100,
            },
            None,
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(elements.len(), 1);
        assert_eq!(elements[0].view_id, Some(0x7f05_0021));
        assert_eq!(elements[0].text, "");
        assert_eq!(elements[0].kind, LayoutTextKind::Label);
    }

    #[test]
    fn does_not_collect_text_view_without_an_id() {
        let tree = ViewNode {
            name: "TextView".to_owned(),
            attributes: Vec::new(),
            children: Vec::new(),
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 100,
            },
            None,
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        assert!(elements.is_empty());
    }

    #[test]
    fn collects_image_button_elements_without_text() {
        let tree = ViewNode {
            name: "LinearLayout".to_owned(),
            attributes: Vec::new(),
            children: vec![ViewNode {
                name: "ImageButton".to_owned(),
                attributes: vec![
                    view_attribute("id", XmlValue::Reference(0x7f0900e1)),
                    view_attribute("src", XmlValue::Reference(0x7f0800aa)),
                    view_attribute("layout_width", XmlValue::Integer(WRAP_CONTENT)),
                    view_attribute("layout_height", XmlValue::Integer(WRAP_CONTENT)),
                ],
                children: Vec::new(),
            }],
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 100,
            },
            None,
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(
            elements,
            vec![LayoutTextElement {
                text: String::new(),
                kind: LayoutTextKind::Button,
                view_id: Some(0x7f0900e1),
                on_click: None,
                drawable_resource_id: Some(0x7f0800aa),
                drawable_padding: 0,
                drawable_tint: None,
                drawable_center_inside: false,
                drawable: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: None,
                alignment: LayoutTextAlignment::Start,
                accessory: None,
                editable: false,
                enabled: true,
                depth: 1,
                frame: Some(LayoutFrame {
                    x: 0,
                    y: 0,
                    width: DEFAULT_VIEW_HEIGHT,
                    height: DEFAULT_VIEW_HEIGHT,
                }),
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }]
        );
    }

    #[test]
    fn collects_image_view_elements_without_text() {
        let tree = ViewNode {
            name: "LinearLayout".to_owned(),
            attributes: Vec::new(),
            children: vec![ViewNode {
                name: "ImageView".to_owned(),
                attributes: vec![
                    view_attribute("id", XmlValue::Reference(0x7f090208)),
                    view_attribute("srcCompat", XmlValue::Reference(0x7f0800ab)),
                    view_attribute("layout_width", XmlValue::Integer(64)),
                    view_attribute("layout_height", XmlValue::Integer(48)),
                ],
                children: Vec::new(),
            }],
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 100,
            },
            None,
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(
            elements,
            vec![LayoutTextElement {
                text: String::new(),
                kind: LayoutTextKind::Label,
                view_id: Some(0x7f090208),
                on_click: None,
                drawable_resource_id: Some(0x7f0800ab),
                drawable_padding: 0,
                drawable_tint: None,
                drawable_center_inside: false,
                drawable: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: None,
                alignment: LayoutTextAlignment::Start,
                accessory: None,
                editable: false,
                enabled: true,
                depth: 1,
                frame: Some(LayoutFrame {
                    x: 0,
                    y: 0,
                    width: 64,
                    height: 48,
                }),
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }]
        );
    }

    #[test]
    fn collects_text_view_compound_left_drawable() {
        let tree = ViewNode {
            name: "LinearLayout".to_owned(),
            attributes: Vec::new(),
            children: vec![ViewNode {
                name: "TextView".to_owned(),
                attributes: vec![
                    view_attribute("id", XmlValue::Reference(0x7f090015)),
                    view_attribute("text", XmlValue::String("Donate".to_owned())),
                    view_attribute("drawableLeftCompat", XmlValue::Reference(0x7f080094)),
                    view_attribute("drawablePadding", XmlValue::Dimension(0x0000_1401)),
                    view_attribute("color", XmlValue::AttributeReference(0x7f0404b8)),
                    view_attribute("layout_width", XmlValue::Integer(MATCH_PARENT)),
                    view_attribute("layout_height", XmlValue::Integer(WRAP_CONTENT)),
                ],
                children: Vec::new(),
            }],
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 100,
            },
            None,
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(
            elements,
            vec![LayoutTextElement {
                text: "Donate".to_owned(),
                kind: LayoutTextKind::Label,
                view_id: Some(0x7f090015),
                on_click: None,
                drawable_resource_id: Some(0x7f080094),
                drawable_padding: 20,
                drawable_tint: Some(LayoutDrawableTint::Attribute(0x7f0404b8)),
                drawable_center_inside: false,
                drawable: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: None,
                alignment: LayoutTextAlignment::Start,
                accessory: None,
                editable: false,
                enabled: true,
                depth: 1,
                frame: Some(LayoutFrame {
                    x: 0,
                    y: 0,
                    width: 200,
                    height: 28,
                }),
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }]
        );
    }

    #[test]
    fn collects_text_color_from_active_theme_attribute() {
        let text_color_attr = 0x7f02_0000;
        let resources = style_resource_table(&[TestStyleResource {
            name: "AppTheme",
            parent: None,
            entries: vec![TestStyleEntry {
                name: text_color_attr,
                value_type: 0x1c,
                data: 0xff12_3456,
            }],
        }]);
        let theme = LayoutTheme {
            styles: vec![LayoutThemeStyle {
                resource_id: 0x7f01_0000,
                force: true,
            }],
            config: resource_table::ResourceResolutionConfig::default(),
        };
        let tree = ViewNode {
            name: "TextView".to_owned(),
            attributes: vec![
                view_attribute("text", XmlValue::String("Theme".to_owned())),
                view_attribute("textColor", XmlValue::AttributeReference(text_color_attr)),
            ],
            children: Vec::new(),
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 120,
                height: 44,
            },
            Some(&resources),
            Some(&theme),
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(elements[0].text_color, Some(0xff12_3456));
    }

    // cite: frameworks-base ResourceTypes.cpp#ResTable::Theme::getAttribute
    #[test]
    fn theme_color_attribute_chain_uses_aosp_twenty_reference_bound() {
        let mut entries = (0..21)
            .map(|index| TestStyleEntry {
                name: 0x7f04_0000 + index,
                value_type: 0x02,
                data: 0x7f04_0000 + index + 1,
            })
            .collect::<Vec<_>>();
        entries.push(TestStyleEntry {
            name: 0x7f04_0015,
            value_type: 0x1c,
            data: 0xff12_3456,
        });
        let resources = style_resource_table(&[TestStyleResource {
            name: "AppTheme",
            parent: None,
            entries,
        }]);
        let theme = LayoutTheme {
            styles: vec![LayoutThemeStyle {
                resource_id: 0x7f01_0000,
                force: true,
            }],
            config: resource_table::ResourceResolutionConfig::default(),
        };

        let boundary = resolve_layout_theme_color_attribute(&resources, Some(&theme), 0x7f04_0001)
            .expect("twenty theme attribute references should resolve");
        let error = resolve_layout_theme_color_attribute(&resources, Some(&theme), 0x7f04_0000)
            .expect_err("twenty-one theme attribute references should fail");

        assert_eq!(boundary, 0xff12_3456);
        assert!(error.to_string().contains("reference depth exceeded"));
    }

    // cite: frameworks-base ResourceTypes.cpp#ResTable::resolveReference
    #[test]
    fn configured_dimension_resource_aliases_use_aosp_bound_and_explicit_errors() {
        let names = (0..22)
            .map(|index| format!("dimension_{index:02}"))
            .collect::<Vec<_>>();
        let name_refs = names.iter().map(String::as_str).collect::<Vec<_>>();
        let mut default_entries = (0..21)
            .map(|index| (0x01, 0x7f01_0000 + index + 1))
            .collect::<Vec<_>>();
        default_entries.push((0x05, 0x0000_0801));
        let mut configured_entries = default_entries[..21].to_vec();
        configured_entries.push((0x05, 0x0000_1801));
        let resources = configured_test_resource_table(
            "dimen",
            &name_refs,
            &[],
            &default_entries,
            &configured_entries,
        );
        let theme = LayoutTheme {
            styles: Vec::new(),
            config: resource_table::ResourceResolutionConfig::android_with_display(
                35, 0, 1000, 600,
            ),
        };
        let mut cache = LayoutResolutionCache::default();
        let boundary = resolve_layout_dimension_resource_inner(
            &resources,
            Some(&theme),
            &mut cache,
            0x7f01_0001,
        )
        .expect("twenty configured dimension references should resolve");
        let depth_error = resolve_layout_dimension_resource_inner(
            &resources,
            Some(&theme),
            &mut cache,
            0x7f01_0000,
        )
        .expect_err("twenty-one configured dimension references should fail");

        let cycle_entries = [(0x01, 0x7f01_0001), (0x01, 0x7f01_0000)];
        let cycle_resources = configured_test_resource_table(
            "dimen",
            &["cycle_a", "cycle_b"],
            &[],
            &cycle_entries,
            &cycle_entries,
        );
        let cycle_error = resolve_layout_dimension_resource_inner(
            &cycle_resources,
            Some(&theme),
            &mut LayoutResolutionCache::default(),
            0x7f01_0000,
        )
        .expect_err("configured dimension cycle should fail");

        let missing_entries = [(0x01, 0x7f01_0001)];
        let missing_resources = configured_test_resource_table(
            "dimen",
            &["missing"],
            &[],
            &missing_entries,
            &missing_entries,
        );
        let missing_error = resolve_layout_dimension_resource_inner(
            &missing_resources,
            Some(&theme),
            &mut LayoutResolutionCache::default(),
            0x7f01_0000,
        )
        .expect_err("configured missing dimension alias should fail");

        assert_eq!(boundary, 24);
        assert!(depth_error.to_string().contains("exceeded 20 references"));
        assert!(cycle_error.to_string().contains("reference cycle"));
        assert!(missing_error
            .to_string()
            .contains("references missing resource"));
    }

    // cite: frameworks-base ResourceTypes.cpp#ResTable::Theme::getAttribute
    #[test]
    fn dimension_theme_attribute_aliases_use_aosp_bound_and_explicit_errors() {
        let mut entries = (0..21)
            .map(|index| TestStyleEntry {
                name: 0x7f04_0000 + index,
                value_type: 0x02,
                data: 0x7f04_0000 + index + 1,
            })
            .collect::<Vec<_>>();
        entries.extend([
            TestStyleEntry {
                name: 0x7f04_0015,
                value_type: 0x05,
                data: 0x0000_1801,
            },
            TestStyleEntry {
                name: 0x7f04_0100,
                value_type: 0x02,
                data: 0x7f04_0100,
            },
            TestStyleEntry {
                name: 0x7f04_0101,
                value_type: 0x02,
                data: 0x7f04_0102,
            },
        ]);
        let resources = style_resource_table(&[TestStyleResource {
            name: "AppTheme",
            parent: None,
            entries,
        }]);
        let theme = LayoutTheme {
            styles: vec![LayoutThemeStyle {
                resource_id: 0x7f01_0000,
                force: true,
            }],
            config: resource_table::ResourceResolutionConfig::android_with_display(
                35, 0, 1000, 600,
            ),
        };
        let resolve = |attribute_id| {
            resolve_layout_theme_dimension_attribute_cached(
                &resources,
                Some(&theme),
                &mut LayoutResolutionCache::default(),
                attribute_id,
            )
        };

        assert_eq!(
            resolve(0x7f04_0001).expect("twenty dimension attributes should resolve"),
            24
        );
        assert!(resolve(0x7f04_0000)
            .expect_err("twenty-one dimension attributes should fail")
            .to_string()
            .contains("exceeded 20 references"));
        assert!(resolve(0x7f04_0100)
            .expect_err("dimension attribute cycle should fail")
            .to_string()
            .contains("reference cycle"));
        assert!(resolve(0x7f04_0101)
            .expect_err("missing dimension attribute should fail")
            .to_string()
            .contains("references missing attribute"));
    }

    // cite: frameworks-base ResourceTypes.cpp#ResTable::resolveReference
    // cite: frameworks-base ColorStateList.java#inflate, onColorsChanged
    #[test]
    fn configured_color_state_list_aliases_use_aosp_bound_and_explicit_errors() {
        let names = (0..22)
            .map(|index| format!("color_{index:02}"))
            .collect::<Vec<_>>();
        let name_refs = names.iter().map(String::as_str).collect::<Vec<_>>();
        let mut default_entries = (0..21)
            .map(|index| (0x01, 0x7f01_0000 + index + 1))
            .collect::<Vec<_>>();
        default_entries.push((0x1c, 0xffff_0000));
        let mut configured_entries = default_entries[..21].to_vec();
        configured_entries.push((0x1c, 0xff00_ff00));
        let resources = configured_test_resource_table(
            "color",
            &name_refs,
            &[],
            &default_entries,
            &configured_entries,
        );
        let theme = LayoutTheme {
            styles: Vec::new(),
            config: resource_table::ResourceResolutionConfig::android_with_display(
                35, 0, 1000, 600,
            ),
        };
        let (apk_path, mut apk) = empty_test_apk("layout-color-alias");
        let boundary = test_resolve_color_primitive_with_state_lists(
            &mut apk,
            &resources,
            &theme,
            resource_table::ResourcePrimitive::Reference(0x7f01_0001),
        )
        .expect("twenty configured color references should resolve");
        let null_entries = [(0x01, 0x7f01_0001), (0x01, 0)];
        let null_resources = configured_test_resource_table(
            "color",
            &["null_alias", "null_value"],
            &[],
            &null_entries,
            &null_entries,
        );
        let null = test_resolve_color_primitive_with_state_lists(
            &mut apk,
            &null_resources,
            &theme,
            resource_table::ResourcePrimitive::Reference(0x7f01_0000),
        )
        .expect("aliased null color state-list reference should remain absent");
        let depth_error = test_resolve_color_primitive_with_state_lists(
            &mut apk,
            &resources,
            &theme,
            resource_table::ResourcePrimitive::Reference(0x7f01_0000),
        )
        .expect_err("twenty-one configured color references should fail");

        let cycle_entries = [(0x01, 0x7f01_0001), (0x01, 0x7f01_0000)];
        let cycle_resources = configured_test_resource_table(
            "color",
            &["cycle_a", "cycle_b"],
            &[],
            &cycle_entries,
            &cycle_entries,
        );
        let cycle_error = test_resolve_color_primitive_with_state_lists(
            &mut apk,
            &cycle_resources,
            &theme,
            resource_table::ResourcePrimitive::Reference(0x7f01_0000),
        )
        .expect_err("configured color cycle should fail");

        let missing_entries = [(0x01, 0x7f01_0001)];
        let missing_resources = configured_test_resource_table(
            "color",
            &["missing"],
            &[],
            &missing_entries,
            &missing_entries,
        );
        let missing_error = test_resolve_color_primitive_with_state_lists(
            &mut apk,
            &missing_resources,
            &theme,
            resource_table::ResourcePrimitive::Reference(0x7f01_0000),
        )
        .expect_err("configured missing color alias should fail");
        drop(apk);
        std::fs::remove_file(apk_path).expect("test APK should be removed");

        assert_eq!(boundary, Some(0xff00_ff00));
        assert_eq!(null, None);
        assert!(depth_error.to_string().contains("exceeded 20 references"));
        assert!(cycle_error.to_string().contains("reference cycle"));
        assert!(missing_error
            .to_string()
            .contains("references missing resource"));
    }

    // cite: frameworks-base ResourceTypes.cpp#ResTable::Theme::getAttribute
    // cite: frameworks-base ColorStateList.java#inflate, onColorsChanged
    #[test]
    fn color_state_list_attribute_cycle_and_missing_fail_explicitly() {
        let cycle_attribute = 0x7f04_0100;
        let missing_attribute = 0x7f04_0101;
        let resources = style_resource_table(&[TestStyleResource {
            name: "AppTheme",
            parent: None,
            entries: vec![TestStyleEntry {
                name: cycle_attribute,
                value_type: 0x02,
                data: cycle_attribute,
            }],
        }]);
        let theme = LayoutTheme {
            styles: vec![LayoutThemeStyle {
                resource_id: 0x7f01_0000,
                force: true,
            }],
            config: resource_table::ResourceResolutionConfig::android_with_display(
                35, 0, 1000, 600,
            ),
        };
        let (apk_path, mut apk) = empty_test_apk("layout-color-attribute");
        let cycle_error = test_resolve_color_primitive_with_state_lists(
            &mut apk,
            &resources,
            &theme,
            resource_table::ResourcePrimitive::Attribute(cycle_attribute),
        )
        .expect_err("color state-list attribute cycle should fail");
        let missing_error = test_resolve_color_primitive_with_state_lists(
            &mut apk,
            &resources,
            &theme,
            resource_table::ResourcePrimitive::Attribute(missing_attribute),
        )
        .expect_err("missing color state-list attribute should fail");
        drop(apk);
        std::fs::remove_file(apk_path).expect("test APK should be removed");

        assert!(cycle_error.to_string().contains("reference cycle"));
        assert!(missing_error
            .to_string()
            .contains("was not found in active theme"));
    }

    // cite: frameworks-base themes_material.xml#textColorPrimary
    // cite: frameworks-base ResourceTypes.cpp#ResTable::Theme::getAttribute
    #[test]
    fn default_text_color_alias_failure_propagates() {
        let cycle_attribute = 0x7f04_0100;
        let resources = style_resource_table(&[TestStyleResource {
            name: "AppTheme",
            parent: None,
            entries: vec![
                TestStyleEntry {
                    name: 0x0101_0036,
                    value_type: 0x02,
                    data: cycle_attribute,
                },
                TestStyleEntry {
                    name: cycle_attribute,
                    value_type: 0x02,
                    data: cycle_attribute,
                },
            ],
        }]);
        let theme = LayoutTheme {
            styles: vec![LayoutThemeStyle {
                resource_id: 0x7f01_0000,
                force: true,
            }],
            config: resource_table::ResourceResolutionConfig::android_with_display(
                35, 0, 1000, 600,
            ),
        };
        let (apk_path, mut apk) = empty_test_apk("layout-default-text-color");
        let error = resolve_theme_default_text_color(
            &mut apk,
            &resources,
            &theme,
            &mut LayoutResolutionCache::default(),
        )
        .expect_err("default text color alias failure should propagate");
        drop(apk);
        std::fs::remove_file(apk_path).expect("test APK should be removed");

        assert!(error.to_string().contains("reference cycle"));
    }

    // cite: frameworks-base GradientDrawable.java#applyTheme, updateGradientDrawableSolid
    #[test]
    fn gradient_drawable_shape_references_use_active_activity_theme() {
        let shape_color_attr = 0x7f02_0000;
        let resources = style_resource_table(&[TestStyleResource {
            name: "AppTheme",
            parent: None,
            entries: vec![TestStyleEntry {
                name: shape_color_attr,
                value_type: 0x1c,
                data: 0xff12_3456,
            }],
        }]);
        let theme = LayoutTheme {
            styles: vec![LayoutThemeStyle {
                resource_id: 0x7f01_0000,
                force: true,
            }],
            config: resource_table::ResourceResolutionConfig::android_with_display(
                35, 0, 1000, 600,
            ),
        };
        let events = vec![
            XmlEvent::Start(XmlStartElement {
                name: "shape".to_owned(),
                namespace: None,
                attributes: Vec::new(),
            }),
            XmlEvent::Start(XmlStartElement {
                name: "solid".to_owned(),
                namespace: None,
                attributes: vec![XmlAttribute {
                    name: "color".to_owned(),
                    namespace: None,
                    value: XmlValue::AttributeReference(shape_color_attr),
                }],
            }),
        ];

        let style = test_shape_drawable_style_from_events(&resources, &theme, &events)
            .expect("shape drawable should resolve")
            .expect("shape drawable should be recognized");

        assert_eq!(style.solid_color, Some(0xff12_3456));
    }

    // cite: frameworks-base StateListDrawable.java#inflateChildElements, indexOfStateSet
    #[test]
    fn a_state_list_background_is_the_shape_of_the_first_item_that_fits_a_view_at_rest() {
        let start = |name: &str, attribute: Option<(&str, XmlValue)>| {
            XmlEvent::Start(XmlStartElement {
                name: name.to_owned(),
                namespace: None,
                attributes: attribute
                    .into_iter()
                    .map(|(name, value)| XmlAttribute {
                        name: name.to_owned(),
                        namespace: None,
                        value,
                    })
                    .collect(),
            })
        };
        let solid = |color| start("solid", Some(("color", XmlValue::Color(color))));
        let events = [
            start("selector", None),
            start("item", Some(("state_pressed", XmlValue::Boolean(true)))),
            start("shape", None),
            solid(0xffff_0000),
            start("item", None),
            start("shape", None),
            solid(0xff12_3456),
            start("item", None),
            start("shape", None),
            solid(0xff00_ff00),
        ];
        let theme = LayoutTheme {
            styles: Vec::new(),
            config: resource_table::ResourceResolutionConfig::android_with_display(35, 0, 420, 760),
        };

        let style =
            test_shape_drawable_style_from_events(&style_resource_table(&[]), &theme, &events)
                .unwrap()
                .unwrap();

        assert_eq!(style.solid_color, Some(0xff12_3456));
    }

    #[test]
    fn collects_text_color_from_framework_color_resource() {
        let resources = Vec::new();
        let tree = ViewNode {
            name: "TextView".to_owned(),
            attributes: vec![
                view_attribute("text", XmlValue::String("Framework".to_owned())),
                view_attribute("textColor", XmlValue::Reference(0x0106_0047)),
            ],
            children: Vec::new(),
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 120,
                height: 44,
            },
            Some(&resources),
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(elements[0].text_color, Some(0xffdc_e2f9));
    }

    #[test]
    fn collects_text_and_background_colors_from_node_style() {
        let resources = style_resource_table(&[
            TestStyleResource {
                name: "UnusedTheme",
                parent: None,
                entries: Vec::new(),
            },
            TestStyleResource {
                name: "ButtonStyle",
                parent: None,
                entries: vec![
                    TestStyleEntry {
                        name: 0x0101_0098,
                        value_type: 0x1c,
                        data: 0xff22_2222,
                    },
                    TestStyleEntry {
                        name: 0x0101_047d,
                        value_type: 0x1c,
                        data: 0xff33_3333,
                    },
                ],
            },
        ]);
        let theme = LayoutTheme {
            styles: Vec::new(),
            config: resource_table::ResourceResolutionConfig::default(),
        };
        let tree = ViewNode {
            name: "Button".to_owned(),
            attributes: vec![
                view_attribute("text", XmlValue::String("Styled".to_owned())),
                view_attribute("style", XmlValue::Reference(0x7f01_0001)),
            ],
            children: Vec::new(),
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 120,
                height: 44,
            },
            Some(&resources),
            Some(&theme),
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(elements[0].text_color, Some(0xff22_2222));
        assert_eq!(elements[0].background_color, Some(0xff33_3333));
    }

    #[test]
    fn collects_background_only_view_color() {
        let resources = Vec::new();
        let tree = ViewNode {
            name: "View".to_owned(),
            attributes: vec![
                view_attribute("id", XmlValue::Reference(0x7f09_0240)),
                view_attribute("background", XmlValue::Color(0xff12_3456)),
            ],
            children: Vec::new(),
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 120,
            },
            Some(&resources),
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(
            elements,
            vec![LayoutTextElement {
                text: String::new(),
                kind: LayoutTextKind::Label,
                view_id: Some(0x7f09_0240),
                on_click: None,
                drawable_resource_id: None,
                drawable_padding: 0,
                drawable_tint: None,
                drawable_center_inside: false,
                drawable: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: Some(0xff12_3456),
                alignment: LayoutTextAlignment::Start,
                accessory: None,
                editable: false,
                enabled: true,
                depth: 0,
                frame: Some(LayoutFrame {
                    x: 0,
                    y: 0,
                    width: 200,
                    height: 120,
                }),
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }]
        );
    }

    #[test]
    fn style_background_drawable_is_not_treated_as_color() {
        let resources = style_with_drawable_background_resource_table();
        let theme = LayoutTheme {
            styles: Vec::new(),
            config: resource_table::ResourceResolutionConfig::default(),
        };

        let color =
            resolve_style_color_attribute(&resources, Some(&theme), 0x7f01_0000, "background")
                .expect("style background should resolve");

        assert_eq!(color, None);
    }

    #[test]
    fn theme_attribute_drawable_background_is_not_treated_as_color() {
        let background_attr = 0x7f04_0000;
        let resources = style_with_drawable_background_resource_table();
        let theme = LayoutTheme {
            styles: vec![LayoutThemeStyle {
                resource_id: 0x7f01_0001,
                force: true,
            }],
            config: resource_table::ResourceResolutionConfig::default(),
        };
        let mut cache = LayoutResolutionCache::default();
        let primitive = resource_table::ResourcePrimitive::Attribute(background_attr);

        assert!(
            primitive_is_drawable_reference(&resources, &theme, &mut cache, &primitive)
                .expect("attribute drawable reference should resolve")
        );
    }

    #[test]
    fn collects_image_view_background_drawable_without_using_background_tint_as_image_tint() {
        let tree = ViewNode {
            name: "LinearLayout".to_owned(),
            attributes: Vec::new(),
            children: vec![ViewNode {
                name: "ImageView".to_owned(),
                attributes: vec![
                    view_attribute("id", XmlValue::Reference(0x7f090010)),
                    view_attribute("background", XmlValue::Reference(0x7f0800a0)),
                    view_attribute("backgroundTint", XmlValue::AttributeReference(0x7f0404b8)),
                    view_attribute("layout_width", XmlValue::Integer(WRAP_CONTENT)),
                    view_attribute("layout_height", XmlValue::Integer(WRAP_CONTENT)),
                ],
                children: Vec::new(),
            }],
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 100,
            },
            None,
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(
            elements,
            vec![LayoutTextElement {
                text: String::new(),
                kind: LayoutTextKind::Label,
                view_id: Some(0x7f090010),
                on_click: None,
                drawable_resource_id: Some(0x7f0800a0),
                drawable_padding: 0,
                drawable_tint: None,
                drawable_center_inside: false,
                drawable: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: None,
                alignment: LayoutTextAlignment::Start,
                accessory: None,
                editable: false,
                enabled: true,
                depth: 1,
                frame: Some(LayoutFrame {
                    x: 0,
                    y: 0,
                    width: DEFAULT_VIEW_HEIGHT,
                    height: 100,
                }),
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }]
        );
    }

    // cite: frameworks-base ResourceTypes.cpp#ResTable::getResource
    #[test]
    fn resource_types_background_drawable_resolution_errors_are_not_missing_images() {
        let node = ViewNode {
            name: "ImageView".to_owned(),
            attributes: vec![view_attribute(
                "background",
                XmlValue::Reference(0x7f01_0000),
            )],
            children: Vec::new(),
        };

        let error = image_drawable_resource_id(
            &node,
            Some(&[0]),
            resource_table::ResourceResolutionConfig::android_with_display(35, 0, 1000, 600),
        )
        .expect_err("malformed selected resource table should propagate");

        assert!(error.to_string().contains("resource table header"));
    }

    #[test]
    fn image_button_background_tint_does_not_tint_image_or_paint_drawable_background() {
        let resources = style_with_drawable_background_resource_table();
        let tree = ViewNode {
            name: "ImageButton".to_owned(),
            attributes: vec![
                view_attribute("id", XmlValue::Reference(0x7f09_0030)),
                view_attribute("src", XmlValue::Reference(0x7f02_0000)),
                view_attribute("background", XmlValue::Reference(0x7f02_0000)),
                view_attribute("backgroundTint", XmlValue::Color(0xff00_0000)),
            ],
            children: Vec::new(),
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 48,
                height: 56,
            },
            Some(&resources),
            None,
            &mut elements,
        )
        .expect("image button should collect");

        assert_eq!(elements.len(), 1);
        assert_eq!(elements[0].drawable_resource_id, Some(0x7f02_0000));
        assert_eq!(elements[0].drawable_tint, None);
        assert_eq!(elements[0].background_color, None);
    }

    #[test]
    fn regular_button_style_background_tint_paints_drawable_background() {
        let resources = style_with_drawable_background_resource_table();
        let theme = LayoutTheme {
            styles: Vec::new(),
            config: resource_table::ResourceResolutionConfig::default(),
        };
        let tree = ViewNode {
            name: "Button".to_owned(),
            attributes: vec![
                view_attribute("text", XmlValue::String("OK".to_owned())),
                view_attribute("style", XmlValue::Reference(0x7f01_0000)),
            ],
            children: Vec::new(),
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 80,
                height: 44,
            },
            Some(&resources),
            Some(&theme),
            &mut elements,
        )
        .expect("button should collect");

        assert_eq!(elements.len(), 1);
        assert_eq!(elements[0].background_color, Some(0xff12_3456));
    }

    // cite: frameworks-base Button.java#getButtonDefaultStyleAttr
    // cite: frameworks-base public-final.xml#buttonStyle, background
    #[test]
    fn unstyled_button_takes_background_from_theme_button_style_aosp_default_style_attr() {
        let resources = style_resource_table(&[
            TestStyleResource {
                name: "AppTheme",
                parent: None,
                entries: vec![TestStyleEntry {
                    name: 0x0101_0048,
                    value_type: 0x01,
                    data: 0x7f01_0001,
                }],
            },
            TestStyleResource {
                name: "ButtonStyle",
                parent: None,
                entries: vec![TestStyleEntry {
                    name: 0x0101_00d4,
                    value_type: 0x1c,
                    data: 0xffd2_d2d2,
                }],
            },
        ]);
        let theme = LayoutTheme {
            styles: vec![LayoutThemeStyle {
                resource_id: 0x7f01_0000,
                force: true,
            }],
            config: resource_table::ResourceResolutionConfig::default(),
        };
        let tree = ViewNode {
            name: "Button".to_owned(),
            attributes: vec![view_attribute("text", XmlValue::String("New".to_owned()))],
            children: Vec::new(),
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 80,
                height: 44,
            },
            Some(&resources),
            Some(&theme),
            &mut elements,
        )
        .expect("button should collect");

        assert_eq!(elements.len(), 1);
        assert_eq!(elements[0].background_color, Some(0xffd2_d2d2));
    }

    // cite: frameworks-base ViewGroup.java#dispatchDraw, buildOrderedChildList
    #[test]
    fn container_subtree_end_precedes_later_siblings_aosp_child_draw_order() {
        let container = ViewNode {
            name: "LinearLayout".to_owned(),
            attributes: vec![view_attribute("id", XmlValue::Reference(0x7f09_0001))],
            children: Vec::new(),
        };
        let later_sibling = ViewNode {
            name: "Button".to_owned(),
            attributes: vec![
                view_attribute("id", XmlValue::Reference(0x7f09_0002)),
                view_attribute("text", XmlValue::String("Menu".to_owned())),
            ],
            children: Vec::new(),
        };
        let tree = ViewNode {
            name: "FrameLayout".to_owned(),
            attributes: Vec::new(),
            children: vec![container, later_sibling],
        };
        let mut elements = Vec::new();
        let mut subtree_ends = BTreeMap::new();

        collect_text_elements_recording_subtree_ends(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 200,
            },
            None,
            None,
            &mut LayoutResolutionCache::default(),
            &mut elements,
            &mut subtree_ends,
        )
        .expect("elements should collect");

        let menu_index = elements
            .iter()
            .position(|element| element.view_id == Some(0x7f09_0002))
            .expect("menu element");
        assert_eq!(subtree_ends.get(&0x7f09_0001), Some(&menu_index));
        assert_eq!(subtree_ends.get(&0x7f09_0002), Some(&elements.len()));
    }

    #[test]
    fn image_button_style_background_tint_does_not_paint_drawable_background() {
        let resources = style_with_drawable_background_resource_table();
        let theme = LayoutTheme {
            styles: Vec::new(),
            config: resource_table::ResourceResolutionConfig::default(),
        };
        let tree = ViewNode {
            name: "ImageButton".to_owned(),
            attributes: vec![
                view_attribute("id", XmlValue::Reference(0x7f09_0030)),
                view_attribute("src", XmlValue::Reference(0x7f02_0000)),
                view_attribute("style", XmlValue::Reference(0x7f01_0000)),
            ],
            children: Vec::new(),
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 48,
                height: 56,
            },
            Some(&resources),
            Some(&theme),
            &mut elements,
        )
        .expect("image button should collect");

        assert_eq!(elements.len(), 1);
        assert_eq!(elements[0].background_color, None);
    }

    #[test]
    fn regular_button_color_attribute_can_paint_background() {
        let tree = ViewNode {
            name: "Button".to_owned(),
            attributes: vec![
                view_attribute("text", XmlValue::String("OK".to_owned())),
                view_attribute("color", XmlValue::Color(0xff12_3456)),
            ],
            children: Vec::new(),
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 80,
                height: 44,
            },
            Some(&[]),
            None,
            &mut elements,
        )
        .expect("button should collect");

        assert_eq!(elements.len(), 1);
        assert_eq!(elements[0].background_color, Some(0xff12_3456));
    }

    #[test]
    fn image_button_color_attribute_tints_without_painting_background() {
        let tree = ViewNode {
            name: "ImageButton".to_owned(),
            attributes: vec![
                view_attribute("id", XmlValue::Reference(0x7f09_0030)),
                view_attribute("src", XmlValue::Reference(0x7f02_0000)),
                view_attribute("color", XmlValue::Color(0xff00_0000)),
            ],
            children: Vec::new(),
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 48,
                height: 56,
            },
            Some(&[]),
            None,
            &mut elements,
        )
        .expect("image button should collect");

        assert_eq!(elements.len(), 1);
        assert_eq!(
            elements[0].drawable_tint,
            Some(LayoutDrawableTint::Color(0xff00_0000))
        );
        assert_eq!(elements[0].background_color, None);
    }

    #[test]
    fn collects_image_view_with_id_for_runtime_drawable_state() {
        let tree = ViewNode {
            name: "LinearLayout".to_owned(),
            attributes: Vec::new(),
            children: vec![ViewNode {
                name: "ImageView".to_owned(),
                attributes: vec![
                    view_attribute("id", XmlValue::Reference(0x7f090208)),
                    view_attribute("layout_width", XmlValue::Integer(64)),
                    view_attribute("layout_height", XmlValue::Integer(48)),
                ],
                children: Vec::new(),
            }],
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 100,
            },
            None,
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(
            elements,
            vec![LayoutTextElement {
                text: String::new(),
                kind: LayoutTextKind::Label,
                view_id: Some(0x7f090208),
                on_click: None,
                drawable_resource_id: None,
                drawable_padding: 0,
                drawable_tint: None,
                drawable_center_inside: false,
                drawable: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: None,
                alignment: LayoutTextAlignment::Start,
                accessory: None,
                editable: false,
                enabled: true,
                depth: 1,
                frame: Some(LayoutFrame {
                    x: 0,
                    y: 0,
                    width: 64,
                    height: 48,
                }),
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }]
        );
    }

    #[test]
    fn collects_text_alignment_from_gravity() {
        let tree = ViewNode {
            name: "LinearLayout".to_owned(),
            attributes: Vec::new(),
            children: vec![
                ViewNode {
                    name: "TextView".to_owned(),
                    attributes: vec![
                        view_attribute("text", XmlValue::String("Start".to_owned())),
                        view_attribute("gravity", XmlValue::Integer(3)),
                    ],
                    children: Vec::new(),
                },
                ViewNode {
                    name: "TextView".to_owned(),
                    attributes: vec![
                        view_attribute("text", XmlValue::String("Center".to_owned())),
                        view_attribute("gravity", XmlValue::Integer(1)),
                    ],
                    children: Vec::new(),
                },
                ViewNode {
                    name: "TextView".to_owned(),
                    attributes: vec![
                        view_attribute("text", XmlValue::String("End".to_owned())),
                        view_attribute("gravity", XmlValue::Integer(5)),
                    ],
                    children: Vec::new(),
                },
            ],
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 300,
                height: 120,
            },
            None,
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(elements[0].alignment, LayoutTextAlignment::Start);
        assert_eq!(elements[1].alignment, LayoutTextAlignment::Center);
        assert_eq!(elements[2].alignment, LayoutTextAlignment::End);
    }

    // cite: frameworks-base View.java#layout, setFrame
    // cite: frameworks-base ViewGroup.java#FLAG_CLIP_CHILDREN, drawChild
    #[test]
    fn children_placed_by_the_app_keep_its_bounds_take_taps_and_are_cut_off_at_their_parent() {
        const GROUP_ID: u32 = 0x7f0901f6;
        const PANEL_ID: u32 = 0x7f090099;
        let mut tree = ViewNode {
            name: "test.SlidingGroup".to_owned(),
            attributes: vec![view_attribute("id", XmlValue::Reference(GROUP_ID))],
            children: vec![ViewNode {
                name: "FrameLayout".to_owned(),
                attributes: vec![view_attribute("id", XmlValue::Reference(PANEL_ID))],
                children: vec![ViewNode {
                    name: "TextView".to_owned(),
                    attributes: vec![
                        view_attribute("text", XmlValue::String("handle".to_owned())),
                        view_attribute("layout_width", XmlValue::Integer(MATCH_PARENT)),
                        view_attribute("layout_height", XmlValue::Integer(MATCH_PARENT)),
                    ],
                    children: Vec::new(),
                }],
            }],
        };
        let places = BTreeMap::from([(PANEL_ID, [0, -300, 420, 41])]);
        place_app_children(&mut tree, &BTreeMap::from([(GROUP_ID, places)]));
        mark_views(&mut tree, &BTreeSet::from([PANEL_ID]), CLICK_LISTENER_ATTR);
        let group = LayoutFrame {
            x: 0,
            y: 198,
            width: 420,
            height: 562,
        };
        let mut elements = Vec::new();
        collect_text_elements(&tree, 0, group, None, None, &mut elements).unwrap();

        let panel = LayoutFrame {
            x: 0,
            y: -102,
            width: 420,
            height: 341,
        };
        assert_eq!(elements[0].view_id, Some(PANEL_ID));
        assert_eq!(elements[1].text, "handle");
        for element in &elements {
            assert_eq!(element.frame, Some(panel));
            assert_eq!(element.parent_clip, Some(group));
        }
    }

    // cite: androidx ConstraintLayout.java#onViewAdded, applyConstraintsFromLayoutParams, onLayout
    // cite: androidx Guideline.java#Guideline
    #[test]
    fn positions_constraint_layout_children_against_later_guidelines_and_refs() {
        let menu_id = 0x7f09014f;
        let guideline_id = 0x7f0900ff;
        let tree = ViewNode {
            name: "androidx.constraintlayout.widget.ConstraintLayout".to_owned(),
            attributes: Vec::new(),
            children: vec![
                ViewNode {
                    name: "HorizontalScrollView".to_owned(),
                    attributes: vec![
                        view_attribute("id", XmlValue::Reference(0x7f09011c)),
                        view_attribute("layout_width", XmlValue::Integer(MATCH_PARENT)),
                        view_attribute("layout_height", XmlValue::Integer(0)),
                        view_attribute(
                            "layout_constraintTop_toBottomOf",
                            XmlValue::Reference(menu_id),
                        ),
                        view_attribute(
                            "layout_constraintBottom_toTopOf",
                            XmlValue::Reference(guideline_id),
                        ),
                    ],
                    children: vec![ViewNode {
                        name: "EditText".to_owned(),
                        attributes: vec![
                            view_attribute("id", XmlValue::Reference(0x7f09011b)),
                            view_attribute("text", XmlValue::String(String::new())),
                            view_attribute("layout_width", XmlValue::Integer(WRAP_CONTENT)),
                            view_attribute("layout_height", XmlValue::Integer(MATCH_PARENT)),
                        ],
                        children: Vec::new(),
                    }],
                },
                ViewNode {
                    name: "androidx.constraintlayout.widget.Guideline".to_owned(),
                    attributes: vec![
                        view_attribute("id", XmlValue::Reference(guideline_id)),
                        view_attribute("visibility", XmlValue::Integer(8)),
                        view_attribute("orientation", XmlValue::Integer(0)),
                        view_attribute(
                            "layout_constraintGuide_percent",
                            XmlValue::Float(0.18_f32.to_bits()),
                        ),
                    ],
                    children: Vec::new(),
                },
                ViewNode {
                    name: "ImageButton".to_owned(),
                    attributes: vec![
                        view_attribute("id", XmlValue::Reference(menu_id)),
                        view_attribute("layout_width", XmlValue::Integer(WRAP_CONTENT)),
                        view_attribute("layout_height", XmlValue::Integer(WRAP_CONTENT)),
                        view_attribute("layout_margin", XmlValue::Integer(8)),
                        view_attribute("onClick", XmlValue::String("openAppMenu".to_owned())),
                        view_attribute("layout_constraintEnd_toEndOf", XmlValue::Integer(0)),
                        view_attribute("layout_constraintTop_toTopOf", XmlValue::Integer(0)),
                    ],
                    children: Vec::new(),
                },
            ],
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 1000,
                height: 1000,
            },
            None,
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        // cite: frameworks-base TextView.java#onMeasure
        let edit_text_width = crate::skia_renderer::measured_label_text_width("", 16.0);
        let menu_width = crate::skia_renderer::measured_label_text_width("...", 16.0);

        assert_eq!(
            elements,
            vec![
                LayoutTextElement {
                    text: String::new(),
                    kind: LayoutTextKind::Label,
                    view_id: Some(0x7f09011b),
                    on_click: None,
                    drawable_resource_id: None,
                    drawable_padding: 0,
                    drawable_tint: None,
                    drawable_center_inside: false,
                    drawable: None,
                    text_size: None,
                    text_padding_left: 0,
                    text_padding_right: 0,
                    text_color: None,
                    background_color: None,
                    alignment: LayoutTextAlignment::Start,
                    accessory: None,
                    editable: true,
                    enabled: true,
                    depth: 2,
                    frame: Some(LayoutFrame {
                        x: 0,
                        y: 52,
                        width: edit_text_width,
                        height: 128,
                    }),
                    parent_clip: None,
                    clip: None,
                    background_corner_radius: 0,
                    background_border_color: None,
                    background_border_width: 0,
                    elevation_px: 0,
                },
                LayoutTextElement {
                    text: "...".to_owned(),
                    kind: LayoutTextKind::Button,
                    view_id: Some(menu_id),
                    on_click: Some("openAppMenu".to_owned()),
                    drawable_resource_id: None,
                    drawable_padding: 0,
                    drawable_tint: None,
                    drawable_center_inside: false,
                    drawable: None,
                    text_size: None,
                    text_padding_left: 0,
                    text_padding_right: 0,
                    text_color: None,
                    background_color: None,
                    alignment: LayoutTextAlignment::Start,
                    accessory: None,
                    editable: false,
                    enabled: true,
                    depth: 1,
                    frame: Some(LayoutFrame {
                        x: 992 - menu_width as i32,
                        y: 8,
                        width: menu_width,
                        height: DEFAULT_VIEW_HEIGHT,
                    }),
                    parent_clip: None,
                    clip: None,
                    background_corner_radius: 0,
                    background_border_color: None,
                    background_border_width: 0,
                    elevation_px: 0,
                },
            ]
        );
    }

    // cite: frameworks-base LinearLayout.java#measureVertical, useExcessSpace
    // cite: androidx ConstraintLayout.java#onViewAdded, applyConstraintsFromLayoutParams, onLayout
    #[test]
    fn a_box_tied_only_at_its_top_is_as_tall_as_the_weighted_list_inside_it() {
        let sized = |name: &str, height: i32, children: Vec<ViewNode>| ViewNode {
            name: name.to_owned(),
            attributes: vec![view_attribute("layout_height", XmlValue::Integer(height))],
            children,
        };
        let mut list = sized("FrameLayout", 0, vec![sized("View", 900, Vec::new())]);
        list.attributes.push(view_attribute(
            "layout_weight",
            XmlValue::Float(1.0f32.to_bits()),
        ));
        let mut column = sized("LinearLayout", MATCH_PARENT, vec![list]);
        column
            .attributes
            .push(view_attribute("orientation", XmlValue::Integer(1)));
        let mut box_tied_at_top = sized("FrameLayout", 0, vec![column]);
        box_tied_at_top.attributes.push(view_attribute(
            "layout_constraintTop_toTopOf",
            XmlValue::Integer(0),
        ));
        let page = sized(
            "androidx.constraintlayout.widget.ConstraintLayout",
            WRAP_CONTENT,
            vec![box_tied_at_top],
        );

        assert_eq!(wrap_content_height(&page, 4096, 420), 900);
    }

    // cite: frameworks-base FrameLayout.java#onMeasure
    // cite: androidx ConstraintLayout.java#onViewAdded, applyConstraintsFromLayoutParams, onLayout
    #[test]
    fn a_card_is_as_tall_as_its_column_even_when_the_top_line_comes_last_in_the_file() {
        let line = |id: u32, height: i32, above: Option<u32>| ViewNode {
            name: "View".to_owned(),
            attributes: [
                view_attribute("id", XmlValue::Reference(id)),
                view_attribute("layout_width", XmlValue::Integer(MATCH_PARENT)),
                view_attribute("layout_height", XmlValue::Integer(height)),
            ]
            .into_iter()
            .chain(above.map(|above| {
                view_attribute(
                    "layout_constraintTop_toBottomOf",
                    XmlValue::Reference(above),
                )
            }))
            .collect(),
            children: Vec::new(),
        };
        let card = ViewNode {
            name: "androidx.cardview.widget.CardView".to_owned(),
            attributes: Vec::new(),
            children: vec![ViewNode {
                name: "androidx.constraintlayout.widget.ConstraintLayout".to_owned(),
                attributes: vec![view_attribute(
                    "layout_height",
                    XmlValue::Integer(MATCH_PARENT),
                )],
                children: vec![
                    line(0x7f09_0105, 49, Some(0x7f09_010b)),
                    line(0x7f09_0106, 38, Some(0x7f09_0105)),
                    line(0x7f09_010b, 40, None),
                ],
            }],
        };

        assert_eq!(wrap_content_height(&card, 760, 420), 40 + 49 + 38);
    }

    // cite: androidx ConstraintLayout.java#onViewAdded, applyConstraintsFromLayoutParams, onLayout
    // cite: androidx Guideline.java#Guideline
    #[test]
    fn wrap_content_constraint_layout_retains_gone_guideline_anchor() {
        let guideline_id = 0x7f0900ff;
        let tree = ViewNode {
            name: "androidx.constraintlayout.widget.ConstraintLayout".to_owned(),
            attributes: Vec::new(),
            children: vec![
                ViewNode {
                    name: "androidx.constraintlayout.widget.Guideline".to_owned(),
                    attributes: vec![
                        view_attribute("id", XmlValue::Reference(guideline_id)),
                        view_attribute("visibility", XmlValue::Integer(8)),
                        view_attribute("orientation", XmlValue::Integer(0)),
                        view_attribute("layout_constraintGuide_begin", XmlValue::Integer(100)),
                    ],
                    children: Vec::new(),
                },
                ViewNode {
                    name: "View".to_owned(),
                    attributes: vec![
                        view_attribute("layout_width", XmlValue::Integer(10)),
                        view_attribute("layout_height", XmlValue::Integer(20)),
                        view_attribute(
                            "layout_constraintTop_toBottomOf",
                            XmlValue::Reference(guideline_id),
                        ),
                    ],
                    children: Vec::new(),
                },
            ],
        };

        assert_eq!(constraint_wrap_content_height(&tree, 400, 100), 120);
    }

    #[test]
    fn positions_text_in_vertical_linear_layout() {
        let tree = ViewNode {
            name: "LinearLayout".to_owned(),
            attributes: vec![
                view_attribute("orientation", XmlValue::Integer(1)),
                view_attribute("paddingTop", XmlValue::Integer(10)),
            ],
            children: vec![ViewNode {
                name: "TextView".to_owned(),
                attributes: vec![
                    view_attribute("text", XmlValue::String("Ready".to_owned())),
                    view_attribute("layout_width", XmlValue::Integer(MATCH_PARENT)),
                    view_attribute("layout_height", XmlValue::Integer(20)),
                ],
                children: Vec::new(),
            }],
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 100,
            },
            None,
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(
            elements,
            vec![LayoutTextElement {
                text: "Ready".to_owned(),
                kind: LayoutTextKind::Label,
                view_id: None,
                on_click: None,
                drawable_resource_id: None,
                drawable_padding: 0,
                drawable_tint: None,
                drawable_center_inside: false,
                drawable: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: None,
                alignment: LayoutTextAlignment::Start,
                accessory: None,
                editable: false,
                enabled: true,
                depth: 1,
                frame: Some(LayoutFrame {
                    x: 0,
                    y: 10,
                    width: 200,
                    height: 20,
                }),
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }]
        );
    }

    // cite: frameworks-base TableLayout.java#findLargestCells, measureVertical
    // cite: frameworks-base TableRow.java#getColumnsWidths, measureChildBeforeLayout
    #[test]
    fn table_cells_share_their_columns_width_and_a_wrapping_table_is_as_big_as_its_rows() {
        let cell = |width: i32| ViewNode {
            name: "TextView".to_owned(),
            attributes: vec![
                view_attribute("text", XmlValue::String("Best".to_owned())),
                view_attribute("layout_width", XmlValue::Integer(width)),
                view_attribute("layout_margin", XmlValue::Integer(1)),
            ],
            children: Vec::new(),
        };
        let spacer = ViewNode {
            name: "Space".to_owned(),
            attributes: vec![view_attribute(
                "layout_height",
                XmlValue::Integer(MATCH_PARENT),
            )],
            children: Vec::new(),
        };
        let row = |cells: Vec<ViewNode>| ViewNode {
            name: "TableRow".to_owned(),
            attributes: Vec::new(),
            children: cells,
        };
        let mut table = ViewNode {
            name: "TableLayout".to_owned(),
            attributes: vec![
                view_attribute("layout_width", XmlValue::Integer(WRAP_CONTENT)),
                view_attribute("layout_height", XmlValue::Integer(WRAP_CONTENT)),
            ],
            children: vec![
                row(vec![cell(40), cell(50), spacer]),
                row(vec![cell(70), cell(20)]),
            ],
        };

        share_table_column_widths(&mut table, 400);
        let width = measured_width(&table, 400);
        let height = measured_height(&table, 600, width);
        let frame = LayoutFrame {
            x: 0,
            y: 0,
            width,
            height,
        };
        let rows = measure_child_frames(&table, frame);
        let cells: Vec<_> = rows
            .iter()
            .flat_map(|(row, frame)| measure_child_frames(row, *frame))
            .map(|(_, frame)| (frame.x, frame.width))
            .collect();

        assert_eq!(cells, [(1, 70), (73, 50), (124, 0), (1, 70), (73, 50)]);
        assert_eq!(width, 70 + 50 + 4);
        assert_eq!(rows[1].1.y, rows[0].1.bottom());
        assert_eq!(height, 2 * rows[0].1.height);
    }

    #[test]
    fn distributes_weighted_table_rows_across_available_height() {
        let tree = ViewNode {
            name: "TableLayout".to_owned(),
            attributes: Vec::new(),
            children: vec![
                ViewNode {
                    name: "TableRow".to_owned(),
                    attributes: vec![view_attribute(
                        "layout_weight",
                        XmlValue::Float(1.0_f32.to_bits()),
                    )],
                    children: vec![ViewNode {
                        name: "Button".to_owned(),
                        attributes: vec![view_attribute("text", XmlValue::String("7".to_owned()))],
                        children: Vec::new(),
                    }],
                },
                ViewNode {
                    name: "TableRow".to_owned(),
                    attributes: vec![view_attribute(
                        "layout_weight",
                        XmlValue::Float(1.0_f32.to_bits()),
                    )],
                    children: vec![ViewNode {
                        name: "Button".to_owned(),
                        attributes: vec![view_attribute("text", XmlValue::String("4".to_owned()))],
                        children: Vec::new(),
                    }],
                },
            ],
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 300,
            },
            None,
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(
            elements,
            vec![
                LayoutTextElement {
                    text: "7".to_owned(),
                    kind: LayoutTextKind::Button,
                    view_id: None,
                    on_click: None,
                    drawable_resource_id: None,
                    drawable_padding: 0,
                    drawable_tint: None,
                    drawable_center_inside: false,
                    drawable: None,
                    text_size: None,
                    text_padding_left: 0,
                    text_padding_right: 0,
                    text_color: None,
                    background_color: None,
                    alignment: LayoutTextAlignment::Start,
                    accessory: None,
                    editable: false,
                    enabled: true,
                    depth: 2,
                    frame: Some(LayoutFrame {
                        x: 0,
                        y: 0,
                        width: 200,
                        height: 28,
                    }),
                    parent_clip: None,
                    clip: None,
                    background_corner_radius: 0,
                    background_border_color: None,
                    background_border_width: 0,
                    elevation_px: 0,
                },
                LayoutTextElement {
                    text: "4".to_owned(),
                    kind: LayoutTextKind::Button,
                    view_id: None,
                    on_click: None,
                    drawable_resource_id: None,
                    drawable_padding: 0,
                    drawable_tint: None,
                    drawable_center_inside: false,
                    drawable: None,
                    text_size: None,
                    text_padding_left: 0,
                    text_padding_right: 0,
                    text_color: None,
                    background_color: None,
                    alignment: LayoutTextAlignment::Start,
                    accessory: None,
                    editable: false,
                    enabled: true,
                    depth: 2,
                    frame: Some(LayoutFrame {
                        x: 0,
                        y: 150,
                        width: 200,
                        height: 28,
                    }),
                    parent_clip: None,
                    clip: None,
                    background_corner_radius: 0,
                    background_border_color: None,
                    background_border_width: 0,
                    elevation_px: 0,
                },
            ]
        );
    }

    #[test]
    fn positions_relative_text_against_parent_bottom() {
        let tree = ViewNode {
            name: "RelativeLayout".to_owned(),
            attributes: Vec::new(),
            children: vec![ViewNode {
                name: "TextView".to_owned(),
                attributes: vec![
                    view_attribute("text", XmlValue::String("Accept".to_owned())),
                    view_attribute("layout_width", XmlValue::Integer(MATCH_PARENT)),
                    view_attribute("layout_height", XmlValue::Integer(44)),
                    view_attribute("layout_marginLeft", XmlValue::Integer(24)),
                    view_attribute("layout_marginRight", XmlValue::Integer(24)),
                    view_attribute("layout_marginBottom", XmlValue::Integer(16)),
                    view_attribute("layout_alignParentBottom", XmlValue::Boolean(true)),
                ],
                children: Vec::new(),
            }],
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 300,
            },
            None,
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        assert_eq!(
            elements,
            vec![LayoutTextElement {
                text: "Accept".to_owned(),
                kind: LayoutTextKind::Label,
                view_id: None,
                on_click: None,
                drawable_resource_id: None,
                drawable_padding: 0,
                drawable_tint: None,
                drawable_center_inside: false,
                drawable: None,
                text_size: None,
                text_padding_left: 0,
                text_padding_right: 0,
                text_color: None,
                background_color: None,
                alignment: LayoutTextAlignment::Start,
                accessory: None,
                editable: false,
                enabled: true,
                depth: 1,
                frame: Some(LayoutFrame {
                    x: 24,
                    y: 240,
                    width: 152,
                    height: 44,
                }),
                parent_clip: None,
                clip: None,
                background_corner_radius: 0,
                background_border_color: None,
                background_border_width: 0,
                elevation_px: 0,
            }]
        );
    }

    struct TestStyleResource<'a> {
        name: &'a str,
        parent: Option<u32>,
        entries: Vec<TestStyleEntry>,
    }

    struct TestStyleEntry {
        name: u32,
        value_type: u8,
        data: u32,
    }

    fn empty_test_apk(label: &str) -> (std::path::PathBuf, std::sync::Arc<CachedApk>) {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock should be after Unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "aesopfenestra-{label}-{}-{unique}.apk",
            std::process::id()
        ));
        let file = std::fs::File::create(&path).expect("test APK should be created");
        zip::ZipWriter::new(file)
            .finish()
            .expect("test APK should finish");
        let apk = CachedApk::open(&path).expect("test APK should open");
        (path, apk)
    }

    fn configured_test_resource_table(
        type_name: &str,
        key_names: &[&str],
        global_values: &[&str],
        default_entries: &[(u8, u32)],
        configured_entries: &[(u8, u32)],
    ) -> Vec<u8> {
        assert_eq!(key_names.len(), default_entries.len());
        assert_eq!(key_names.len(), configured_entries.len());
        let global_strings = test_resource_string_pool(global_values);
        let type_strings = test_resource_string_pool(&[type_name]);
        let key_strings = test_resource_string_pool(key_names);
        let type_chunks = [
            test_resource_type_chunk(default_entries, Vec::new()),
            test_resource_type_chunk(configured_entries, test_landscape_resource_config()),
        ];
        let type_strings_offset = 288u32;
        let key_strings_offset = type_strings_offset + type_strings.len() as u32;
        let type_chunks_size = type_chunks.iter().map(Vec::len).sum::<usize>();
        let package_size = 288 + type_strings.len() + key_strings.len() + type_chunks_size;
        let mut package = Vec::new();

        push_test_resource_u16(&mut package, 0x0200);
        push_test_resource_u16(&mut package, 288);
        push_test_resource_u32(&mut package, package_size as u32);
        push_test_resource_u32(&mut package, 0x7f);
        package.extend(vec![0; 256]);
        push_test_resource_u32(&mut package, type_strings_offset);
        push_test_resource_u32(&mut package, 0);
        push_test_resource_u32(&mut package, key_strings_offset);
        push_test_resource_u32(&mut package, 0);
        push_test_resource_u32(&mut package, 0);
        package.extend(type_strings);
        package.extend(key_strings);
        for type_chunk in type_chunks {
            package.extend(type_chunk);
        }

        let table_size = 12 + global_strings.len() + package.len();
        let mut table = Vec::new();
        push_test_resource_u16(&mut table, 0x0002);
        push_test_resource_u16(&mut table, 12);
        push_test_resource_u32(&mut table, table_size as u32);
        push_test_resource_u32(&mut table, 1);
        table.extend(global_strings);
        table.extend(package);
        table
    }

    fn test_resource_type_chunk(entries: &[(u8, u32)], config: Vec<u8>) -> Vec<u8> {
        let header_size = 20 + config.len();
        let entries_start = header_size + entries.len() * 4;
        let chunk_size = entries_start + entries.len() * 16;
        let mut chunk = Vec::new();
        push_test_resource_u16(&mut chunk, 0x0201);
        push_test_resource_u16(&mut chunk, header_size as u16);
        push_test_resource_u32(&mut chunk, chunk_size as u32);
        chunk.push(0x01);
        chunk.push(0);
        push_test_resource_u16(&mut chunk, 0);
        push_test_resource_u32(&mut chunk, entries.len() as u32);
        push_test_resource_u32(&mut chunk, entries_start as u32);
        chunk.extend(config);
        for index in 0..entries.len() {
            push_test_resource_u32(&mut chunk, (index * 16) as u32);
        }
        for (key_index, (value_type, value)) in entries.iter().enumerate() {
            push_test_resource_u16(&mut chunk, 8);
            push_test_resource_u16(&mut chunk, 0);
            push_test_resource_u32(&mut chunk, key_index as u32);
            push_test_resource_u16(&mut chunk, 8);
            chunk.push(0);
            chunk.push(*value_type);
            push_test_resource_u32(&mut chunk, *value);
        }
        chunk
    }

    fn test_landscape_resource_config() -> Vec<u8> {
        let mut config = vec![0; 36];
        write_test_resource_u32(&mut config, 0, 36);
        config[12] = 2;
        write_test_resource_u16(&mut config, 32, 1000);
        write_test_resource_u16(&mut config, 34, 600);
        config
    }

    fn test_resource_string_pool(values: &[&str]) -> Vec<u8> {
        let mut string_data = Vec::new();
        let mut offsets = Vec::new();
        for value in values {
            offsets.push(string_data.len() as u32);
            string_data.push(value.len() as u8);
            string_data.push(value.len() as u8);
            string_data.extend(value.as_bytes());
            string_data.push(0);
        }

        let header_size = 28usize;
        let strings_start = header_size + values.len() * 4;
        let chunk_size = strings_start + string_data.len();
        let mut pool = Vec::new();
        push_test_resource_u16(&mut pool, 0x0001);
        push_test_resource_u16(&mut pool, header_size as u16);
        push_test_resource_u32(&mut pool, chunk_size as u32);
        push_test_resource_u32(&mut pool, values.len() as u32);
        push_test_resource_u32(&mut pool, 0);
        push_test_resource_u32(&mut pool, 0x0000_0100);
        push_test_resource_u32(&mut pool, strings_start as u32);
        push_test_resource_u32(&mut pool, 0);
        for offset in offsets {
            push_test_resource_u32(&mut pool, offset);
        }
        pool.extend(string_data);
        pool
    }

    fn push_test_resource_u16(data: &mut Vec<u8>, value: u16) {
        data.extend(value.to_le_bytes());
    }

    fn push_test_resource_u32(data: &mut Vec<u8>, value: u32) {
        data.extend(value.to_le_bytes());
    }

    fn write_test_resource_u16(data: &mut [u8], offset: usize, value: u16) {
        data[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn write_test_resource_u32(data: &mut [u8], offset: usize, value: u32) {
        data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn style_resource_table(styles: &[TestStyleResource<'_>]) -> Vec<u8> {
        const RES_STRING_POOL_TYPE: u16 = 0x0001;
        const RES_TABLE_TYPE: u16 = 0x0002;
        const RES_TABLE_PACKAGE_TYPE: u16 = 0x0200;
        const RES_TABLE_TYPE_TYPE: u16 = 0x0201;
        const UTF8_FLAG: u32 = 0x0000_0100;
        const ENTRY_FLAG_COMPLEX: u16 = 0x0001;

        fn push_u16(data: &mut Vec<u8>, value: u16) {
            data.extend(value.to_le_bytes());
        }

        fn push_u32(data: &mut Vec<u8>, value: u32) {
            data.extend(value.to_le_bytes());
        }

        fn push_utf8_string(data: &mut Vec<u8>, value: &str) {
            let length = value.len();
            assert!(length < 0x80);
            data.push(length as u8);
            data.push(length as u8);
            data.extend(value.as_bytes());
            data.push(0);
        }

        fn string_pool(values: &[&str]) -> Vec<u8> {
            let mut string_data = Vec::new();
            let mut offsets = Vec::new();

            for value in values {
                offsets.push(string_data.len() as u32);
                push_utf8_string(&mut string_data, value);
            }

            let header_size = 28usize;
            let strings_start = header_size + values.len() * 4;
            let chunk_size = strings_start + string_data.len();
            let mut pool = Vec::new();

            push_u16(&mut pool, RES_STRING_POOL_TYPE);
            push_u16(&mut pool, header_size as u16);
            push_u32(&mut pool, chunk_size as u32);
            push_u32(&mut pool, values.len() as u32);
            push_u32(&mut pool, 0);
            push_u32(&mut pool, UTF8_FLAG);
            push_u32(&mut pool, strings_start as u32);
            push_u32(&mut pool, 0);

            for offset in offsets {
                push_u32(&mut pool, offset);
            }

            pool.extend(string_data);
            pool
        }

        let global_strings = string_pool(&[]);
        let type_strings = string_pool(&["style"]);
        let key_names = styles.iter().map(|style| style.name).collect::<Vec<_>>();
        let key_strings = string_pool(&key_names);
        let mut entry_offsets = Vec::new();
        let mut entry_data = Vec::new();

        for (style_index, style) in styles.iter().enumerate() {
            entry_offsets.push(entry_data.len() as u32);
            push_u16(&mut entry_data, 16);
            push_u16(&mut entry_data, ENTRY_FLAG_COMPLEX);
            push_u32(&mut entry_data, style_index as u32);
            push_u32(&mut entry_data, style.parent.unwrap_or(0));
            push_u32(&mut entry_data, style.entries.len() as u32);

            for entry in &style.entries {
                push_u32(&mut entry_data, entry.name);
                push_u16(&mut entry_data, 8);
                entry_data.push(0);
                entry_data.push(entry.value_type);
                push_u32(&mut entry_data, entry.data);
            }
        }

        let entries_start = 20 + entry_offsets.len() * 4;
        let type_chunk_size = entries_start + entry_data.len();
        let mut type_chunk = Vec::new();

        push_u16(&mut type_chunk, RES_TABLE_TYPE_TYPE);
        push_u16(&mut type_chunk, 20);
        push_u32(&mut type_chunk, type_chunk_size as u32);
        type_chunk.push(0x01);
        type_chunk.push(0);
        push_u16(&mut type_chunk, 0);
        push_u32(&mut type_chunk, styles.len() as u32);
        push_u32(&mut type_chunk, entries_start as u32);
        for offset in entry_offsets {
            push_u32(&mut type_chunk, offset);
        }
        type_chunk.extend(entry_data);

        let type_strings_offset = 288u32;
        let key_strings_offset = type_strings_offset + type_strings.len() as u32;
        let package_size = 288 + type_strings.len() + key_strings.len() + type_chunk.len();
        let mut package = Vec::new();

        push_u16(&mut package, RES_TABLE_PACKAGE_TYPE);
        push_u16(&mut package, 288);
        push_u32(&mut package, package_size as u32);
        push_u32(&mut package, 0x7f);
        package.extend(vec![0; 256]);
        push_u32(&mut package, type_strings_offset);
        push_u32(&mut package, 0);
        push_u32(&mut package, key_strings_offset);
        push_u32(&mut package, 0);
        push_u32(&mut package, 0);
        package.extend(type_strings);
        package.extend(key_strings);
        package.extend(type_chunk);

        let table_size = 12 + global_strings.len() + package.len();
        let mut table = Vec::new();
        push_u16(&mut table, RES_TABLE_TYPE);
        push_u16(&mut table, 12);
        push_u32(&mut table, table_size as u32);
        push_u32(&mut table, 1);
        table.extend(global_strings);
        table.extend(package);
        table
    }

    fn style_with_drawable_background_resource_table() -> Vec<u8> {
        const RES_STRING_POOL_TYPE: u16 = 0x0001;
        const RES_TABLE_TYPE: u16 = 0x0002;
        const RES_TABLE_PACKAGE_TYPE: u16 = 0x0200;
        const RES_TABLE_TYPE_TYPE: u16 = 0x0201;
        const UTF8_FLAG: u32 = 0x0000_0100;
        const ENTRY_FLAG_COMPLEX: u16 = 0x0001;
        const VALUE_TYPE_REFERENCE: u8 = 0x01;
        const VALUE_TYPE_STRING: u8 = 0x03;
        const VALUE_TYPE_COLOR: u8 = 0x1c;

        fn push_u16(data: &mut Vec<u8>, value: u16) {
            data.extend(value.to_le_bytes());
        }

        fn push_u32(data: &mut Vec<u8>, value: u32) {
            data.extend(value.to_le_bytes());
        }

        fn push_utf8_string(data: &mut Vec<u8>, value: &str) {
            let length = value.len();
            assert!(length < 0x80);
            data.push(length as u8);
            data.push(length as u8);
            data.extend(value.as_bytes());
            data.push(0);
        }

        fn string_pool(values: &[&str]) -> Vec<u8> {
            let mut string_data = Vec::new();
            let mut offsets = Vec::new();

            for value in values {
                offsets.push(string_data.len() as u32);
                push_utf8_string(&mut string_data, value);
            }

            let header_size = 28usize;
            let strings_start = header_size + values.len() * 4;
            let chunk_size = strings_start + string_data.len();
            let mut pool = Vec::new();

            push_u16(&mut pool, RES_STRING_POOL_TYPE);
            push_u16(&mut pool, header_size as u16);
            push_u32(&mut pool, chunk_size as u32);
            push_u32(&mut pool, values.len() as u32);
            push_u32(&mut pool, 0);
            push_u32(&mut pool, UTF8_FLAG);
            push_u32(&mut pool, strings_start as u32);
            push_u32(&mut pool, 0);

            for offset in offsets {
                push_u32(&mut pool, offset);
            }

            pool.extend(string_data);
            pool
        }

        fn style_type_chunk() -> Vec<u8> {
            let entries_start = 28usize;
            let first_entry_size = 40usize;
            let second_entry_size = 28usize;
            let chunk_size = entries_start + first_entry_size + second_entry_size;
            let mut chunk = Vec::new();

            push_u16(&mut chunk, RES_TABLE_TYPE_TYPE);
            push_u16(&mut chunk, 20);
            push_u32(&mut chunk, chunk_size as u32);
            chunk.push(0x01);
            chunk.push(0);
            push_u16(&mut chunk, 0);
            push_u32(&mut chunk, 2);
            push_u32(&mut chunk, entries_start as u32);
            push_u32(&mut chunk, 0);
            push_u32(&mut chunk, first_entry_size as u32);

            push_u16(&mut chunk, 16);
            push_u16(&mut chunk, ENTRY_FLAG_COMPLEX);
            push_u32(&mut chunk, 0);
            push_u32(&mut chunk, 0);
            push_u32(&mut chunk, 2);
            push_u32(&mut chunk, 0x0101_00d4);
            push_u16(&mut chunk, 8);
            chunk.push(0);
            chunk.push(VALUE_TYPE_REFERENCE);
            push_u32(&mut chunk, 0x7f02_0000);
            push_u32(&mut chunk, 0x0101_047d);
            push_u16(&mut chunk, 8);
            chunk.push(0);
            chunk.push(VALUE_TYPE_COLOR);
            push_u32(&mut chunk, 0xff12_3456);

            push_u16(&mut chunk, 16);
            push_u16(&mut chunk, ENTRY_FLAG_COMPLEX);
            push_u32(&mut chunk, 1);
            push_u32(&mut chunk, 0);
            push_u32(&mut chunk, 1);
            push_u32(&mut chunk, 0x7f04_0000);
            push_u16(&mut chunk, 8);
            chunk.push(0);
            chunk.push(VALUE_TYPE_REFERENCE);
            push_u32(&mut chunk, 0x7f02_0000);
            chunk
        }

        fn drawable_type_chunk() -> Vec<u8> {
            let entries_start = 24usize;
            let chunk_size = entries_start + 16;
            let mut chunk = Vec::new();

            push_u16(&mut chunk, RES_TABLE_TYPE_TYPE);
            push_u16(&mut chunk, 20);
            push_u32(&mut chunk, chunk_size as u32);
            chunk.push(0x02);
            chunk.push(0);
            push_u16(&mut chunk, 0);
            push_u32(&mut chunk, 1);
            push_u32(&mut chunk, entries_start as u32);
            push_u32(&mut chunk, 0);

            push_u16(&mut chunk, 8);
            push_u16(&mut chunk, 0);
            push_u32(&mut chunk, 2);
            push_u16(&mut chunk, 8);
            chunk.push(0);
            chunk.push(VALUE_TYPE_STRING);
            push_u32(&mut chunk, 0);
            chunk
        }

        let global_strings = string_pool(&["res/q6.xml"]);
        let type_strings = string_pool(&["style", "drawable"]);
        let key_strings = string_pool(&["ButtonStyle", "ThemeStyle", "button_background"]);
        let style_type = style_type_chunk();
        let drawable_type = drawable_type_chunk();
        let type_strings_offset = 288u32;
        let key_strings_offset = type_strings_offset + type_strings.len() as u32;
        let package_size =
            288 + type_strings.len() + key_strings.len() + style_type.len() + drawable_type.len();
        let mut package = Vec::new();

        push_u16(&mut package, RES_TABLE_PACKAGE_TYPE);
        push_u16(&mut package, 288);
        push_u32(&mut package, package_size as u32);
        push_u32(&mut package, 0x7f);
        package.extend(vec![0; 256]);
        push_u32(&mut package, type_strings_offset);
        push_u32(&mut package, 0);
        push_u32(&mut package, key_strings_offset);
        push_u32(&mut package, 0);
        push_u32(&mut package, 0);
        package.extend(type_strings);
        package.extend(key_strings);
        package.extend(style_type);
        package.extend(drawable_type);

        let table_size = 12 + global_strings.len() + package.len();
        let mut table = Vec::new();
        push_u16(&mut table, RES_TABLE_TYPE);
        push_u16(&mut table, 12);
        push_u32(&mut table, table_size as u32);
        push_u32(&mut table, 1);
        table.extend(global_strings);
        table.extend(package);
        table
    }

    // cite: androidx Flow.java#measureNoWrap, createConstraints, setHorizontalAlign
    #[test]
    fn a_vertical_flow_places_added_views_inside_its_margins() {
        let flow = |id: u32, side: &str, edge: &str, align: i32| ViewNode {
            name: "androidx.constraintlayout.helper.widget.Flow".to_owned(),
            attributes: vec![
                view_attribute("id", XmlValue::Reference(id)),
                view_attribute("orientation", XmlValue::Integer(1)),
                view_attribute("flow_horizontalAlign", XmlValue::Integer(align)),
                view_attribute("flow_verticalGap", XmlValue::Integer(4)),
                view_attribute(side, XmlValue::Integer(0)),
                view_attribute(edge, XmlValue::Integer(0)),
            ],
            children: Vec::new(),
        };
        let container_node = ViewNode {
            name: "androidx.constraintlayout.widget.ConstraintLayout".to_owned(),
            attributes: Vec::new(),
            children: vec![
                flow(
                    0x7f01_0001,
                    "layout_constraintStart_toStartOf",
                    "layout_constraintTop_toTopOf",
                    0,
                ),
                flow(
                    0x7f01_0002,
                    "layout_constraintEnd_toEndOf",
                    "layout_constraintBottom_toBottomOf",
                    1,
                ),
            ],
        };
        let sized = |width, height| crate::dex_run::DexDynamicView {
            tag_name: "View".to_owned(),
            text: None,
            background_color: None,
            drawable_resource_id: None,
            visibility: ANDROID_VIEW_VISIBLE,
            explicit_width: Some(width),
            explicit_height: Some(height),
            click_id: None,
            children: Vec::new(),
        };
        let container = crate::dex_run::DexDynamicViewGroup {
            container_view_id: 0x7f01_0000,
            container_tag_name: "ViewGroup".to_owned(),
            flows: vec![
                crate::dex_run::DexFlow {
                    view_id: 0x7f01_0001,
                    children: vec![0, 1],
                    margins: [Some(32), Some(26), None, None],
                },
                crate::dex_run::DexFlow {
                    view_id: 0x7f01_0002,
                    children: vec![2, 3],
                    margins: [None, None, Some(32), Some(26)],
                },
            ],
            children: vec![sized(60, 20), sized(40, 10), sized(50, 20), sized(70, 10)],
        };
        let frame = LayoutFrame {
            x: 0,
            y: 0,
            width: 960,
            height: 540,
        };
        let places = measure_flow_children(&container, &container_node, frame);
        let places = places.values().map(|place| {
            let place = place.expect("every member is visible");
            (place.x, place.y)
        });
        assert!(places.eq([(32, 26), (32, 50), (878, 480), (858, 504)]));
    }

    fn view_attribute(name: &str, typed_value: XmlValue) -> ViewAttribute {
        ViewAttribute {
            name: name.to_owned(),
            value: typed_value.as_text(),
            reference: reference_value(&XmlAttribute {
                name: name.to_owned(),
                namespace: None,
                value: typed_value.clone(),
            }),
            typed_value,
        }
    }

    // cite: frameworks-base AttributeResolution.cpp#ApplyStyle
    // cite: frameworks-base TextView.java#onMeasure
    #[test]
    fn theme_background_and_padding_apply_to_a_view_without_its_own() {
        let resources = style_resource_table(&[TestStyleResource {
            name: "AppTheme",
            parent: None,
            entries: vec![
                TestStyleEntry {
                    name: 0x0101_00d4,
                    value_type: 0x1d,
                    data: 0xff66_9900,
                },
                TestStyleEntry {
                    name: 0x0101_00d5,
                    value_type: 0x05,
                    data: 0x0000_0a02,
                },
            ],
        }]);
        let theme = LayoutTheme {
            styles: vec![LayoutThemeStyle {
                resource_id: 0x7f01_0000,
                force: true,
            }],
            config: resource_table::ResourceResolutionConfig::android_with_display(
                35, 0, 1000, 600,
            ),
        };
        let mut node = ViewNode {
            name: "TextView".to_owned(),
            attributes: vec![view_attribute("text", XmlValue::String("one".to_owned()))],
            children: Vec::new(),
        };
        let height_without_theme = text_height(&node, 200);

        apply_style_attributes(
            &mut node,
            &resources,
            &theme,
            &mut LayoutResolutionCache::default(),
        );

        assert_eq!(
            attribute(&node, "background").map(|attribute| attribute.typed_value.clone()),
            Some(XmlValue::Color(0xff66_9900))
        );
        assert_eq!(text_height(&node, 200), height_without_theme + 20);
    }

    #[test]
    fn horizontal_row_does_not_starve_sibling_label_height() {
        let tree = ViewNode {
            name: "LinearLayout".to_owned(),
            attributes: vec![view_attribute("orientation", XmlValue::Integer(1))],
            children: vec![
                ViewNode {
                    name: "LinearLayout".to_owned(),
                    attributes: vec![view_attribute("orientation", XmlValue::Integer(0))],
                    children: vec![ViewNode {
                        name: "TextView".to_owned(),
                        attributes: vec![view_attribute(
                            "text",
                            XmlValue::String("USD".to_owned()),
                        )],
                        children: Vec::new(),
                    }],
                },
                ViewNode {
                    name: "TextView".to_owned(),
                    attributes: vec![view_attribute(
                        "text",
                        XmlValue::String("US dollar".to_owned()),
                    )],
                    children: Vec::new(),
                },
            ],
        };
        let mut elements = Vec::new();

        collect_text_elements(
            &tree,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 200,
            },
            None,
            None,
            &mut elements,
        )
        .expect("text elements should collect");

        let name = elements
            .iter()
            .find(|element| element.text == "US dollar")
            .expect("second-line label should render");
        let frame = name.frame.expect("label should have a frame");
        assert_eq!(frame.height, 28);
        assert!(frame.y >= 28, "label must sit below the first row");
    }

    #[test]
    fn adapter_rows_render_one_subtree_per_row() {
        let item_tree = ViewNode {
            name: "LinearLayout".to_owned(),
            attributes: vec![view_attribute("orientation", XmlValue::Integer(0))],
            children: vec![
                ViewNode {
                    name: "TextView".to_owned(),
                    attributes: vec![view_attribute("id", XmlValue::Reference(0x10))],
                    children: Vec::new(),
                },
                ViewNode {
                    name: "TextView".to_owned(),
                    attributes: vec![view_attribute("id", XmlValue::Reference(0x11))],
                    children: Vec::new(),
                },
            ],
        };
        let rows = vec![
            AdapterRowRender {
                click_id: 0x6F00_0000,
                place: None,
                click_targets: BTreeMap::from([(0x11, 0x6F00_0002)]),
                layout: None,
                background_color: None,
                enabled_states: BTreeMap::new(),
                checked_states: BTreeMap::new(),
                texts: BTreeMap::from([(0x10, "USD".to_owned()), (0x11, "US dollar".to_owned())]),
                images: BTreeMap::new(),
                visibilities: BTreeMap::new(),
            },
            AdapterRowRender {
                click_id: 0x6F00_0001,
                place: None,
                click_targets: BTreeMap::from([(0x11, 0x6F00_0002)]),
                layout: None,
                background_color: None,
                enabled_states: BTreeMap::new(),
                checked_states: BTreeMap::new(),
                texts: BTreeMap::from([(0x10, "GBP".to_owned()), (0x11, "Pound".to_owned())]),
                images: BTreeMap::new(),
                visibilities: BTreeMap::new(),
            },
        ];
        let adapter = AdapterRowsRender {
            item_tree,
            item_trees: BTreeMap::new(),
            rows,
            image_intrinsic_sizes: BTreeMap::new(),
        };
        let mut elements = Vec::new();

        collect_adapter_rows_elements(
            &adapter,
            LayoutFrame {
                x: 0,
                y: 100,
                width: 300,
                height: 0,
            },
            800,
            None,
            None,
            &mut elements,
        )
        .expect("adapter rows should render");

        let texts: Vec<&str> = elements
            .iter()
            .filter(|element| !element.text.is_empty())
            .map(|element| element.text.as_str())
            .collect();
        assert_eq!(texts, vec!["USD", "US dollar", "GBP", "Pound"]);

        let click_targets: Vec<(u32, i32)> = elements
            .iter()
            .filter(|element| element.text.is_empty())
            .map(|element| {
                (
                    element.view_id.expect("click id"),
                    element.frame.expect("frame").y,
                )
            })
            .collect();
        assert_eq!(click_targets.len(), 2);
        assert_eq!(click_targets[0].0, 0x6F00_0000);
        assert_eq!(click_targets[1].0, 0x6F00_0001);
        assert!(
            click_targets[1].1 > click_targets[0].1,
            "second row must sit below the first"
        );
        assert!(elements
            .iter()
            .filter(|element| !element.text.is_empty())
            .map(|element| element.view_id)
            .eq([None, Some(0x6F00_0002), None, Some(0x6F00_0002)]));
    }

    // cite: frameworks-base ViewGroup.java#addView, dispatchTouchEvent
    // cite: frameworks-base View.java#onTouchEvent
    #[test]
    fn a_view_inside_an_added_row_lies_over_the_row_as_its_own_target() {
        let view = |tag_name: &str, text: Option<&str>, click_id, children| {
            crate::dex_run::DexDynamicView {
                tag_name: tag_name.to_owned(),
                text: text.map(str::to_owned),
                background_color: None,
                drawable_resource_id: None,
                visibility: 0,
                explicit_width: None,
                explicit_height: None,
                click_id,
                children,
            }
        };
        let name = view("TextView", Some("notes.txt"), None, Vec::new());
        let size = view("TextView", Some("12 kB"), Some(0x6E00_0002), Vec::new());
        let row = view("LinearLayout", None, Some(0x6E00_0001), vec![name, size]);
        let container = crate::dex_run::DexDynamicViewGroup {
            container_view_id: 0x7f03_0005,
            container_tag_name: "LinearLayout".to_owned(),
            flows: Vec::new(),
            children: vec![row],
        };
        let frame = LayoutFrame {
            x: 0,
            y: 0,
            width: 300,
            height: 600,
        };
        let mut elements = Vec::new();
        collect_dynamic_children_elements_cached(
            &container,
            None,
            frame,
            None,
            800,
            None,
            None,
            &mut LayoutResolutionCache::default(),
            &mut elements,
        )
        .expect("added rows should render");
        let targets = elements.iter().map(|e| (e.text.as_str(), e.view_id));
        assert!(targets.eq([
            ("", Some(0x6E00_0001)),
            ("notes.txt", None),
            ("12 kB", Some(0x6E00_0002)),
        ]));
    }

    // cite: androidx RecyclerView.java#onLayout
    // cite: frameworks-base ViewGroup.java#drawChild, setClipChildren
    #[test]
    fn adapter_rows_with_a_place_render_there_inside_the_list() {
        let row = |click_id, place| AdapterRowRender {
            click_id,
            place: Some(place),
            click_targets: BTreeMap::new(),
            layout: None,
            background_color: None,
            enabled_states: BTreeMap::new(),
            checked_states: BTreeMap::new(),
            texts: BTreeMap::new(),
            images: BTreeMap::new(),
            visibilities: BTreeMap::new(),
        };
        let adapter = AdapterRowsRender {
            item_tree: ViewNode {
                name: "LinearLayout".to_owned(),
                attributes: Vec::new(),
                children: Vec::new(),
            },
            item_trees: BTreeMap::new(),
            rows: vec![
                row(1, [-40, -20, 260, 30]),
                row(2, [0, 30, 300, 80]),
                row(3, [0, 120, 300, 170]),
            ],
            image_intrinsic_sizes: BTreeMap::new(),
        };
        let list = LayoutFrame {
            x: 0,
            y: 100,
            width: 300,
            height: 100,
        };
        let mut elements = Vec::new();
        collect_adapter_rows_elements(&adapter, list, 800, None, None, &mut elements)
            .expect("adapter rows should render");

        let visible: Vec<_> = elements
            .iter()
            .filter_map(|element| {
                let frame = element.frame?;
                let clip = element.parent_clip?;
                let visible = frame.intersect(clip);
                (visible.height > 0).then_some((element.view_id?, frame.x, frame.y, visible.y))
            })
            .collect();
        assert_eq!(visible, [(1, -40, 80, 100), (2, 0, 130, 130)]);
    }

    // cite: frameworks-base LinearLayout.java#measureHorizontal
    // cite: frameworks-base Switch.java#getCompoundPaddingRight
    #[test]
    fn settings_row_gives_its_text_the_width_the_switch_leaves() {
        let wrap = || view_attribute("layout_height", XmlValue::Integer(WRAP_CONTENT));
        let mut row = ViewNode {
            name: "LinearLayout".to_owned(),
            attributes: vec![wrap()],
            children: vec![
                ViewNode {
                    name: "TextView".to_owned(),
                    attributes: vec![
                        view_attribute("layout_width", XmlValue::Integer(0)),
                        wrap(),
                        view_attribute("layout_weight", XmlValue::Integer(1)),
                        view_attribute(
                            "text",
                            XmlValue::String("Vibrate when a button is pressed".to_owned()),
                        ),
                    ],
                    children: Vec::new(),
                },
                ViewNode {
                    name: "androidx.appcompat.widget.SwitchCompat".to_owned(),
                    attributes: vec![
                        view_attribute("id", XmlValue::Reference(0x10)),
                        view_attribute("layout_width", XmlValue::Integer(WRAP_CONTENT)),
                        wrap(),
                    ],
                    children: Vec::new(),
                },
            ],
        };
        apply_runtime_checked(&mut row, &BTreeMap::from([(0x10, true)]));

        assert_eq!(wrap_content_height(&row, 1000, 400), CHOICE_MARK_SIZE);

        let mut elements = Vec::new();
        collect_text_elements(
            &row,
            0,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 400,
                height: CHOICE_MARK_SIZE,
            },
            None,
            None,
            &mut elements,
        )
        .expect("row should render");
        let widths: Vec<u32> = elements
            .iter()
            .map(|element| element.frame.expect("frame").width)
            .collect();
        assert_eq!(widths, vec![400 - SWITCH_WIDTH, SWITCH_WIDTH]);
        assert_eq!(
            elements[1].accessory,
            Some(crate::ui::ActivityTextAccessory::Switch { checked: true })
        );
    }

    // cite: frameworks-base AlertDialogLayout.java#tryOnMeasure
    // cite: frameworks-base FrameLayout.java#onMeasure
    // cite: frameworks-base LinearLayout.java#measureVertical
    // cite: frameworks-base ViewGroup.java#getChildMeasureSpec
    #[test]
    fn a_linear_layout_shares_what_is_left_over_or_missing_by_weight() {
        let row = |height: i32, weight: f32| ViewNode {
            name: "View".to_owned(),
            attributes: vec![
                view_attribute("layout_height", XmlValue::Integer(height)),
                view_attribute("layout_weight", XmlValue::Float(weight.to_bits())),
            ],
            children: Vec::new(),
        };
        let rows = |height: i32, children: Vec<ViewNode>| {
            let column = ViewNode {
                name: "LinearLayout".to_owned(),
                attributes: vec![
                    view_attribute("orientation", XmlValue::Integer(1)),
                    view_attribute("layout_height", XmlValue::Integer(height)),
                ],
                children,
            };
            let frame = LayoutFrame {
                x: 0,
                y: 0,
                width: 300,
                height: 400,
            };
            measure_child_frames(&column, frame)
                .into_iter()
                .map(|(_, frame)| (frame.y, frame.height))
                .collect::<Vec<_>>()
        };

        let missing_space = vec![row(60, 1.0), row(MATCH_PARENT, 1.0)];
        assert_eq!(rows(MATCH_PARENT, missing_space), [(0, 30), (30, 370)]);

        let left_over_space = vec![row(60, 0.0), row(0, 1.0), row(0, 3.0)];
        assert_eq!(
            rows(MATCH_PARENT, left_over_space),
            [(0, 60), (60, 85), (145, 255)]
        );

        let first_takes_the_rest = vec![row(60, 0.0), row(MATCH_PARENT, 0.0), row(20, 0.0)];
        assert_eq!(
            rows(MATCH_PARENT, first_takes_the_rest),
            [(0, 60), (60, 340), (400, 0)]
        );

        let label = |height: i32| ViewNode {
            name: "TextView".to_owned(),
            attributes: vec![
                view_attribute("text", XmlValue::String("Play".to_owned())),
                view_attribute("lines", XmlValue::Integer(2)),
                view_attribute("layout_height", XmlValue::Integer(height)),
            ],
            children: Vec::new(),
        };
        let labels = vec![label(MATCH_PARENT), label(WRAP_CONTENT)];
        assert_eq!(rows(WRAP_CONTENT, labels), [(0, 56), (56, 56)]);
    }

    // cite: frameworks-base ListView.java#onMeasure, measureHeightOfChildren
    #[test]
    fn dialog_list_is_as_tall_as_its_rows_and_leaves_room_for_the_buttons() {
        let list = ViewNode {
            name: "ListView".to_owned(),
            attributes: vec![
                view_attribute("id", XmlValue::Reference(0x20)),
                view_attribute("layout_height", XmlValue::Integer(MATCH_PARENT)),
            ],
            children: Vec::new(),
        };
        let panel = |name: &str, height: i32, children: Vec<ViewNode>| ViewNode {
            name: name.to_owned(),
            attributes: vec![view_attribute("layout_height", XmlValue::Integer(height))],
            children,
        };
        let mut dialog = panel(
            "androidx.appcompat.widget.AlertDialogLayout",
            WRAP_CONTENT,
            vec![
                panel("FrameLayout", WRAP_CONTENT, vec![list]),
                panel("View", 50, Vec::new()),
            ],
        );
        let window = LayoutFrame {
            x: 0,
            y: 0,
            width: 300,
            height: 400,
        };
        let panels = |dialog: &ViewNode| -> Vec<(i32, u32)> {
            measure_child_frames(dialog, window)
                .into_iter()
                .map(|(_, frame)| (frame.y, frame.height))
                .collect()
        };

        apply_adapter_rows_height(&mut dialog, 0x20, 4 * 48);
        assert_eq!(panels(&dialog), vec![(0, 192), (192, 50)]);

        apply_adapter_rows_height(&mut dialog, 0x20, 20 * 48);
        assert_eq!(panels(&dialog), vec![(0, 350), (350, 50)]);
    }

    // cite: frameworks-base ResourceTypes.cpp#ResTable::getResource
    #[test]
    fn shape_background_resource_falls_back_to_known_framework_color() {
        let resources = configured_test_resource_table(
            "drawable",
            &["icon"],
            &["res/drawable/icon.xml"],
            &[(0x03, 0)],
            &[(0x03, 0)],
        );
        let config =
            resource_table::ResourceResolutionConfig::android_with_display(35, 0, 1000, 600);
        let theme = LayoutTheme {
            styles: Vec::new(),
            config,
        };
        let (apk_path, mut apk) = empty_test_apk("framework-color-background");

        let style = test_shape_drawable_style(&mut apk, &resources, 0x0106_000d, &theme)
            .expect("framework color background should resolve without error");
        drop(apk);
        std::fs::remove_file(&apk_path).expect("test APK should be removed");

        assert_eq!(style, None);
    }

    // cite: frameworks-base ResourcesImpl.java#loadDrawable, loadDrawableForCookie
    // cite: frameworks-base ResourceTypes.cpp#ResTable::getResource
    #[test]
    fn resources_impl_selected_display_drawable_retains_config_and_malformed_xml_errors() {
        use std::io::Write;

        let resources = configured_test_resource_table(
            "drawable",
            &["icon", "bad_shape"],
            &[
                "res/drawable/icon.png",
                "res/drawable-land/icon.png",
                "res/drawable/bad_shape.xml",
                "res/drawable-land/bad_shape.xml",
            ],
            &[(0x03, 0), (0x03, 2)],
            &[(0x03, 1), (0x03, 3)],
        );
        let config =
            resource_table::ResourceResolutionConfig::android_with_display(35, 0, 1000, 600);
        let theme = LayoutTheme {
            styles: Vec::new(),
            config,
        };
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock should be after Unix epoch")
            .as_nanos();
        let apk_path = std::env::temp_dir().join(format!(
            "aesopfenestra-qualified-drawable-{}-{unique}.apk",
            std::process::id()
        ));
        let apk_file = std::fs::File::create(&apk_path).expect("test APK should be created");
        let mut zip = zip::ZipWriter::new(apk_file);
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("res/drawable/icon.png", options)
            .expect("default drawable entry should start");
        zip.write_all(b"default")
            .expect("default drawable should write");
        zip.start_file("res/drawable-land/icon.png", options)
            .expect("configured drawable entry should start");
        zip.write_all(b"configured")
            .expect("configured drawable should write");
        zip.start_file("res/drawable/bad_shape.xml", options)
            .expect("default shape entry should start");
        zip.write_all(b"default")
            .expect("default shape should write");
        zip.start_file("res/drawable-land/bad_shape.xml", options)
            .expect("configured shape entry should start");
        zip.write_all(b"configured")
            .expect("configured shape should write");
        zip.finish().expect("test APK should finish");

        let apk = CachedApk::open(&apk_path).expect("test APK should open");
        let drawable = load_drawable_resource_from_apk(&apk, &resources, 0x7f01_0000, &theme)
            .expect("configured drawable should load");

        let color = load_drawable_resource_from_apk(&apk, &resources, 0x0106_000b, &theme)
            .expect("framework color should load as a color drawable");
        assert_eq!(
            color.content,
            crate::ui::ActivityImageContent::Shape(crate::ui::ResolvedShapeDrawable::rectangle(
                0xffff_ffff
            ))
        );

        assert_eq!(drawable.path, "res/drawable-land/icon.png");
        assert_eq!(
            drawable.content,
            crate::ui::ActivityImageContent::Raster(std::sync::Arc::from(b"configured".as_slice()))
        );

        let xml_error = load_drawable_resource_from_apk(&apk, &resources, 0x7f01_0001, &theme)
            .expect_err("malformed configured xml drawable should propagate");
        assert!(xml_error
            .to_string()
            .contains("res/drawable-land/bad_shape.xml"));

        let error = test_shape_drawable_style(&apk, &resources, 0x7f01_0001, &theme)
            .expect_err("malformed configured shape drawable should propagate");
        drop(apk);
        std::fs::remove_file(&apk_path).expect("test APK should be removed");

        assert!(error
            .to_string()
            .contains("failed to parse shape background resource"));
    }

    // cite: frameworks-base ResourceTypes.cpp#ResTable::getResource, ResTable::resolveReference
    // cite: frameworks-base ResourcesImpl.java#loadDrawableForCookie
    #[test]
    fn configured_drawable_file_alias_reaches_terminal_file_and_shape_classification() {
        use std::io::Write;

        let resources = configured_test_resource_table(
            "drawable",
            &["icon_alias", "icon"],
            &["res/drawable/icon.xml", "res/drawable-land/icon.xml"],
            &[(0x01, 0x7f01_0001), (0x03, 0)],
            &[(0x01, 0x7f01_0001), (0x03, 1)],
        );
        let config =
            resource_table::ResourceResolutionConfig::android_with_display(35, 0, 1000, 600);
        let file =
            resource_table::resolve_resource_file_for_config(&resources, 0x7f01_0000, config)
                .expect("configured drawable alias should resolve")
                .expect("configured drawable alias should exist");
        let classified = is_drawable_file_resource(&resources, 0x7f01_0000, config)
            .expect("configured drawable alias classification should resolve");

        assert_eq!(file.resource_id, 0x7f01_0001);
        assert_eq!(file.path, "res/drawable-land/icon.xml");
        assert!(classified);

        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock should be after Unix epoch")
            .as_nanos();
        let apk_path = std::env::temp_dir().join(format!(
            "aesopfenestra-aliased-shape-{}-{unique}.apk",
            std::process::id()
        ));
        let apk_file = std::fs::File::create(&apk_path).expect("test APK should be created");
        let mut zip = zip::ZipWriter::new(apk_file);
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("res/drawable/icon.xml", options)
            .expect("default drawable entry should start");
        zip.write_all(b"default")
            .expect("default drawable should write");
        zip.start_file("res/drawable-land/icon.xml", options)
            .expect("configured drawable entry should start");
        zip.write_all(b"configured")
            .expect("configured drawable should write");
        zip.finish().expect("test APK should finish");

        let theme = LayoutTheme {
            styles: Vec::new(),
            config,
        };
        let apk = CachedApk::open(&apk_path).expect("test APK should open");
        let error = test_shape_drawable_style(&apk, &resources, 0x7f01_0000, &theme)
            .expect_err("aliased malformed configured shape should propagate");
        drop(apk);
        std::fs::remove_file(&apk_path).expect("test APK should be removed");

        assert!(error.to_string().contains("res/drawable-land/icon.xml"));
    }

    // cite: frameworks-base LinearLayout.java#layoutVertical
    // cite: androidx Toolbar.java#onMeasure, onLayout, getChildTop, getChildVerticalGravity
    // cite: androidx styles_base.xml#Base.Widget.AppCompat.Toolbar
    #[test]
    fn vertical_linear_gravity_toolbar_centering_and_fab_sizing_contract() {
        let attr = |name: &str, typed_value: XmlValue| {
            let reference = match &typed_value {
                XmlValue::Reference(id) => Some(*id),
                _ => None,
            };
            ViewAttribute {
                name: name.to_owned(),
                value: typed_value.as_text(),
                typed_value,
                reference,
            }
        };
        let label = ViewNode {
            name: "TextView".to_owned(),
            attributes: vec![
                attr("layout_width", XmlValue::Integer(-2)),
                attr("layout_height", XmlValue::Integer(24)),
                attr("text", XmlValue::String("Hello".to_owned())),
            ],
            children: Vec::new(),
        };
        let vertical = ViewNode {
            name: "LinearLayout".to_owned(),
            attributes: vec![
                attr("orientation", XmlValue::Integer(1)),
                attr("gravity", XmlValue::Integer(0x10)),
                attr("layout_width", XmlValue::Integer(-1)),
                attr("layout_height", XmlValue::Integer(-1)),
            ],
            children: vec![label.clone()],
        };
        let frames = measure_child_frames(
            &vertical,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 400,
                height: 200,
            },
        );
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].1.y, 88);

        let toolbar = ViewNode {
            name: "android.support.v7.widget.Toolbar".to_owned(),
            attributes: vec![
                attr("layout_width", XmlValue::Integer(-1)),
                attr("layout_height", XmlValue::Integer(-2)),
            ],
            children: vec![label],
        };
        assert_eq!(measured_height(&toolbar, 400, 400), 56);
        let toolbar_frames = measure_child_frames(
            &toolbar,
            LayoutFrame {
                x: 0,
                y: 0,
                width: 400,
                height: 56,
            },
        );
        assert_eq!(toolbar_frames[0].1.y, 16);

        let fab = ViewNode {
            name: "com.google.android.material.floatingactionbutton.FloatingActionButton"
                .to_owned(),
            attributes: vec![
                attr("layout_width", XmlValue::Integer(-2)),
                attr("layout_height", XmlValue::Integer(-2)),
                attr("fabCustomSize", XmlValue::Integer(64)),
            ],
            children: Vec::new(),
        };
        assert_eq!(measured_width(&fab, 400), 64);
        assert_eq!(measured_height(&fab, 400, 64), 64);
    }

    // cite: frameworks-base ImageView.java#onMeasure, getSuggestedMinimumWidth
    // cite: frameworks-base LinearLayout.java#measureHorizontal, measureVertical
    // cite: androidx Toolbar.java#onMeasure
    // cite: frameworks-base RippleDrawable.java#findDrawableByLayerId
    // cite: frameworks-base StateSet.java#stateSetMatches
    #[test]
    fn image_button_padding_extended_fab_empty_linear_toolbar_and_drawable_container_contracts() {
        let attr = |name: &str, typed_value: XmlValue| {
            let reference = match &typed_value {
                XmlValue::Reference(id) => Some(*id),
                _ => None,
            };
            ViewAttribute {
                name: name.to_owned(),
                value: typed_value.as_text(),
                typed_value,
                reference,
            }
        };
        let image_button = ViewNode {
            name: "ImageButton".to_owned(),
            attributes: vec![
                attr("layout_width", XmlValue::Integer(-2)),
                attr("layout_height", XmlValue::Integer(-2)),
                attr("src", XmlValue::Reference(0x7f08_0001)),
                attr(INTRINSIC_IMAGE_WIDTH_ATTR, XmlValue::Integer(24)),
                attr(INTRINSIC_IMAGE_HEIGHT_ATTR, XmlValue::Integer(24)),
                attr("padding", XmlValue::Integer(10)),
                attr("minWidth", XmlValue::Integer(48)),
            ],
            children: Vec::new(),
        };
        assert_eq!(measured_width(&image_button, 400), 48);
        assert_eq!(measured_height(&image_button, 400, 48), 44);

        let extended_fab = ViewNode {
            name: "com.google.android.material.floatingactionbutton.ExtendedFloatingActionButton"
                .to_owned(),
            attributes: vec![
                attr("layout_width", XmlValue::Integer(-2)),
                attr("text", XmlValue::String("Start recording".to_owned())),
            ],
            children: Vec::new(),
        };
        assert!(!is_floating_action_button_node(&extended_fab));
        assert!(is_text_view_node(&extended_fab));

        let empty_linear = ViewNode {
            name: "LinearLayout".to_owned(),
            attributes: vec![
                attr("orientation", XmlValue::Integer(1)),
                attr("layout_width", XmlValue::Integer(-2)),
                attr("paddingHorizontal", XmlValue::Integer(8)),
            ],
            children: Vec::new(),
        };
        assert_eq!(measured_width(&empty_linear, 400), 16);

        let toolbar_with_match_parent_child = ViewNode {
            name: "androidx.appcompat.widget.Toolbar".to_owned(),
            attributes: vec![
                attr("layout_width", XmlValue::Integer(-1)),
                attr("layout_height", XmlValue::Integer(-2)),
            ],
            children: vec![ViewNode {
                name: "View".to_owned(),
                attributes: vec![
                    attr("layout_width", XmlValue::Integer(20)),
                    attr("layout_height", XmlValue::Integer(-1)),
                ],
                children: Vec::new(),
            }],
        };
        assert_eq!(
            measured_height(&toolbar_with_match_parent_child, 800, 400),
            56
        );

        let xml_start = |name: &str, attributes: Vec<XmlAttribute>| {
            XmlEvent::Start(XmlStartElement {
                namespace: None,
                name: name.to_owned(),
                attributes,
            })
        };
        let xml_end = |name: &str| {
            XmlEvent::End(XmlEndElement {
                namespace: None,
                name: name.to_owned(),
            })
        };
        let xml_attr = |name: &str, value: XmlValue| XmlAttribute {
            namespace: None,
            name: name.to_owned(),
            value,
        };

        let ripple_events = vec![
            xml_start("ripple", Vec::new()),
            xml_start(
                "item",
                vec![xml_attr("drawable", XmlValue::Reference(0x7f08_0010))],
            ),
            xml_end("item"),
            xml_start(
                "item",
                vec![
                    xml_attr("id", XmlValue::Reference(0x0102_002e)),
                    xml_attr("drawable", XmlValue::Reference(0x7f08_00ff)),
                ],
            ),
            xml_end("item"),
            xml_end("ripple"),
        ];
        assert!(matches!(
            unwrap_xml_drawable_container(&ripple_events),
            Some(XmlDrawableContainerTarget::Reference(0x7f08_0010))
        ));

        let selector_events = vec![
            xml_start("selector", Vec::new()),
            xml_start(
                "item",
                vec![
                    xml_attr("state_pressed", XmlValue::Boolean(true)),
                    xml_attr("drawable", XmlValue::Reference(0x7f08_0001)),
                ],
            ),
            xml_end("item"),
            xml_start(
                "item",
                vec![
                    xml_attr("state_enabled", XmlValue::Boolean(true)),
                    xml_attr("drawable", XmlValue::Reference(0x7f08_0002)),
                ],
            ),
            xml_end("item"),
            xml_start(
                "item",
                vec![xml_attr("drawable", XmlValue::Reference(0x7f08_0003))],
            ),
            xml_end("item"),
            xml_end("selector"),
        ];
        assert!(matches!(
            unwrap_xml_drawable_container(&selector_events),
            Some(XmlDrawableContainerTarget::Reference(0x7f08_0002))
        ));
    }
}
