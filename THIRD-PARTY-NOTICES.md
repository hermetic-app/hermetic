# Third-party notices

Hermetic statically links or incorporates open-source dependencies managed by Cargo and Swift Package Manager.

The release bundle includes a generated `ThirdPartyComponents.txt` inventory containing the exact Cargo package versions and declared license expressions used by that build, plus the pinned SwiftTerm revision. The authoritative source revisions are also fixed by `Cargo.lock`, `Package.resolved`, and the SwiftTerm checkout verification in the release build.

Notable direct components include:

- SwiftTerm, copyright Miguel de Icaza and contributors, MIT License.
- pulldown-cmark, MIT License.
- rusqlite and bundled SQLite integration, MIT License for rusqlite; SQLite is public domain.
- ring, ISC-style and other component licenses as distributed by the project.
- rmcp, Apache-2.0 License.
- serde and serde_json, MIT OR Apache-2.0 License.
- security-framework, MIT OR Apache-2.0 License.
- secret-service, MIT OR Apache-2.0 License.
- zbus, MIT License.

This inventory is an engineering aid and is not a substitute for a distribution-time legal review of every transitive component and enabled feature. Source and license metadata for the pinned packages must accompany any public binary distribution.
