// cite: frameworks-base public-final.xml#config_shortAnimTime, config_mediumAnimTime, config_longAnimTime
// cite: frameworks-base config.xml#config_shortAnimTime, config_mediumAnimTime, config_longAnimTime
pub(crate) fn framework_integer_resource(resource_id: u32) -> Option<i32> {
    match resource_id {
        0x010e_0000 => Some(200),
        0x010e_0001 => Some(400),
        0x010e_0002 => Some(500),
        _ => None,
    }
}

// cite: frameworks-base ResourceTypes.h#Res_GETPACKAGE
pub(crate) fn is_framework_package_resource_id(resource_id: u32) -> bool {
    resource_id >> 24 == 0x01
}

// cite: frameworks-base public-final.xml#gravity, layout_gravity, layout_width, layout_height, layout_margin, layout_marginStart, layout_marginEnd, padding, paddingStart, paddingEnd, visibility, tint, minWidth, minHeight, scaleType, elevation, textSize, orientation, layout_weight
pub(crate) fn framework_layout_attribute_name(attribute_id: u32) -> Option<&'static str> {
    match attribute_id {
        0x0101_0034 => Some("textAppearance"),
        0x0101_0095 => Some("textSize"),
        0x0101_0098 => Some("textColor"),
        0x0101_00af => Some("gravity"),
        0x0101_00b3 => Some("layout_gravity"),
        0x0101_00c4 => Some("orientation"),
        0x0101_00d5 => Some("padding"),
        0x0101_00d6 => Some("paddingLeft"),
        0x0101_00d7 => Some("paddingTop"),
        0x0101_00d8 => Some("paddingRight"),
        0x0101_00d9 => Some("paddingBottom"),
        0x0101_00dc => Some("visibility"),
        0x0101_00f4 => Some("layout_width"),
        0x0101_00f5 => Some("layout_height"),
        0x0101_00f6 => Some("layout_margin"),
        0x0101_00f7 => Some("layout_marginLeft"),
        0x0101_00f8 => Some("layout_marginTop"),
        0x0101_00f9 => Some("layout_marginRight"),
        0x0101_00fa => Some("layout_marginBottom"),
        0x0101_011d => Some("scaleType"),
        0x0101_0121 => Some("tint"),
        0x0101_013f => Some("minWidth"),
        0x0101_0140 => Some("minHeight"),
        0x0101_0181 => Some("layout_weight"),
        0x0101_03b3 => Some("paddingStart"),
        0x0101_03b4 => Some("paddingEnd"),
        0x0101_03b5 => Some("layout_marginStart"),
        0x0101_03b6 => Some("layout_marginEnd"),
        0x0101_0440 => Some("elevation"),
        _ => None,
    }
}

// cite: frameworks-base public-final.xml#Theme.Material, Theme.Holo, Theme.DeviceDefault
// cite: frameworks-base themes_material.xml#windowActionBar, windowNoTitle
// cite: frameworks-base config_material.xml#config_windowActionBarSupported
pub(crate) fn framework_theme_has_decor_action_bar(resource_id: u32) -> Option<bool> {
    if resource_id >> 16 != 0x0103 {
        return None;
    }

    Some(matches!(
        resource_id,
        0x0103_006b
            | 0x0103_006e
            | 0x0103_0119
            | 0x0103_0128
            | 0x0103_012b
            | 0x0103_013f
            | 0x0103_0223..=0x0103_0224
            | 0x0103_0233
            | 0x0103_0237..=0x0103_0238
            | 0x0103_02d5
            | 0x0103_02e2
    ))
}

