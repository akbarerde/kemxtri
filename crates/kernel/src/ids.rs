//! Typed identifiers backed by time-ordered UUID v7.

/// Defines a typed id newtype over [`uuid::Uuid`].
///
/// Expands to paths through the kernel's re-export of `uuid`, so callers
/// need no direct `uuid` dependency.
#[macro_export]
macro_rules! define_id {
    ($name:ident) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name($crate::uuid::Uuid);

        impl $name {
            /// A new, time-ordered id.
            #[allow(clippy::new_without_default)]
            pub fn new() -> Self {
                Self($crate::uuid::Uuid::now_v7())
            }

            /// The underlying UUID.
            pub fn as_uuid(&self) -> &$crate::uuid::Uuid {
                &self.0
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                ::std::fmt::Display::fmt(&self.0.hyphenated(), f)
            }
        }

        impl ::std::str::FromStr for $name {
            type Err = $crate::error::KernelError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                $crate::uuid::Uuid::parse_str(s)
                    .map(Self)
                    .map_err(|_| $crate::error::KernelError::InvalidId(s.to_owned()))
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use crate::error::KernelError;

    crate::define_id!(TestId);

    #[test]
    fn new_ids_are_v7_and_time_ordered() {
        let a = TestId::new();
        let b = TestId::new();
        assert_eq!(a.as_uuid().get_version_num(), 7);
        assert!(a < b);
    }

    #[test]
    fn id_round_trips_through_string() {
        let id = TestId::new();
        assert_eq!(id.to_string().parse::<TestId>().unwrap(), id);
        assert!(matches!(
            "not-a-uuid".parse::<TestId>(),
            Err(KernelError::InvalidId(_))
        ));
    }
}
