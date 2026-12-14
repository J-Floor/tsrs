//! Collection helpers ported from `internal/sonar/collection.go`.

/// Returns the last element of a slice, if any.
pub fn last<T>(arr: &[T]) -> Option<&T> {
    arr.last()
}

/// JavaScript built-in collection constructors (`collectionConstructor`).
pub const COLLECTION_CONSTRUCTOR: &[&str] = &["Array", "Map", "Set", "WeakSet", "WeakMap"];

/// Mutating collection methods (`writingMethods`).
pub const WRITING_METHODS: &[&str] = &[
    // array methods
    "copyWithin",
    "fill",
    "pop",
    "push",
    "reverse",
    "set",
    "shift",
    "sort",
    "splice",
    "unshift",
    // map, set methods
    "add",
    "clear",
    "delete",
];