// cite: frameworks-base public-final.xml#Theme.Dialog, Theme.Material.Light.Dialog, Theme.Material.Light.DialogWhenLarge.NoActionBar
pub(crate) fn is_floating_window_theme(resource_id: u32) -> bool {
    matches!(
        resource_id,
        0x0103_000b
            | 0x0103_0059
            | 0x0103_005a
            | 0x0103_006f..=0x0103_007c
            | 0x0103_012e..=0x0103_013b
            | 0x0103_0225..=0x0103_022c
            | 0x0103_0232
            | 0x0103_0239..=0x0103_0240
            | 0x0103_0245
            | 0x0103_02d1
            | 0x0103_02d2
            | 0x0103_02d8
    )
}

// cite: frameworks-base public-final.xml#Theme.Translucent, Theme.WallpaperSettings, Theme.Holo.Panel
// cite: frameworks-base themes.xml#windowIsTranslucent
pub(crate) fn is_translucent_window_theme(resource_id: u32) -> bool {
    matches!(
        resource_id,
        0x0103_000f..=0x0103_0011
            | 0x0103_0054..=0x0103_0055
            | 0x0103_0059..=0x0103_005a
            | 0x0103_0061..=0x0103_0062
            | 0x0103_007b..=0x0103_007c
            | 0x0103_007f
            | 0x0103_013a..=0x0103_013b
            | 0x0103_013e
            | 0x0103_022d
            | 0x0103_0232
            | 0x0103_0245
    )
}

// cite: frameworks-base public-final.xml#Theme.Material.Light, Theme.Material.Light.NoActionBar
// cite: frameworks-base themes_material.xml#windowBackground
// cite: frameworks-base colors_material.xml#background_material_light, background_material_dark
pub(crate) fn framework_theme_window_background(resource_id: u32) -> Option<u32> {
    match resource_id {
        0x0103_0237 | 0x0103_0238 | 0x0103_0241 | 0x0103_0242 | 0x0103_0243 | 0x0103_02d5 => {
            Some(0xfffa_fafa)
        }
        0x0103_0224 | 0x0103_022e | 0x0103_022f | 0x0103_0230 => Some(0xff30_3030),
        _ => None,
    }
}

// cite: frameworks-base themes_material.xml#textColorPrimary
// cite: frameworks-base colors_material.xml#primary_text_default_material_light, primary_text_default_material_dark
pub(crate) fn framework_theme_text_color_primary(resource_id: u32) -> Option<u32> {
    match resource_id {
        0x0103_0237 | 0x0103_0238 | 0x0103_0241 | 0x0103_0242 | 0x0103_0243 | 0x0103_02d5 => {
            Some(0xde00_0000)
        }
        0x0103_0224 | 0x0103_022e | 0x0103_022f | 0x0103_0230 => Some(0xffff_ffff),
        _ => None,
    }
}

// cite: frameworks-base themes_material.xml#textColorSecondary
// cite: frameworks-base colors_material.xml#secondary_text_default_material_light, secondary_text_default_material_dark
pub(crate) fn framework_theme_text_color_secondary(resource_id: u32) -> Option<u32> {
    match resource_id {
        0x0103_0237 | 0x0103_0238 | 0x0103_0241 | 0x0103_0242 | 0x0103_0243 | 0x0103_02d5 => {
            Some(0x8a00_0000)
        }
        0x0103_0224 | 0x0103_022e | 0x0103_022f | 0x0103_0230 => Some(0xb3ff_ffff),
        _ => None,
    }
}

// cite: frameworks-base public-final.xml#textColorPrimary, textColorSecondary, windowBackground
pub(crate) fn framework_theme_color_attribute(
    theme_resource_id: u32,
    attribute_id: u32,
) -> Option<u32> {
    match attribute_id {
        0x0101_0036 => framework_theme_text_color_primary(theme_resource_id),
        0x0101_0038 => framework_theme_text_color_secondary(theme_resource_id),
        0x0101_0054 => framework_theme_window_background(theme_resource_id),
        _ => None,
    }
}

