//! Categoría `core`: cargador, instancia, validación y extensiones.
//!
//! Es la base de la cadena. Nada de este módulo conoce dispositivos, superficies
//! ni pases. La instancia se destruye sola y exige que el dispositivo ya no
//! exista, por eso `Context` la declara después del dispositivo.

use std::fmt;

use ash::vk;

#[cfg(target_os = "linux")]
const PLATFORM_EXTENSION: &std::ffi::CStr = c"VK_KHR_xlib_surface";
#[cfg(not(target_os = "linux"))]
const PLATFORM_EXTENSION: &std::ffi::CStr = c"VK_KHR_win32_surface";
const SURFACE_EXTENSIONS: [&std::ffi::CStr; 2] = [c"VK_KHR_surface", PLATFORM_EXTENSION];

/// Extensiones de instancia para la plataforma de presentación.
#[cfg(target_os = "linux")]
pub const REQUIRED_INSTANCE_EXTENSIONS: [&str; 2] = ["VK_KHR_surface", "VK_KHR_xlib_surface"];
/// Extensiones de instancia para la plataforma de presentación.
#[cfg(not(target_os = "linux"))]
pub const REQUIRED_INSTANCE_EXTENSIONS: [&str; 2] = ["VK_KHR_surface", "VK_KHR_win32_surface"];

/// Capa de validación que se pide cuando el contexto arranca en modo estricto.
const VALIDATION_LAYER: &str = "VK_LAYER_KHRONOS_validation";

/// Fallo al hablar con el cargador o el driver.
#[derive(Debug)]
pub enum Error {
    /// No se pudo cargar el cargador de Vulkan.
    Loader(ash::LoadingError),
    /// Una llamada de Vulkan devolvió un código de error.
    Vulkan(vk::Result),
    /// Faltan extensiones de instancia obligatorias.
    MissingExtensions(Vec<&'static str>),
    /// Se pidió validación y la capa no está instalada.
    MissingLayer(String),
    /// No hay ningún dispositivo físico utilizable.
    NoDevice,
    /// El equipo o el contexto no ofrece algo que este corte exige.
    Unsupported(&'static str),
    /// La familia de cola de gráficos no puede presentar en esta superficie.
    NoPresentQueue,
    /// La swapchain ya no sirve para el tamaño actual; hay que recrearla.
    OutOfDate,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Loader(error) => write!(formatter, "no se pudo cargar el cargador: {error}"),
            Self::Vulkan(result) => write!(formatter, "Vulkan devolvió {result:?}"),
            Self::MissingExtensions(list) => {
                write!(formatter, "faltan extensiones: {}", list.join(", "))
            }
            Self::MissingLayer(layer) => write!(formatter, "falta la capa {layer}"),
            Self::NoDevice => write!(formatter, "no hay ningún dispositivo físico utilizable"),
            Self::Unsupported(what) => write!(formatter, "no se puede usar {what} en este equipo"),
            Self::NoPresentQueue => write!(
                formatter,
                "la familia de cola de gráficos no admite presentación en esta superficie"
            ),
            Self::OutOfDate => write!(formatter, "la swapchain está desactualizada"),
        }
    }
}

impl std::error::Error for Error {}

/// Instancia de Vulkan con su mensajería de depuración opcional.
pub(crate) struct Instance {
    raw: ash::Instance,
    debug: Option<ash::ext::debug_utils::Instance>,
    messenger: Option<vk::DebugUtilsMessengerEXT>,
    /// El cargador se conserva porque las tablas de funciones de la instancia y
    /// del dispositivo apuntan a la DLL que él mantiene cargada. Soltarlo antes
    /// deja punteros colgando y provoca una violación de acceso.
    _entry: ash::Entry,
    api: u32,
    extensions: Vec<String>,
}

