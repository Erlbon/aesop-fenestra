use crate::framework::{
    FrameworkClassSpec, StaticFieldSpec, StaticFieldValue, ACC_PUBLIC, ACC_STATIC,
};

// cite: frameworks-base Build.java#Build, SUPPORTED_ABIS, SUPPORTED_64_BIT_ABIS, SUPPORTED_32_BIT_ABIS, VERSION, FINGERPRINT, MANUFACTURER, MODEL, BRAND, DEVICE, PRODUCT, HARDWARE, BOARD, SDK_INT
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/os/Build;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "FINGERPRINT",
                type_descriptor: "Ljava/lang/String;",
                value: StaticFieldValue::Str(
                    "aesopfenestra/generic/generic:14/UNKNOWN/0:user/release-keys",
                ),
            },
            StaticFieldSpec {
                name: "MANUFACTURER",
                type_descriptor: "Ljava/lang/String;",
                value: StaticFieldValue::Str("aesopfenestra"),
            },
            StaticFieldSpec {
                name: "BRAND",
                type_descriptor: "Ljava/lang/String;",
                value: StaticFieldValue::Str("aesopfenestra"),
            },
            StaticFieldSpec {
                name: "MODEL",
                type_descriptor: "Ljava/lang/String;",
                value: StaticFieldValue::Str("generic"),
            },
            StaticFieldSpec {
                name: "DEVICE",
                type_descriptor: "Ljava/lang/String;",
                value: StaticFieldValue::Str("generic"),
            },
            StaticFieldSpec {
                name: "PRODUCT",
                type_descriptor: "Ljava/lang/String;",
                value: StaticFieldValue::Str("generic"),
            },
            StaticFieldSpec {
                name: "HARDWARE",
                type_descriptor: "Ljava/lang/String;",
                value: StaticFieldValue::Str("generic"),
            },
            StaticFieldSpec {
                name: "BOARD",
                type_descriptor: "Ljava/lang/String;",
                value: StaticFieldValue::Str("generic"),
            },
            StaticFieldSpec {
                name: "SUPPORTED_ABIS",
                type_descriptor: "[Ljava/lang/String;",
                value: StaticFieldValue::StrArray(&["x86_64"]),
            },
            StaticFieldSpec {
                name: "SUPPORTED_64_BIT_ABIS",
                type_descriptor: "[Ljava/lang/String;",
                value: StaticFieldValue::StrArray(&["x86_64"]),
            },
            StaticFieldSpec {
                name: "SUPPORTED_32_BIT_ABIS",
                type_descriptor: "[Ljava/lang/String;",
                value: StaticFieldValue::StrArray(&[]),
            },
        ],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/os/Build$VERSION;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC,
        new_instance: None,
        enum_constants: &[],
        // cite: frameworks-base Build.java#RELEASE, CODENAME, INCREMENTAL
        static_fields: &[
            StaticFieldSpec {
                name: "SDK_INT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(35),
            },
            StaticFieldSpec {
                name: "RELEASE",
                type_descriptor: "Ljava/lang/String;",
                value: StaticFieldValue::Str("15"),
            },
            StaticFieldSpec {
                name: "CODENAME",
                type_descriptor: "Ljava/lang/String;",
                value: StaticFieldValue::Str("REL"),
            },
            StaticFieldSpec {
                name: "INCREMENTAL",
                type_descriptor: "Ljava/lang/String;",
                value: StaticFieldValue::Str("0"),
            },
        ],
        instance_fields: &[],
        methods: &[],
    },
];