// cite: frameworks-base attrs.xml#actionBarSize
// cite: frameworks-base dimens_material.xml#action_bar_default_height_material, list_item_padding_horizontal_material, action_bar_content_inset_material
// cite: frameworks-base themes_material.xml#listPreferredItemHeight, listPreferredItemHeightSmall, listPreferredItemPaddingLeft, listPreferredItemPaddingRight, listPreferredItemPaddingStart, listPreferredItemPaddingEnd
pub(crate) fn framework_attr_dimension_px(attribute_id: u32) -> Option<i32> {
    match attribute_id {
        0x0101_02eb => Some(56),
        0x0101_004d => Some(64),
        0x0101_0387 => Some(48),
        0x0101_03a3 | 0x0101_03a4 | 0x0101_03bd | 0x0101_03be => Some(16),
        _ => None,
    }
}

// cite: frameworks-base themes_material.xml#textAppearanceLarge, textAppearanceMedium, textAppearanceSmall, textAppearanceListItem, textAppearanceListItemSmall, textAppearanceListItemSecondary
// cite: frameworks-base dimens_material.xml#text_size_large_material, text_size_medium_material, text_size_small_material, text_size_subhead_material, text_size_body_1_material
pub(crate) fn framework_text_appearance_size_px(attribute_id: u32) -> Option<i32> {
    match attribute_id {
        0x0101_0040 => Some(22),
        0x0101_0041 => Some(18),
        0x0101_0042 | 0x0101_0432 => Some(14),
        0x0101_039e | 0x0101_039f => Some(16),
        _ => None,
    }
}

// cite: frameworks-base public-final.xml#cancel, ok
// cite: frameworks-base strings.xml#cancel, ok
pub(crate) fn string_resource(resource_id: u32) -> Option<&'static str> {
    match resource_id {
        0x0104_0000 => Some("Cancel"),
        0x0104_000a => Some("OK"),
        _ => None,
    }
}

// cite: frameworks-base colors_holo.xml#holo_blue_light, holo_blue_dark, holo_green_light, holo_green_dark, holo_red_light, holo_red_dark, holo_orange_light, holo_orange_dark, holo_purple, holo_blue_bright
// cite: frameworks-base public-final.xml#holo_blue_light, holo_blue_dark, holo_green_light, holo_green_dark, holo_red_light, holo_red_dark, holo_orange_light, holo_orange_dark, holo_purple, holo_blue_bright
pub(crate) fn color_resource(resource_id: u32) -> Option<u32> {
    match resource_id {
        0x0106_0000 => Some(0xffaa_aaaa),
        0x0106_000b => Some(0xffff_ffff),
        0x0106_000c => Some(0xff00_0000),
        0x0106_000d => Some(0x0000_0000),
        0x0106_000e => Some(0xff00_0000),
        0x0106_000f => Some(0xffff_ffff),
        0x0106_0012 => Some(0xff33_b5e5),
        0x0106_0013 => Some(0xff00_99cc),
        0x0106_0014 => Some(0xff99_cc00),
        0x0106_0015 => Some(0xff66_9900),
        0x0106_0016 => Some(0xffff_4444),
        0x0106_0017 => Some(0xffcc_0000),
        0x0106_0018 => Some(0xffff_bb33),
        0x0106_0019 => Some(0xffff_8800),
        0x0106_001a => Some(0xffaa_66cc),
        0x0106_001b => Some(0xff00_ddff),
        0x0106_001c => Some(0x0000_0000),
        _ => framework_system_color(resource_id),
    }
}

