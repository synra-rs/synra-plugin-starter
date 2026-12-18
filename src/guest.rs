//! The same component handles background actions, device events and the native page.

#![forbid(unsafe_code)]

use synra_plugin_sdk::{Error, Outcome, exports};

pub(crate) struct Plugin;

impl exports::synra::plugin::lifecycle::Guest for Plugin {
    fn activate(_config_json: String) -> Outcome {
        // Synra routes only actions listed in the installed manifest.
        Outcome::Ok(String::new())
    }

    fn deactivate() {
        crate::view::reset();
        crate::actions::tickets::clear();
        crate::actions::clipboard::clear();
    }

    fn migrate(_from_version: String, _to_version: String) -> Outcome {
        Outcome::Ok(String::new())
    }

    fn on_tick(_tick_json: String) -> Outcome {
        Outcome::Ok(String::new())
    }

    fn on_event(event_json: String) -> Outcome {
        crate::actions::on_event(&event_json)
    }
}

impl exports::synra::plugin::share::Guest for Plugin {
    fn can_handle(_item_json: String) -> String {
        r#"{"handled":false}"#.to_owned()
    }

    fn execute(_action: String, _args_json: String) -> Outcome {
        refused()
    }
}

impl exports::synra::plugin::actions::Guest for Plugin {
    fn invoke(name: String, args_json: String) -> Outcome {
        if name == "debug" {
            return crate::debug::invoke(&name, &args_json, || crate::debug::Environment {
                sdk_version: synra_plugin_sdk::host::env_sdk_version(),
                host_kind: synra_plugin_sdk::host::env_host_kind(),
                locale: synra_plugin_sdk::host::env_locale(),
                dark_mode: synra_plugin_sdk::host::env_dark_mode(),
            });
        }
        crate::actions::invoke(&name, &args_json)
    }
}

fn refused() -> Outcome {
    Outcome::Err(Error {
        code: "actionNotFound".to_owned(),
        message: "this plugin has not implemented an action".to_owned(),
        details: None,
    })
}

synra_plugin_sdk::export!(Plugin, views);
