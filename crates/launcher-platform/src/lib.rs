//! Operating-system path resolution, prerequisite discovery, and filesystem helpers.

#[cfg(test)]
mod tests {
    #[test]
    fn platform_crate_compiles() {
        assert_eq!(env!("CARGO_PKG_NAME"), "launcher-platform");
    }
}