fn framework_system_color(resource_id: u32) -> Option<u32> {
    color_from_table(resource_id, 0x0106_001d, &SYSTEM_NEUTRAL1)
        .or_else(|| color_from_table(resource_id, 0x0106_002a, &SYSTEM_NEUTRAL2))
        .or_else(|| color_from_table(resource_id, 0x0106_0037, &SYSTEM_ACCENT1))
        .or_else(|| color_from_table(resource_id, 0x0106_0044, &SYSTEM_ACCENT2))
        .or_else(|| color_from_table(resource_id, 0x0106_0051, &SYSTEM_ACCENT3))
        .or_else(|| color_from_table(resource_id, 0x0106_005e, &SYSTEM_LIGHT_ROLES))
        .or_else(|| color_from_table(resource_id, 0x0106_0089, &SYSTEM_DARK_ROLES))
        .or_else(|| color_from_table(resource_id, 0x0106_00b4, &SYSTEM_FIXED_ROLES))
        .or_else(|| color_from_table(resource_id, 0x0106_00c0, &SYSTEM_OUTLINE_VARIANTS))
        .or_else(|| color_from_table(resource_id, 0x0106_00c5, &SYSTEM_ERROR_TONES))
}

fn color_from_table(resource_id: u32, first_id: u32, colors: &[u32]) -> Option<u32> {
    let index = resource_id.checked_sub(first_id)?;
    colors.get(index as usize).copied()
}

const SYSTEM_ACCENT1: [u32; 13] = [
    0xffff_ffff,
    0xfffe_fbff,
    0xffee_f0ff,
    0xffd9_e2ff,
    0xffb0_c6ff,
    0xff94_aae4,
    0xff7a_90c8,
    0xff60_76ac,
    0xff47_5d92,
    0xff2f_4578,
    0xff15_2e60,
    0xff00_1945,
    0xff00_0000,
];

const SYSTEM_ACCENT2: [u32; 13] = [
    0xffff_ffff,
    0xfffe_fbff,
    0xffee_f0ff,
    0xffdc_e2f9,
    0xffc0_c6dc,
    0xffa4_abc1,
    0xff8a_90a5,
    0xff70_778b,
    0xff57_5e71,
    0xff40_4659,
    0xff2a_3042,
    0xff15_1b2c,
    0xff00_0000,
];

const SYSTEM_ACCENT3: [u32; 13] = [
    0xffff_ffff,
    0xffff_fbff,
    0xffff_ebfa,
    0xfffd_d7fa,
    0xffe0_bbdd,
    0xffc3_a0c1,
    0xffa8_86a6,
    0xff8c_6d8c,
    0xff72_5572,
    0xff59_3d59,
    0xff41_2742,
    0xff2a_122c,
    0xff00_0000,
];

const SYSTEM_NEUTRAL1: [u32; 13] = [
    0xffff_ffff,
    0xfffe_fbff,
    0xfff1_f0f7,
    0xffe2_e2e9,
    0xffc6_c6cd,
    0xffab_abb1,
    0xff90_9097,
    0xff76_777d,
    0xff5d_5e64,
    0xff45_464c,
    0xff2f_3036,
    0xff1a_1b20,
    0xff00_0000,
];

const SYSTEM_NEUTRAL2: [u32; 13] = [
    0xffff_ffff,
    0xfffe_fbff,
    0xfff0_f0fa,
    0xffe1_e2ec,
    0xffc5_c6d0,
    0xffa9_abb4,
    0xff8f_9099,
    0xff75_7780,
    0xff5c_5e67,
    0xff44_464f,
    0xff2e_3038,
    0xff19_1b23,
    0xff00_0000,
];

const SYSTEM_ERROR_TONES: [u32; 13] = [
    0xffff_ffff,
    0xffff_fbf9,
    0xfffc_eeee,
    0xfff9_dedc,
    0xfff2_b8b5,
    0xffec_928e,
    0xffe4_6962,
    0xffdc_362e,
    0xffb3_261e,
    0xff8c_1d18,
    0xff60_1410,
    0xff41_0e0b,
    0xff00_0000,
];