pub(crate) fn presentation_api_minimum() -> u32 {
    match option_env!("PLUSD_COMPILED_VK_SHADER_TARGET") {
        Some("vulkan1.4") => vk::make_api_version(0, 1, 4, 0),
        _ => vk::API_VERSION_1_3,
    }
}

impl Instance {
    /// Carga el cargador, comprueba extensiones y crea la instancia.
    pub(crate) fn create(validation: bool, presentation: bool) -> Result<Self, Error> {
        // SAFETY: cargar el cargador solo resuelve símbolos; no crea objetos ni
        // asume estado global. La versión se consulta antes de crear nada.
        let entry = unsafe { ash::Entry::load() }.map_err(Error::Loader)?;
        let api = match unsafe { entry.try_enumerate_instance_version() } {
            Ok(Some(version)) => version,
            Ok(None) => vk::API_VERSION_1_0,
            Err(result) => return Err(Error::Vulkan(result)),
        };
        if presentation && api < presentation_api_minimum() {
            return Err(Error::Unsupported(
                "versión Vulkan del cargador para el perfil de shaders",
            ));
        }
        // SAFETY: `None` significa sin capa; el cargador devuelve una lista propia.
        let available = unsafe { entry.enumerate_instance_extension_properties(None) }
            .map_err(Error::Vulkan)?;
        let extensions: Vec<String> = available
            .iter()
            .map(|extension| match extension.extension_name_as_c_str() {
                Ok(name) => name.to_string_lossy().into_owned(),
                Err(_) => String::new(),
            })
            .collect();
        let missing = missing_extensions(&extensions);
        if !missing.is_empty() {
            return Err(Error::MissingExtensions(missing));
        }

        let mut extension_names = SURFACE_EXTENSIONS.to_vec();
        let mut layer_names: Vec<&std::ffi::CStr> = Vec::new();
        if validation {
            // SAFETY: el cargador devuelve una lista propia de capas.
            let layers =
                unsafe { entry.enumerate_instance_layer_properties() }.map_err(Error::Vulkan)?;
            let found = layers.iter().any(|layer| {
                layer
                    .layer_name_as_c_str()
                    .map(|name| name == c"VK_LAYER_KHRONOS_validation")
                    .unwrap_or(false)
            });
            if !found {
                return Err(Error::MissingLayer(VALIDATION_LAYER.to_owned()));
            }
            layer_names.push(c"VK_LAYER_KHRONOS_validation");
            extension_names.push(c"VK_EXT_debug_utils");
        }

        let extension_pointers: Vec<*const std::ffi::c_char> =
            extension_names.iter().map(|name| name.as_ptr()).collect();
        let layer_pointers: Vec<*const std::ffi::c_char> =
            layer_names.iter().map(|name| name.as_ptr()).collect();
        let application = vk::ApplicationInfo::default()
            .application_name(c"PlusD")
            .engine_name(c"PlusD")
            .api_version(api);
        let mut create_info = vk::InstanceCreateInfo::default()
            .application_info(&application)
            .enabled_extension_names(&extension_pointers);
        if !layer_pointers.is_empty() {
            create_info = create_info.enabled_layer_names(&layer_pointers);
        }
        // SAFETY: los punteros de nombres apuntan a literales de vida estática y
        // `create_info` los sobrevive durante la llamada. No se pasan callbacks
        // de asignación. La instancia se destruye en `Drop`.
        let raw = unsafe { entry.create_instance(&create_info, None) }.map_err(Error::Vulkan)?;
        let (debug, messenger) = if validation {
            // La tabla de `VK_EXT_debug_utils` ya está habilitada en la instancia.
            let debug = ash::ext::debug_utils::Instance::new(&entry, &raw);
            let messenger = Self::create_messenger(&debug)?;
            (Some(debug), Some(messenger))
        } else {
            (None, None)
        };

        Ok(Self {
            raw,
            debug,
            messenger,
            _entry: entry,
            api,
            extensions,
        })
    }

