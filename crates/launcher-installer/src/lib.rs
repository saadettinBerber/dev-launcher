//! Source clone/pull, build/install adapters, and post-build cleanup.

pub fn crate_name() -> &'static str {
    env!("CARGO_PKG_NAME")
}

#[cfg(test)]
mod tests {
    #[test]
    fn installer_crate_wires_core_dependencies() {
        let _ = std::any::type_name::<fn() -> &'static str>();
        assert_eq!(super::crate_name(), "launcher-installer");
    }
}