const SYSTEM_LIGHT_ROLES: [u32; 43] = [
    0xff5e_73a9,
    0xffff_ffff,
    0xff2a_4174,
    0xffff_ffff,
    0xff6e_7488,
    0xffff_ffff,
    0xff3c_4255,
    0xffff_ffff,
    0xff8a_6a89,
    0xffff_ffff,
    0xff55_3a55,
    0xffff_ffff,
    0xfffa_f8ff,
    0xff1a_1b20,
    0xfffa_f8ff,
    0xff1a_1b20,
    0xfff4_f3fa,
    0xffff_ffff,
    0xffee_edf4,
    0xffe8_e7ef,
    0xffe2_e2e9,
    0xfffa_f8ff,
    0xffda_d9e0,
    0xffe1_e2ec,
    0xff40_434b,
    0xff5d_5f67,
    0xff8c_0009,
    0xffff_ffff,
    0xffda_342e,
    0xffff_ffff,
    0xffd9_e2ff,
    0xff44_464f,
    0xff00_0000,
    0xffe2_e2e9,
    0xffc5_c6d0,
    0xffe2_e2e9,
    0xffe2_e2e9,
    0xffe2_e2e9,
    0xff60_76ac,
    0xff70_778b,
    0xff8c_6d8c,
    0xff76_777d,
    0xff75_7780,
];

const SYSTEM_DARK_ROLES: [u32; 43] = [
    0xff7a_90c8,
    0xff00_0000,
    0xffb7_caff,
    0xff00_143b,
    0xff8a_90a5,
    0xff00_0000,
    0xffc4_cae1,
    0xff0f_1626,
    0xffa8_86a6,
    0xff00_0000,
    0xffe4_bfe2,
    0xff24_0d26,
    0xff12_1318,
    0xffe2_e2e9,
    0xff12_1318,
    0xfffc_faff,
    0xff1a_1b20,
    0xff0c_0e13,
    0xff1e_1f25,
    0xff28_2a2f,
    0xff33_343a,
    0xff38_393f,
    0xff12_1318,
    0xff44_464f,
    0xffc9_cad4,
    0xffa1_a2ac,
    0xffff_bab1,
    0xff37_0001,
    0xffff_5449,
    0xff00_0000,
    0xff2f_4578,
    0xffc5_c6d0,
    0xffff_ffff,
    0xff1a_1b20,
    0xff44_464f,
    0xff1a_1b20,
    0xff1a_1b20,
    0xff1a_1b20,
    0xff60_76ac,
    0xff70_778b,
    0xff8c_6d8c,
    0xff76_777d,
    0xff75_7780,
];

const SYSTEM_FIXED_ROLES: [u32; 12] = [
    0xff5e_73a9,
    0xff45_5b8f,
    0xffff_ffff,
    0xffff_ffff,
    0xff6e_7488,
    0xff55_5c6f,
    0xffff_ffff,
    0xffff_ffff,
    0xff8a_6a89,
    0xff70_5270,
    0xffff_ffff,
    0xffff_ffff,
];

const SYSTEM_OUTLINE_VARIANTS: [u32; 2] = [0xff79_7a83, 0xff81_838c];

// cite: frameworks-base public-final.xml#selectableItemBackground, selectableItemBackgroundBorderless
// cite: frameworks-base themes_material.xml#selectableItemBackground, selectableItemBackgroundBorderless
pub(crate) fn is_framework_drawable_theme_attribute(attribute_id: u32) -> bool {
    matches!(attribute_id, 0x0101_030e | 0x0101_045c)
}

// cite: frameworks-base public-final.xml#alert_dark_frame, sym_def_app_icon
pub(crate) fn is_framework_drawable_resource_id(resource_id: u32) -> bool {
    matches!(
        resource_id & 0xffff_0000,
        0x0108_0000 | 0x010d_0000 | 0x01d8_0000
    )
}

// cite: frameworks-base public-final.xml#alert_dark_frame, sym_def_app_icon
pub(crate) fn framework_drawable_resource_path(resource_id: u32) -> Option<&'static str> {
    is_framework_drawable_resource_id(resource_id).then_some("res/drawable/framework_drawable.png")
}

