# Third-party notices

Hermetic uses open-source dependencies managed by Cargo and npm.

The Rust dependency versions are recorded in the root `Cargo.lock` and `apps/tauri/src-tauri/Cargo.lock`. The desktop frontend dependency versions are recorded in `apps/tauri/package-lock.json`. Current release packaging does not generate a third-party component inventory.

Notable direct components include:

- pulldown-cmark, MIT License.
- rusqlite and bundled SQLite integration, MIT License for rusqlite; SQLite is public domain.
- ring, ISC-style and other component licenses as distributed by the project.
- rmcp, Apache-2.0 License.
- serde and serde_json, MIT OR Apache-2.0 License.
- security-framework, MIT OR Apache-2.0 License.
- secret-service, MIT OR Apache-2.0 License.
- zbus, MIT License.
- React and React DOM, MIT License.
- xterm.js, MIT License.

This list is an engineering aid and is not a substitute for a distribution-time legal review of every transitive component and enabled feature. Source and license metadata for the pinned packages must accompany any public binary distribution.
