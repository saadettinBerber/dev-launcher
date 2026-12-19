//! Tool catalog manifest, local installation state, settings, and commit SHA checks.

#[cfg(test)]
mod tests {
    #[test]
    fn bundled_catalog_toml_is_valid_and_lists_seven_tools() {
        let raw = include_str!("../../../catalog.toml");
        let parsed: toml::Value = toml::from_str(raw).expect("catalog.toml should parse");
        let tools = parsed
            .get("tool")
            .and_then(toml::Value::as_array)
            .expect("catalog.toml should contain [[tool]] entries");
        let ids: Vec<&str> = tools
            .iter()
            .map(|entry| {
                entry
                    .get("id")
                    .and_then(toml::Value::as_str)
                    .expect("each tool entry should have a string id")
            })
            .collect();

        assert_eq!(
            ids,
            vec![
                "kb",
                "notion-page",
                "clean-skillcraft",
                "law-of-demeter",
                "coding-principles",
                "clean-software-concerns",
                "dsh-bridge",
            ]
        );
    }
}
