use std::fmt;

macro_rules! errors {
    ($( $(#[$doc:meta])* $kind:ident = $code:literal => $message:literal, )+) => {
        /// A failure to configure a mesh or extract contours.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        #[non_exhaustive]
        #[repr(i32)]
        pub enum Error {
            $( $(#[$doc])* $kind = $code, )+
        }

        impl fmt::Display for Error {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(match self {
                    $( Self::$kind => $message, )+
                })
            }
        }
    };
}

include!("error/kinds.rs");

impl Error {
    /// Return the stable negative error code used by the WebAssembly interface.
    pub const fn code(self) -> i32 {
        self as i32
    }
}

impl std::error::Error for Error {}

/// Result of a contour operation.
pub type Result<T> = std::result::Result<T, Error>;