// cite: frameworks-base public-final.xml#alert_dark_frame, sym_def_app_icon
pub(crate) fn framework_drawable_vector(
    resource_id: u32,
) -> Option<(String, crate::ui::ResolvedVectorDrawable)> {
    if !is_framework_drawable_resource_id(resource_id) {
        return None;
    }
    Some((
        format!("android:drawable/0x{resource_id:08x}"),
        crate::ui::ResolvedVectorDrawable {
            viewport_width: 24.0,
            viewport_height: 24.0,
            intrinsic_width: Some(24.0),
            intrinsic_height: Some(24.0),
            tint_color: None,
            paths: vec![crate::ui::ResolvedVectorPath {
                data: "M6,4 H18 A2,2 0 0 1 20,6 V18 A2,2 0 0 1 18,20 H6 A2,2 0 0 1 4,18 V6 A2,2 0 0 1 6,4 Z M6,6 V18 H18 V6 Z".to_owned(),
                fill_color: 0xff00_0000,
                fill_alpha: 1.0,
                groups: Vec::new(),
            }],
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_holo_accent_colors_from_colors_holo_xml() {
        assert_eq!(color_resource(0x0106_0014), Some(0xff99_cc00));
        assert_eq!(color_resource(0x0106_0019), Some(0xffff_8800));
        assert_eq!(color_resource(0x0106_001b), Some(0xff00_ddff));
    }

    #[test]
    fn resolves_android_35_system_tonal_colors() {
        assert_eq!(color_resource(0x0106_0047), Some(0xffdc_e2f9));
        assert_eq!(color_resource(0x0106_0020), Some(0xffe2_e2e9));
        assert_eq!(color_resource(0x0106_00c8), Some(0xfff9_dedc));
    }

    #[test]
    fn resolves_android_35_material_role_colors() {
        assert_eq!(color_resource(0x0106_0060), Some(0xff2a_4174));
        assert_eq!(color_resource(0x0106_008b), Some(0xffb7_caff));
        assert_eq!(color_resource(0x0106_00c0), Some(0xff79_7a83));
        assert_eq!(color_resource(0x0106_00b4), Some(0xff5e_73a9));
    }

    #[test]
    fn unsupported_framework_colors_do_not_get_synthesized() {
        assert_eq!(color_resource(0x0106_00c2), None);
        assert_eq!(color_resource(0x0106_ffff), None);
    }

    // cite: frameworks-base colors_holo.xml#holo_blue_light, holo_blue_dark
    // cite: frameworks-base public-final.xml#holo_blue_light, holo_blue_dark
    #[test]
    fn resolves_holo_blue_framework_colors() {
        assert_eq!(color_resource(0x0106_0012), Some(0xff33_b5e5));
        assert_eq!(color_resource(0x0106_0013), Some(0xff00_99cc));
    }

    // cite: frameworks-base public-final.xml#alert_dark_frame, ic_menu_preferences, sym_def_app_icon
    #[test]
    fn resolves_all_framework_drawables_to_shared_square_placeholder() {
        let (first_source, first_vector) =
            framework_drawable_vector(0x0108_0000).expect("framework drawable should resolve");
        let (second_source, second_vector) =
            framework_drawable_vector(0x0108_0049).expect("ic_menu_preferences should resolve");
        let (mipmap_source, mipmap_vector) =
            framework_drawable_vector(0x010d_0000).expect("framework mipmap should resolve");
        assert_eq!(first_source, "android:drawable/0x01080000");
        assert_eq!(second_source, "android:drawable/0x01080049");
        assert_eq!(mipmap_source, "android:drawable/0x010d0000");
        assert_eq!(first_vector, second_vector);
        assert_eq!(first_vector, mipmap_vector);
        assert_eq!(first_vector.viewport_width, 24.0);
        assert_eq!(first_vector.viewport_height, 24.0);
        assert_eq!(first_vector.paths.len(), 1);
        assert!(framework_drawable_vector(0x0106_0000).is_none());
        assert!(framework_drawable_vector(0x7f08_0001).is_none());
    }
}
