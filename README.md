# Tribon GML Support for OpenIDEA

An OpenIDEA language plugin for Tribon's Geometry Macro Language (GML).

It currently provides:

- File detection for `.gml` and `.mac` source files. Tribon also permits arbitrary macro source filenames; map those to `gml` in OpenIDEA's File Types settings.
- Highlighting for geometry macro statements and types, slash options, arithmetic/string/logical operators, quoted strings, `!` comments, function calls, and the reference-sheet system functions (`AB`, `ACOS`, `ACOSD`, `ASIN`, `ASIND`, `ATAN`, `ATAND`, `BYTE`, `COS`, `COSD`, `DEGREE`, `SIN`, `SIND`, `SQRT`, `TAN`, `TAND`, `SUBSTR`, `LENGTH`, `INDEX`) plus `NRCHAR` found in the installed macro examples.
- Empty strings and doubled single quotes are handled without consuming following statements.
- Large macros retain folding within the editor's syntax-provider time budget.
- A GML file icon for `.gml` and `.mac` in light and dark themes.
- Outline entries for quoted or unquoted `MACRO` declarations, including multiple macros in one source file.
- Folding for `MACRO`/`ENDMACRO`, `IF`/`ELSE`/`ENDIF`, `LOOP`/`ENDLOOP`, `WHILE`/`ENDWHILE`, and consecutive comment lines.

This is editor support, not a Tribon macro interpreter. It does not validate statement-specific options or provide completion, diagnostics, navigation, or debugging.

## Build and test

Install Rust and the OpenIDEA plugin CLI, then run:

```sh
rustup target add wasm32-wasip2
cargo test
openidea-plugin build
```

The CLI builds `dist/plugin.wasm` and validates the package. Link the development folder for local testing:

```sh
openidea-plugin link
```

In OpenIDEA, reload the plugin in Settings > Plugins. The Rust SDK dependency is pinned to the OpenIDEA `v0.1.60` release, so this plugin can be built from a standalone checkout.

## Publish to the community marketplace

The publisher ID is `sqqfly`. Keep the signing key outside this repository and create it once:

```sh
openidea-plugin keygen sqqfly-gml.key
openidea-plugin build
openidea-plugin pack . --key sqqfly-gml.key --publisher sqqfly --out dist/sqqfly.gml-0.1.4.oiplugin
```

Attach the signed package to a release of this public source repository, record its SHA-256, then submit `plugins/sqqfly.gml.toml` in a pull request to `l0ng-ai/openidea-plugins`. The publisher entry contains the public key and GitHub owner account. Never commit the private signing key.
