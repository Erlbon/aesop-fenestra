#[cfg(all(windows, target_arch = "x86_64"))]
mod bionic;
#[cfg(all(windows, target_arch = "x86_64"))]
mod call;
pub(crate) mod files;
#[cfg(all(windows, target_arch = "x86_64"))]
mod jni;
#[cfg(all(windows, target_arch = "x86_64"))]
mod loader;

use crate::dex_interpreter::DexValue;

pub(crate) enum NativeParameter {
    Integer(u64),
    Floating(u64),
    Object(Option<DexValue>),
}

pub(crate) struct NativeOutcome {
    pub(crate) integer: u64,
    pub(crate) floating: u64,
    pub(crate) object: Option<DexValue>,
    pub(crate) thrown: Option<(String, String)>,
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) const APK_DIRECTORY: &str = "lib/x86_64";

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) struct NativeLibrary {
    image: loader::LoadedImage,
}

#[cfg(all(windows, target_arch = "x86_64"))]
impl NativeLibrary {
    // cite: art java_vm_ext.cc#LoadNativeLibrary
    pub(crate) fn load(file: &[u8]) -> Result<Self, String> {
        if !(cfg!(test) || crate::app_box::inside()) {
            return Err("native code runs only inside the app's box".to_owned());
        }
        let image = loader::load(file, bionic::symbol)?;
        if image.symbol("JNI_OnLoad").is_some() {
            return Err("JNI_OnLoad is not supported".to_owned());
        }
        for &initializer in &image.initializers {
            unsafe { call::call(initializer, &[]) };
        }
        Ok(Self { image })
    }

    pub(crate) fn symbol(&self, name: &str) -> Option<usize> {
        self.image.symbol(name)
    }

    // cite: art art_method.h#Invoke
    pub(crate) fn invoke(
        &self,
        function: usize,
        receiver: Result<DexValue, &str>,
        parameters: Vec<NativeParameter>,
    ) -> Result<NativeOutcome, String> {
        use call::NativeArgument;

        jni::clear();
        let receiver = match receiver {
            Ok(object) => jni::reference(object),
            Err(class_descriptor) => jni::class_reference(class_descriptor),
        };
        let mut arguments = vec![
            NativeArgument::Integer(jni::environment()?),
            NativeArgument::Integer(receiver),
        ];
        arguments.extend(parameters.into_iter().map(|parameter| match parameter {
            NativeParameter::Integer(value) => NativeArgument::Integer(value),
            NativeParameter::Floating(value) => NativeArgument::Floating(value),
            NativeParameter::Object(object) => {
                NativeArgument::Integer(object.map_or(0, jni::reference))
            }
        }));
        let returned = unsafe { call::call(function, &arguments) };
        Ok(NativeOutcome {
            integer: returned.integer,
            floating: returned.floating,
            object: jni::value_of(returned.integer),
            thrown: jni::take_thrown(),
        })
    }
}

#[cfg(not(all(windows, target_arch = "x86_64")))]
pub(crate) enum NativeLibrary {}
