pub(crate) mod display;

use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, InstanceFieldSpec, MethodSpec,
    StaticFieldSpec, StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base SensorManager.java#SensorManager
// cite: frameworks-base Sensor.java#Sensor
// cite: frameworks-base SensorEvent.java#SensorEvent
// cite: frameworks-base SensorEventListener.java#SensorEventListener
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/hardware/SensorManager;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            // cite: frameworks-base SensorManager.java#SENSOR_DELAY_FASTEST, SENSOR_DELAY_GAME, SENSOR_DELAY_UI, SENSOR_DELAY_NORMAL
            StaticFieldSpec {
                name: "SENSOR_DELAY_FASTEST",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0),
            },
            StaticFieldSpec {
                name: "SENSOR_DELAY_GAME",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
            StaticFieldSpec {
                name: "SENSOR_DELAY_UI",
                type_descriptor: "I",
                value: StaticFieldValue::Int(2),
            },
            StaticFieldSpec {
                name: "SENSOR_DELAY_NORMAL",
                type_descriptor: "I",
                value: StaticFieldValue::Int(3),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base SensorManager.java#getDefaultSensor
            MethodSpec {
                name: "getDefaultSensor",
                proto: "(I)Landroid/hardware/Sensor;",
                handler: get_default_sensor,
            },
            MethodSpec {
                name: "getDefaultSensor",
                proto: "(IZ)Landroid/hardware/Sensor;",
                handler: get_default_sensor,
            },
            // cite: frameworks-base SensorManager.java#getSensorList
            MethodSpec {
                name: "getSensorList",
                proto: "(I)Ljava/util/List;",
                handler: get_sensor_list,
            },
            // cite: frameworks-base SensorManager.java#registerListener
            MethodSpec {
                name: "registerListener",
                proto: "(Landroid/hardware/SensorEventListener;Landroid/hardware/Sensor;I)Z",
                handler: return_one,
            },
            MethodSpec {
                name: "registerListener",
                proto: "(Landroid/hardware/SensorEventListener;Landroid/hardware/Sensor;II)Z",
                handler: return_one,
            },
            MethodSpec {
                name: "registerListener",
                proto: "(Landroid/hardware/SensorEventListener;Landroid/hardware/Sensor;ILandroid/os/Handler;)Z",
                handler: return_one,
            },
            // cite: frameworks-base SensorManager.java#unregisterListener
            MethodSpec {
                name: "unregisterListener",
                proto: "(Landroid/hardware/SensorEventListener;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "unregisterListener",
                proto: "(Landroid/hardware/SensorEventListener;Landroid/hardware/Sensor;)V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/hardware/Sensor;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            // cite: frameworks-base Sensor.java#TYPE_ACCELEROMETER, TYPE_MAGNETIC_FIELD, TYPE_ORIENTATION, TYPE_GYROSCOPE, TYPE_LIGHT
            StaticFieldSpec {
                name: "TYPE_ALL",
                type_descriptor: "I",
                value: StaticFieldValue::Int(-1),
            },
            StaticFieldSpec {
                name: "TYPE_ACCELEROMETER",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
            StaticFieldSpec {
                name: "TYPE_MAGNETIC_FIELD",
                type_descriptor: "I",
                value: StaticFieldValue::Int(2),
            },
            StaticFieldSpec {
                name: "TYPE_ORIENTATION",
                type_descriptor: "I",
                value: StaticFieldValue::Int(3),
            },
            StaticFieldSpec {
                name: "TYPE_GYROSCOPE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(4),
            },
            StaticFieldSpec {
                name: "TYPE_LIGHT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(5),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Sensor.java#getType
            MethodSpec {
                name: "getType",
                proto: "()I",
                handler: sensor_get_type,
            },
            // cite: frameworks-base Sensor.java#getName
            MethodSpec {
                name: "getName",
                proto: "()Ljava/lang/String;",
                handler: sensor_get_name,
            },
            // cite: frameworks-base Sensor.java#getMaximumRange
            MethodSpec {
                name: "getMaximumRange",
                proto: "()F",
                handler: sensor_get_max_range,
            },
            // cite: frameworks-base Sensor.java#getResolution
            MethodSpec {
                name: "getResolution",
                proto: "()F",
                handler: sensor_get_resolution,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/hardware/SensorEvent;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[
            InstanceFieldSpec {
                name: "values",
                type_descriptor: "[F",
                default: default_null,
                writable: true,
            },
            InstanceFieldSpec {
                name: "sensor",
                type_descriptor: "Landroid/hardware/Sensor;",
                default: default_null,
                writable: true,
            },
            InstanceFieldSpec {
                name: "accuracy",
                type_descriptor: "I",
                default: default_zero,
                writable: true,
            },
            InstanceFieldSpec {
                name: "timestamp",
                type_descriptor: "J",
                default: default_long_zero,
                writable: true,
            },
        ],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/hardware/SensorEventListener;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn sensor_type_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/hardware/Sensor;".to_owned(),
        name: "mType".to_owned(),
        type_descriptor: "I".to_owned(),
    }
}

fn default_null(_ctx: &FrameworkFieldContext<'_>, _object: &DexValue) -> Option<DexValue> {
    Some(DexValue::Null)
}

fn default_zero(_ctx: &FrameworkFieldContext<'_>, _object: &DexValue) -> Option<DexValue> {
    Some(DexValue::Int(0))
}

fn default_long_zero(_ctx: &FrameworkFieldContext<'_>, _object: &DexValue) -> Option<DexValue> {
    Some(DexValue::Long(0))
}

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_one(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn allocate_sensor(call: &mut FrameworkCall<'_>, sensor_type: i32) -> DexValue {
    let sensor = call.alloc_object("Landroid/hardware/Sensor;");
    call.write_field(&sensor, &sensor_type_field(), DexValue::Int(sensor_type));
    sensor
}

// cite: frameworks-base SensorManager.java#getDefaultSensor
fn get_default_sensor(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(sensor_type)) = call.arg(1) else {
        return Ok(None);
    };
    let sensor = allocate_sensor(call, *sensor_type);
    Ok(Some(DexExecutionResult::Value(sensor)))
}

// cite: frameworks-base SensorManager.java#getSensorList
fn get_sensor_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(sensor_type)) = call.arg(1) else {
        return Ok(None);
    };
    let list = call.alloc_object("Ljava/util/ArrayList;");
    let list_key = call.value_identity_key(&list);
    let entries = if *sensor_type == -1 {
        vec![
            allocate_sensor(call, 1),
            allocate_sensor(call, 2),
            allocate_sensor(call, 4),
        ]
    } else {
        vec![allocate_sensor(call, *sensor_type)]
    };
    call.collections_mut()
        .list_entries
        .insert(list_key, entries);
    Ok(Some(DexExecutionResult::Value(list)))
}

// cite: frameworks-base Sensor.java#getType
fn sensor_get_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let sensor_type = match call.read_field(receiver, &sensor_type_field()) {
        Some(DexValue::Int(v)) => v,
        _ => 1,
    };
    Ok(Some(DexExecutionResult::Int(sensor_type)))
}

// cite: frameworks-base Sensor.java#getName
fn sensor_get_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let name = match call.read_field(receiver, &sensor_type_field()) {
        Some(DexValue::Int(1)) => "Accelerometer",
        Some(DexValue::Int(2)) => "Magnetic Field",
        Some(DexValue::Int(3)) => "Orientation",
        Some(DexValue::Int(4)) => "Gyroscope",
        Some(DexValue::Int(5)) => "Light",
        _ => "Sensor",
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        name,
    )))))
}

// cite: frameworks-base Sensor.java#getMaximumRange
fn sensor_get_max_range(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Float(19.6133))))
}

// cite: frameworks-base Sensor.java#getResolution
fn sensor_get_resolution(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Float(0.01))))
}
