use super::*;
use crate::native_library::NativeLibrary;
#[cfg(all(windows, target_arch = "x86_64"))]
use crate::native_library::{NativeOutcome, NativeParameter, APK_DIRECTORY};

pub(super) const DEX_ACC_NATIVE: u32 = 0x100;

pub(super) type NativeLibraries = RefCell<Vec<(String, Rc<NativeLibrary>)>>;

// cite: art descriptors_names.cc#MangleForJni
fn mangle(text: &str) -> String {
    let mut mangled = String::new();
    for character in text.chars() {
        match character {
            'A'..='Z' | 'a'..='z' | '0'..='9' => mangled.push(character),
            '.' | '/' => mangled.push('_'),
            '_' => mangled.push_str("_1"),
            ';' => mangled.push_str("_2"),
            '[' => mangled.push_str("_3"),
            _ => {
                for unit in character.encode_utf16(&mut [0; 2]) {
                    mangled.push_str(&format!("_0{unit:04x}"));
                }
            }
        }
    }
    mangled
}

// cite: art descriptors_names.cc#GetJniShortName
// cite: art java_vm_ext.cc#FindNativeMethod
fn jni_names(method: &DexMethodId) -> [String; 2] {
    let class = method
        .class_descriptor
        .trim_start_matches('L')
        .trim_end_matches(';');
    let short = format!("Java_{}_{}", mangle(class), mangle(&method.name));
    let long = format!("{short}__{}", mangle(&method.proto.parameters.concat()));
    [short, long]
}

impl DexProgram {
    // cite: libcore Runtime.java#loadLibrary0
    pub(super) fn load_native_library(&self, name: &str) -> std::result::Result<(), String> {
        if self
            .native_libraries
            .borrow()
            .iter()
            .any(|(loaded, _)| loaded == name)
        {
            return Ok(());
        }
        let file_name = format!("lib{name}.so");
        let not_found = || format!("couldn't find \"{file_name}\"");
        #[cfg(all(windows, target_arch = "x86_64"))]
        {
            let bytes = self
                .apk
                .as_ref()
                .and_then(|apk| {
                    apk.read_optional_file(&format!("{APK_DIRECTORY}/{file_name}"))
                        .ok()
                        .flatten()
                })
                .ok_or_else(not_found)?;
            let library = NativeLibrary::load(&bytes)
                .map_err(|reason| format!("dlopen failed: {reason} (\"{file_name}\")"))?;
            self.native_libraries
                .borrow_mut()
                .push((name.to_owned(), Rc::new(library)));
            Ok(())
        }
        #[cfg(not(all(windows, target_arch = "x86_64")))]
        Err(not_found())
    }

