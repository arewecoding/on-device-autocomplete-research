//! Tauri v2 plugin for grammar-aware `KaTeX` completion and checking.
//!
//! It registers the commands `complete`, `analyze` and `check` under
//! `plugin:katex-complete|`. An app calls them from the guest JS package and adds
//! `"katex-complete:default"` to a capability.
//!
//! ```
//! use tauri_plugin_katex_complete::katex_complete::Definitions;
//!
//! fn register<R: tauri::Runtime>(app: tauri::Builder<R>) -> tauri::Builder<R> {
//!     app.plugin(
//!         tauri_plugin_katex_complete::Builder::new()
//!             .definitions(Definitions::Refuse)
//!             .build(),
//!     )
//! }
//! ```

mod commands;
mod error;

use katex_complete::{CandidateProvider, Definitions, Engine, EngineConfig, Macro, Strictness};
use tauri::plugin::TauriPlugin;
use tauri::{Manager as _, Runtime};

pub use error::Error;
/// The library, for the types that [`Builder`] takes.
pub use katex_complete;

/// The managed state. A type of the plugin's own, so that an app can manage an
/// [`Engine`] of its own.
struct Katex(Engine);

/// The plugin with `KaTeX`'s own settings and no host macros.
#[must_use]
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new().build()
}

/// Configures the plugin. The settings are fixed once it is built.
#[derive(Default)]
#[must_use]
pub struct Builder {
    config: EngineConfig,
    providers: Vec<Box<dyn CandidateProvider>>,
}

impl std::fmt::Debug for Builder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Builder")
            .field("config", &self.config)
            .field("providers", &self.providers.len())
            .finish()
    }
}

impl Builder {
    /// A builder with `KaTeX`'s own settings and no host macros.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets how strict the grammar is. The default is as `KaTeX`'s.
    pub fn strictness(mut self, strictness: Strictness) -> Self {
        self.config.strictness = strictness;
        self
    }

    /// Sets whether a formula may define macros. The default is that it may.
    pub fn definitions(mut self, definitions: Definitions) -> Self {
        self.config.definitions = definitions;
        self
    }

    /// Sets the macros that the app defines for every request.
    ///
    /// A macro that cannot be compiled fails the app's startup.
    pub fn macros(mut self, macros: Vec<Macro>) -> Self {
        self.config.macros = macros;
        self
    }

    /// Adds a source of proposals.
    pub fn provider(mut self, provider: Box<dyn CandidateProvider>) -> Self {
        self.providers.push(provider);
        self
    }

    /// The plugin. The engine is made when the app sets it up.
    #[must_use]
    pub fn build<R: Runtime>(self) -> TauriPlugin<R> {
        let Self { config, providers } = self;
        tauri::plugin::Builder::new("katex-complete")
            .invoke_handler(tauri::generate_handler![
                commands::complete,
                commands::analyze,
                commands::check
            ])
            .setup(move |app, _api| {
                let engine = providers
                    .into_iter()
                    .fold(Engine::new(config)?, Engine::with_provider);
                app.manage(Katex(engine));
                Ok(())
            })
            .build()
    }
}
