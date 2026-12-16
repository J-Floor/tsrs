#[expect(
    clippy::module_inception,
    reason = "The module path preserves the upstream Go package and file layout."
)]
mod bundled;
// The test runners use this explicitly, including when training noembed release builds.
// Its library data is unreferenced and removed by the linker in a noembed CLI.
pub mod embed;
#[cfg(not(feature = "typescript-7-0"))]
mod embed_generated;
// `typescript-7-0`: TypeScript 7.0's standard libraries, for projects that pin that release.
#[cfg(feature = "typescript-7-0")]
#[path = "bundled/embed_generated_7_0.rs"]
mod embed_generated;
#[cfg(not(feature = "typescript-7-0"))]
mod libs_generated;
#[cfg(feature = "typescript-7-0")]
#[path = "bundled/libs_generated_7_0.rs"]
mod libs_generated;
#[cfg(feature = "noembed")]
pub mod noembed;

pub use self::bundled::*;
#[cfg(not(feature = "noembed"))]
use self::embed as implementation;
pub use self::implementation::is_bundled;
pub use self::libs_generated::*;
#[cfg(feature = "noembed")]
use self::noembed as implementation;