    pub(super) fn call_native_method(
        &self,
        resolved: &ResolvedMethod,
        arguments: &[DexValue],
    ) -> Result<Option<DexExecutionResult>> {
        if resolved.encoded_method.access_flags & DEX_ACC_NATIVE == 0 {
            return Ok(None);
        }
        let names = jni_names(&resolved.method);
        let found = self
            .native_libraries
            .borrow()
            .iter()
            .find_map(|(_, library)| {
                #[cfg(all(windows, target_arch = "x86_64"))]
                {
                    names
                        .iter()
                        .find_map(|name| library.symbol(name))
                        .map(|function| (Rc::clone(library), function))
                }
                #[cfg(not(all(windows, target_arch = "x86_64")))]
                match **library {}
            });
        let Some((library, function)): Option<(Rc<NativeLibrary>, usize)> = found else {
            return Ok(None);
        };
        #[cfg(all(windows, target_arch = "x86_64"))]
        {
            let is_static = resolved.encoded_method.access_flags & DEX_ACC_STATIC != 0;
            let proto = &resolved.method.proto;
            let mismatch = || {
                FenestraError::new(format!(
                    "native method arguments do not match {}.{}",
                    resolved.class_descriptor,
                    resolved.method.display_signature()
                ))
            };
            let receiver = if is_static {
                Err(resolved.class_descriptor.as_str())
            } else {
                Ok(arguments.first().cloned().ok_or_else(mismatch)?)
            };
            let mut register = usize::from(!is_static);
            let mut parameters = Vec::new();
            for descriptor in &proto.parameters {
                let value = arguments.get(register).ok_or_else(mismatch)?;
                parameters.push(native_parameter(descriptor, value).ok_or_else(mismatch)?);
                register += if matches!(descriptor.as_str(), "J" | "D") {
                    2
                } else {
                    1
                };
            }
            let outcome = library
                .invoke(function, receiver, parameters)
                .map_err(FenestraError::new)?;
            Ok(Some(self.native_result(&proto.return_type, outcome)))
        }
        #[cfg(not(all(windows, target_arch = "x86_64")))]
        {
            let _ = (function, arguments);
            match *library {}
        }
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    fn native_result(&self, return_type: &str, outcome: NativeOutcome) -> DexExecutionResult {
        if let Some((class_descriptor, message)) = outcome.thrown {
            let exception = self.allocate_object(class_descriptor);
            self.write_stored_instance_field(
                &exception,
                &DexFieldId {
                    class_descriptor: "Ljava/lang/Throwable;".to_owned(),
                    type_descriptor: "Ljava/lang/String;".to_owned(),
                    name: "detailMessage".to_owned(),
                },
                DexValue::String(Rc::from(message)),
            );
            return DexExecutionResult::Throw(exception);
        }
        let integer = outcome.integer;
        DexExecutionResult::Value(match return_type {
            "V" => return DexExecutionResult::Void,
            "Z" => DexValue::Int(i32::from(integer as u8)),
            "B" => DexValue::Int(i32::from(integer as i8)),
            "C" => DexValue::Int(i32::from(integer as u16)),
            "S" => DexValue::Int(i32::from(integer as i16)),
            "I" => DexValue::Int(integer as i32),
            "J" => DexValue::Long(integer as i64),
            "F" => DexValue::Float(f32::from_bits(outcome.floating as u32)),
            "D" => DexValue::Long(outcome.floating as i64),
            _ => outcome.object.unwrap_or(DexValue::Null),
        })
    }
}

#[cfg(all(windows, target_arch = "x86_64"))]
fn native_parameter(descriptor: &str, value: &DexValue) -> Option<NativeParameter> {
    Some(match (descriptor, value) {
        ("Z" | "B" | "C" | "S" | "I" | "J", DexValue::Int(value)) => {
            NativeParameter::Integer(i64::from(*value) as u64)
        }
        ("J", DexValue::Long(value)) => NativeParameter::Integer(*value as u64),
        ("F", DexValue::Float(value)) => NativeParameter::Floating(u64::from(value.to_bits())),
        ("F" | "D", DexValue::Int(bits)) => NativeParameter::Floating(u64::from(*bits as u32)),
        ("D", DexValue::Long(bits)) => NativeParameter::Floating(*bits as u64),
        (_, value) if descriptor.starts_with(['L', '[']) => NativeParameter::Object(match value {
            DexValue::Null | DexValue::Int(0) => None,
            object => Some(object.clone()),
        }),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // cite: art descriptors_names.cc#GetJniShortName, MangleForJni
    #[test]
    fn jni_names_follow_art_mangling() {
        let method = DexMethodId {
            class_descriptor: "Lcom/example/my_app/Outer$Inner;".to_owned(),
            name: "do_it".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "VLL".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec!["Ljava/lang/String;".to_owned(), "[I".to_owned()],
            },
        };
        assert_eq!(
            jni_names(&method),
            [
                "Java_com_example_my_1app_Outer_00024Inner_do_1it",
                "Java_com_example_my_1app_Outer_00024Inner_do_1it__Ljava_lang_String_2_3I",
            ]
        );
    }
}