    fn create_messenger(
        debug: &ash::ext::debug_utils::Instance,
    ) -> Result<vk::DebugUtilsMessengerEXT, Error> {
        let info = vk::DebugUtilsMessengerCreateInfoEXT::default()
            .message_severity(
                vk::DebugUtilsMessageSeverityFlagsEXT::ERROR
                    | vk::DebugUtilsMessageSeverityFlagsEXT::WARNING,
            )
            .message_type(
                vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
                    | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
                    | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE,
            )
            .pfn_user_callback(Some(debug_callback));
        // SAFETY: la instancia está viva, `info` es válido durante la llamada y la
        // extensión `VK_EXT_debug_utils` está habilitada en esta instancia.
        unsafe { debug.create_debug_utils_messenger(&info, None) }.map_err(Error::Vulkan)
    }

    pub(crate) fn raw(&self) -> &ash::Instance {
        &self.raw
    }

    pub(crate) fn entry(&self) -> &ash::Entry {
        &self._entry
    }

    pub(crate) fn api(&self) -> u32 {
        self.api
    }

    pub(crate) fn extensions(&self) -> &[String] {
        &self.extensions
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: la mensajería y la instancia se destruyen una sola vez, en ese
        // orden, y ningún objeto hijo sigue vivo porque `Context` declara el
        // dispositivo antes que la instancia.
        unsafe {
            if let (Some(debug), Some(messenger)) = (self.debug.take(), self.messenger.take()) {
                debug.destroy_debug_utils_messenger(messenger, None);
            }
            self.raw.destroy_instance(None);
        }
    }
}

/// Escribe una versión de Vulkan como `mayor.menor.parche`.
pub fn api_text(version: u32) -> String {
    format!(
        "{}.{}.{}",
        vk::api_version_major(version),
        vk::api_version_minor(version),
        vk::api_version_patch(version)
    )
}

/// Devuelve las extensiones requeridas que no aparecen en `available`.
pub fn missing_extensions(available: &[String]) -> Vec<&'static str> {
    REQUIRED_INSTANCE_EXTENSIONS
        .iter()
        .copied()
        .filter(|required| !available.iter().any(|name| name == required))
        .collect()
}

unsafe extern "system" fn debug_callback(
    severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    _types: vk::DebugUtilsMessageTypeFlagsEXT,
    data: *const vk::DebugUtilsMessengerCallbackDataEXT<'_>,
    _user: *mut std::ffi::c_void,
) -> vk::Bool32 {
    if data.is_null() {
        return vk::FALSE;
    }
    // SAFETY: el cargador garantiza un puntero válido durante la llamada.
    let message = unsafe { (*data).p_message };
    let text = if message.is_null() {
        String::from("<sin mensaje>")
    } else {
        // SAFETY: `p_message` apunta a una cadena terminada en cero mientras dure
        // la llamada; se copia antes de devolver.
        unsafe { std::ffi::CStr::from_ptr(message) }
            .to_string_lossy()
            .into_owned()
    };
    if severity.contains(vk::DebugUtilsMessageSeverityFlagsEXT::ERROR) {
        eprintln!("Vulkan validation error: {text}");
    } else {
        eprintln!("Vulkan validation: {text}");
    }
    vk::FALSE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_text_reads_major_minor_patch() {
        assert_eq!(api_text(vk::API_VERSION_1_0), "1.0.0");
        assert_eq!(api_text(vk::API_VERSION_1_2), "1.2.0");
        assert_eq!(api_text(vk::API_VERSION_1_3), "1.3.0");
    }

    #[test]
    fn missing_extensions_reports_only_the_absent_ones() {
        let available = vec!["VK_KHR_surface".to_owned()];
        assert_eq!(
            missing_extensions(&available),
            vec![REQUIRED_INSTANCE_EXTENSIONS[1]]
        );
        let complete = REQUIRED_INSTANCE_EXTENSIONS.map(str::to_owned);
        assert!(missing_extensions(&complete).is_empty());
    }
}
